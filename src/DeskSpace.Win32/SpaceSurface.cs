using System;
using System.Collections.Generic;
using System.Drawing;
using System.Linq;
using DeskSpace.Core;
namespace DeskSpace;

// Per Space: one mouse-transparent decoration window and one input window, each exactly the size of the Space.
// Both are layered windows backed by a small pixel buffer; the input window is zero-alpha except for the header and
// narrow resize targets (alpha 1 is enough for Windows to deliver clicks), so everything else falls through to Explorer.
internal sealed class SpaceSurface : IDisposable
{
    internal sealed class View
    {
        public Space Space=null!;
        public DecorationWindow Decor=null!;
        public InputWindow Input=null!;
        public Box Bounds;
        // Temporary physical-pixel rectangle for a captured header drag. The
        // underlying Space and its owning display stay unchanged until drop.
        public Box? MovePreview;
        public double PreviewScale;
        public string Name="";
        public SpaceAppearance? Style;
        public int IndX,IndY;
        public Box[] Holes=[];
        public bool OverrideApplied;
    }
    internal readonly NativeSession Session;
    public Display Display{get;}
    private readonly Dictionary<Space,View> views=new();
    private bool closed,hidden;
    private Box[] lastHoles=[];
    private bool editOverride;
    private readonly UiTimer editTimer=new(){Interval=TimeSpan.FromMilliseconds(50)};
    private ShellBridge.Snapshot? hitSnapshot;
    private readonly Dictionary<string,Box> hitCache=new(StringComparer.OrdinalIgnoreCase);
    public SpaceSurface(NativeSession session,Display display)
    {
        Session=session;Display=display;
        editTimer.Tick+=(_,_)=>UpdateModifiers();
    }
    internal bool EditOverride=>editOverride;
    internal Win.RECT PhysicalRect(Box b)
    {
        return PixelRect(Display.Physical(b));
    }
    private static Win.RECT PixelRect(Box p)
    {
        int x=(int)Math.Round(p.X),y=(int)Math.Round(p.Y);
        return new(){Left=x,Top=y,Right=x+Math.Max(1,(int)Math.Round(p.W)),Bottom=y+Math.Max(1,(int)Math.Round(p.H))};
    }
    public void Lower(IntPtr native)
    {
        if(closed||hidden)return;
        // The input layer is inserted first; the decoration is directly below it.
        foreach(var v in views.Values){Native.SendToBack(v.Input.Handle,native);Native.SendToBack(v.Decor.Handle,native);}
    }
    public void Show(bool visible)
    {
        if(closed)return;
        if(visible)
        {
            if(!hidden)return;
            hidden=false;
            foreach(var v in views.Values)Apply(v,true,true);
        }
        else
        {
            hidden=true;editTimer.Stop();editOverride=false;
            foreach(var v in views.Values){v.Decor.Hide();v.Input.Hide();}
        }
    }
    private void Apply(View v,bool decorationDirty,bool inputDirty)
    {
        if(hidden)return;
        var rect=v.MovePreview is Box preview?PixelRect(preview):PhysicalRect(v.Bounds);
        v.Input.Present(rect,inputDirty);
        v.Decor.Present(rect,decorationDirty);
    }
    public void Draw(IEnumerable<Space> spaces,ShellBridge.Snapshot snapshot)
    {
        var local=new HashSet<Space>(spaces);
        // The visual layer is never clipped. Protect only actual native click bounds
        // where possible; the complete cell remains the fallback on unsupported Shell builds.
        if(!ReferenceEquals(hitSnapshot,snapshot))
        {
            if(hitSnapshot==null||hitSnapshot.View!=snapshot.View||hitSnapshot.IconSize!=snapshot.IconSize||
                hitSnapshot.CellWidth!=snapshot.CellWidth||hitSnapshot.CellHeight!=snapshot.CellHeight||
                !hitSnapshot.Entries.SequenceEqual(snapshot.Entries))hitCache.Clear();
            hitSnapshot=snapshot;
        }
        var candidates=snapshot.Entries.Where(e=>local.Any(space=>NativeArrangement.IntersectsControls(space.Bounds,Display.Local(snapshot.Footprint(e))))).ToArray();
        var uncached=candidates.Where(e=>!hitCache.ContainsKey(e.Key)).ToArray();
        foreach(var pair in ShellBridge.HitBounds(snapshot,uncached))hitCache[pair.Key]=pair.Value;
        var holes=candidates.Select(e=>Display.Local(hitCache[e.Key]))
            .Where(b=>local.Any(space=>NativeArrangement.IntersectsControls(space.Bounds,b))).ToArray();
        lastHoles=holes;
        if(holes.Length==0)editOverride=false;
        foreach(var old in new List<Space>(views.Keys))
            if(!local.Contains(old)){var v=views[old];views.Remove(old);v.Input.Dispose();v.Decor.Dispose();}
        foreach(var space in local)
        {
            bool created=false;
            if(!views.TryGetValue(space,out var view)){views[space]=view=Build(space);created=true;}
            bool decorationDirty=created;
            if(view.Name!=space.Name){view.Name=space.Name;decorationDirty=true;}
            if(view.Style==null||view.Style!=space.Appearance){view.Style=space.Appearance;decorationDirty=true;}
            view.Bounds=space.Bounds.Clamp(Display.Width,Display.Height);
            bool inputDirty=created||SyncHoles(view);
            Apply(view,decorationDirty,inputDirty);
        }
        UpdateModifiers();
    }
    // Excludes the native icons' real click rectangles from the Space's input window so Explorer keeps those clicks.
    private bool SyncHoles(View v)
    {
        var mine=editOverride?[]:lastHoles.Where(h=>h.Intersects(v.Bounds)).Select(h=>new Box(h.X-v.Bounds.X,h.Y-v.Bounds.Y,h.W,h.H)).ToArray();
        bool changed=!mine.SequenceEqual(v.Holes)||v.OverrideApplied!=editOverride;
        v.Holes=mine;v.OverrideApplied=editOverride;return changed;
    }
    // Ctrl+Alt grants deliberate access to covered Space controls without changing Explorer. Keyboard events
    // call this directly; the timer only runs while the override is held (to notice the mouse release that ends an
    // initiated drag) or when raw keyboard events are unavailable.
    public void UpdateModifiers()
    {
        if(closed||hidden)return;
        bool desired=lastHoles.Length>0&&(Native.EditModifierDown||(editOverride&&(Native.LeftDown||Native.RightDown)));
        if(desired!=editOverride)
        {
            editOverride=desired;
            foreach(var v in views.Values)if(SyncHoles(v))Apply(v,false,true);
        }
        bool needTimer=lastHoles.Length>0&&(editOverride||!Session.KeyEvents);
        if(needTimer&&!editTimer.IsEnabled)editTimer.Start();
        else if(!needTimer&&editTimer.IsEnabled)editTimer.Stop();
    }
    // Interactive preview: moves and sizes both windows of a Space.
    internal void SetBounds(View v,Box b)
    {
        if(v.Bounds==b)return;
        v.Bounds=b;Apply(v,false,false);
    }
    internal void SetMovePreview(View v,Box physical,double scale)
    {
        if(v.MovePreview==physical&&v.PreviewScale==scale)return;
        v.MovePreview=physical;v.PreviewScale=scale;
        Apply(v,false,false);
    }
    // EndInteraction redraws from persisted state, or from the newly snapped
    // target. Do not repaint on the old display between release and commit.
    internal void ClearMovePreview(View v)=>v.MovePreview=null;
    internal void SetIndicator(View v,int sx,int sy)
    {
        if(v.IndX==sx&&v.IndY==sy)return;
        v.IndX=sx;v.IndY=sy;Apply(v,true,false);
    }
    public void SetTitle(Space space,string text)
    {
        if(views.TryGetValue(space,out var v)&&v.Name!=text){v.Name=text;Apply(v,true,false);}
    }
    // Screen rectangle (physical pixels) for the in-place rename box, aligned with the title text.
    public Rectangle? EditorRect(Space space)
    {
        if(!views.TryGetValue(space,out var v))return null;
        var p=Display.Physical(v.Bounds);var s=Display.Scale;
        return new((int)(p.X+12*s)-3,(int)(p.Y+5.5*s),(int)Math.Round(Math.Max(100,v.Bounds.W-24)*s),(int)Math.Round(24*s));
    }
    private View Build(Space space)
    {
        var view=new View{Space=space,Bounds=space.Bounds.Clamp(Display.Width,Display.Height),Name=space.Name};
        view.Decor=new DecorationWindow(this,view);
        view.Input=new InputWindow(this,view);
        return view;
    }
    internal View? ViewOf(Space space)=>views.GetValueOrDefault(space);
    public void Dispose()
    {
        if(closed)return;closed=true;editTimer.Stop();
        foreach(var v in views.Values){v.Input.Dispose();v.Decor.Dispose();}
        views.Clear();
    }
}

internal abstract unsafe class LayerWindow : NativeWindow
{
    protected readonly SpaceSurface Surface;
    protected readonly SpaceSurface.View View;
    protected PixelBuffer? Buffer;
    private Win.RECT rect;
    private bool visible;
    private double renderedScale;
    protected LayerWindow(SpaceSurface surface,SpaceSurface.View view,string cls,uint classStyle,bool clickThrough)
    {
        Surface=surface;View=view;
        Create(cls,classStyle,IntPtr.Zero,Win.WS_POPUP,Win.WS_EX_LAYERED|Win.WS_EX_TOOLWINDOW|Win.WS_EX_NOACTIVATE|(clickThrough?0x20u:0),null,0,0,1,1);
    }
    protected double Scale=>View.MovePreview.HasValue?View.PreviewScale:Surface.Display.Scale;
    protected abstract void Render(PixelBuffer buffer);
    public void Present(Win.RECT r,bool force)
    {
        bool resized=Buffer==null||Buffer.Width!=r.Width||Buffer.Height!=r.Height;
        if(resized){Buffer?.Dispose();Buffer=new PixelBuffer(r.Width,r.Height);}
        if(resized||force||renderedScale!=Scale)
        {
            new Span<byte>((void*)Buffer!.Bits,Buffer.Width*Buffer.Height*4).Clear();
            Render(Buffer);renderedScale=Scale;
            var pos=new Win.POINT{X=r.Left,Y=r.Top};var size=new Win.SIZE{W=Buffer.Width,H=Buffer.Height};var src=new Win.POINT();
            var blend=new Win.BLEND{Op=0,Flags=0,Alpha=255,Format=1};
            Win.UpdateLayeredWindow(Handle,IntPtr.Zero,ref pos,ref size,Buffer.Dc,ref src,0,ref blend,2);
        }
        else if(r.Left!=rect.Left||r.Top!=rect.Top)Win.SetWindowPos(Handle,IntPtr.Zero,r.Left,r.Top,0,0,0x0001|0x0004|0x0010|0x0200); // NOSIZE|NOZORDER|NOACTIVATE|NOOWNERZORDER
        rect=r;
        if(!visible)
        {
            visible=true;
            // First appearance goes to the bottom of the z-order; the session then places it just above the desktop.
            Win.SetWindowPos(Handle,(IntPtr)1,0,0,0,0,0x0001|0x0002|0x0010|0x0040);
        }
    }
    public void Hide()
    {
        if(visible){Win.ShowWindow(Handle,0);visible=false;}
        Buffer?.Dispose();Buffer=null;
    }
    public override void Dispose(){base.Dispose();Buffer?.Dispose();Buffer=null;}
}

internal sealed class DecorationWindow(SpaceSurface surface,SpaceSurface.View view) : LayerWindow(surface,view,"DeskSpaceDecoration",0,true)
{
    protected override IntPtr OnMessage(uint m,IntPtr w,IntPtr l)
    {
        if(m==Win.WM_MOUSEACTIVATE)return (IntPtr)3;
        return Default(m,w,l);
    }
    protected override void Render(PixelBuffer buffer)
    {
        using var c=Canvas.ForBits(buffer.Bits,buffer.Width,buffer.Height,Scale);
        double W=buffer.Width/Scale,H=buffer.Height/Scale;
        var a=View.Style??new SpaceAppearance();
        double t=a.BorderOnly?2:1;
        c.FillRound(AppearanceColors.Fill(a),0,0,W,H,12);
        c.BorderRound(AppearanceColors.Edge(a),0,0,W,H,12,t);
        // Header: a 34-unit band; in border-only mode it sits inside the 2-unit border.
        if(a.BorderOnly)c.FillRound(AppearanceColors.Header(a),2,2,Math.Max(0,W-4),32,10,10,0,0);
        else c.FillRound(AppearanceColors.Header(a),0,0,W,34,12,12,0,0);
        c.Text(View.Name,12,0,Math.Max(0,W-24),34,Colors.Text,13,ellipsis:true,vcenter:true,family:"Segoe UI Semibold");
        if(View.IndX!=0||View.IndY!=0)c.ResizeHighlight(View.IndX,View.IndY,W,H);
    }
}

internal sealed class InputWindow(SpaceSurface surface,SpaceSurface.View view) : LayerWindow(surface,view,"DeskSpaceInput",0x8,false) // CS_DBLCLKS
{
    internal enum Kind{None,Header,Resize}
    // Hit targets in z-order (later wins), matching the original thumb stacking.
    private static List<(double X,double Y,double W,double H,Kind K,int Sx,int Sy)> Targets(double W,double H)
    {
        var list=new List<(double,double,double,double,Kind,int,int)>{(0,0,W,34,Kind.Header,0,0)};
        for(int sx=-1;sx<=1;sx++)for(int sy=-1;sy<=1;sy++)
        {
            if(sx==0&&sy==0)continue;
            double w=sx==0?W:sy==0?7:13,h=sy==0?H:sx==0?7:13;
            double x=sx<0?0:sx>0?W-w:0,y=sy<0?0:sy>0?H-h:0;
            list.Add((x,y,w,h,Kind.Resize,sx,sy));
        }
        return list;
    }
    private (Kind K,int Sx,int Sy) Hit(double x,double y)
    {
        var all=Targets(View.Bounds.W,View.Bounds.H);
        for(int i=all.Count-1;i>=0;i--){var t=all[i];if(x>=t.X&&x<t.X+t.W&&y>=t.Y&&y<t.Y+t.H)return (t.K,t.Sx,t.Sy);}
        return (Kind.None,0,0);
    }
    protected override unsafe void Render(PixelBuffer buffer)
    {
        uint* px=(uint*)buffer.Bits;int bw=buffer.Width,bh=buffer.Height;
        void Paint(double x,double y,double w,double h,uint value)
        {
            int x0=Math.Max(0,(int)Math.Floor(x*Scale)),y0=Math.Max(0,(int)Math.Floor(y*Scale)),x1=Math.Min(bw,(int)Math.Ceiling((x+w)*Scale)),y1=Math.Min(bh,(int)Math.Ceiling((y+h)*Scale));
            for(int yy=y0;yy<y1;yy++)for(int xx=x0;xx<x1;xx++)px[yy*bw+xx]=value;
        }
        foreach(var t in Targets(buffer.Width/Scale,buffer.Height/Scale))Paint(t.X,t.Y,t.W,t.H,0x01000000u); // alpha 1, premultiplied black
        foreach(var h in View.Holes)Paint(h.X,h.Y,h.W,h.H,0u);
    }
    private enum Mode{None,Move,Resize}
    private Mode mode;
    private Box original,next;
    private Point start;
    private bool moved,tracking,releasing;
    private int rx,ry;
    private double Sx(IntPtr l)=>Win.Lo(l)/Scale;
    private double Sy(IntPtr l)=>Win.Hi(l)/Scale;
    protected override IntPtr OnMessage(uint m,IntPtr w,IntPtr l)
    {
        var space=View.Space;var s=Surface.Session;
        switch(m)
        {
            case Win.WM_MOUSEACTIVATE:return (IntPtr)3; // MA_NOACTIVATE
            case Win.WM_SETCURSOR:
            {
                Win.GetCursorPos(out var cp);Win.ScreenToClient(Handle,ref cp);
                var (k,sx,sy)=Hit(cp.X/Scale,cp.Y/Scale);
                int id=k==Kind.Header?32646:k==Kind.Resize?(sx==0?32645:sy==0?32644:sx==sy?32642:32643):32512;
                Win.SetCursor(Win.Cursor(id));return (IntPtr)1;
            }
            case Win.WM_LBUTTONDBLCLK:
                if(Hit(Sx(l),Sy(l)).K==Kind.Header)s.Rename(space);
                return IntPtr.Zero;
            case Win.WM_LBUTTONDOWN:
            {
                var (k,sx,sy)=Hit(Sx(l),Sy(l));
                if(k==Kind.None||mode!=Mode.None)return IntPtr.Zero;
                Win.SetCapture(Handle);
                s.BeginInteraction();start=Native.CursorPosition();moved=false;original=next=space.Bounds;
                if(k==Kind.Header)mode=Mode.Move;else{mode=Mode.Resize;rx=sx;ry=sy;Surface.SetIndicator(View,sx,sy);}
                return IntPtr.Zero;
            }
            case Win.WM_MOUSEMOVE:
            {
                if(mode==Mode.None)
                {
                    if(!tracking){var t=new Win.TRACKMOUSE{Size=(uint)System.Runtime.InteropServices.Marshal.SizeOf<Win.TRACKMOUSE>(),Flags=2,Window=Handle};Win.TrackMouseEvent(ref t);tracking=true;}
                    var (k,sx,sy)=Hit(Sx(l),Sy(l));
                    if(k==Kind.Resize)Surface.SetIndicator(View,sx,sy);else Surface.SetIndicator(View,0,0);
                    return IntPtr.Zero;
                }
                var p=Native.CursorPosition();var d=Surface.Display;
                double dx=(p.X-start.X)/d.Scale,dy=(p.Y-start.Y)/d.Scale;
                if(mode==Mode.Move)
                {
                    if(!moved&&Math.Abs(dx)<4&&Math.Abs(dy)<4)return IntPtr.Zero;
                    moved=true;
                    var preview=s.MovePreview(d,start,p,original);
                    Surface.SetMovePreview(View,preview.Physical,preview.Scale);
                }
                else
                {
                    next=s.ResizePreview(space,d,original,rx,ry,dx,dy);
                    Surface.SetBounds(View,next);
                }
                return IntPtr.Zero;
            }
            case Win.WM_MOUSELEAVE:
                tracking=false;if(mode==Mode.None)Surface.SetIndicator(View,0,0);
                return IntPtr.Zero;
            case Win.WM_LBUTTONUP:
                if(mode!=Mode.None){releasing=true;try{Win.ReleaseCapture();}finally{releasing=false;}Finish(false);}
                return IntPtr.Zero;
            case Win.WM_CAPTURECHANGED:
                if(mode!=Mode.None&&!releasing)Finish(true);
                return IntPtr.Zero;
            case Win.WM_RBUTTONUP:
                if(mode==Mode.None&&Hit(Sx(l),Sy(l)).K==Kind.Header)s.Menu(space);
                return IntPtr.Zero;
        }
        return Default(m,w,l);
    }
    private void Finish(bool canceled)
    {
        if(mode==Mode.None)return;
        var finished=mode;mode=Mode.None;
        var s=Surface.Session;var d=Surface.Display;var space=View.Space;
        try
        {
            if(finished==Mode.Move)
            {
                Surface.ClearMovePreview(View);
                if(moved&&!canceled)s.MoveSpace(space,d,start,Native.CursorPosition(),original);
            }
            else
            {
                if(!canceled&&next!=original)s.ResizeSpace(space,d,next);
                Surface.SetIndicator(View,0,0);
            }
        }
        finally{s.EndInteraction();}
    }
}
