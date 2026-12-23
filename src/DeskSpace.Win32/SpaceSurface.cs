using System;
using System.Collections.Generic;
using System.Drawing;
using DeskSpace.Core;
namespace DeskSpace;

// A permanently mouse-transparent decoration plus an input window with only
// the draggable header and narrow resize targets. The body does not accept input.
// No icon measurements, accessibility objects, or modifier monitoring are needed.
internal sealed class SpaceSurface : IDisposable
{
    internal sealed class View
    {
        public Space Space=null!;
        public DecorationWindow Decor=null!;
        public InputWindow Input=null!;
        public Box Bounds;
        public Box? MovePreview;
        public double PreviewScale;
        public string Name="";
        public SpaceAppearance? Style,PreviewStyle;
        public BackdropPreview Backdrop;
        public Native.DecorationLayer RequestedLayer;
        public int IndX,IndY;
    }
    internal readonly NativeSession Session;
    public Display Display{get;}
    private readonly Dictionary<Space,View> views=new();
    private bool closed,hidden;
    public SpaceSurface(NativeSession session,Display display){Session=session;Display=display;}
    internal Win.RECT PhysicalRect(Box b)=>PixelRect(Display.Physical(b));
    private static Win.RECT PixelRect(Box p)
    {
        int x=(int)Math.Round(p.X),y=(int)Math.Round(p.Y);
        return new(){Left=x,Top=y,Right=x+Math.Max(1,(int)Math.Round(p.W)),Bottom=y+Math.Max(1,(int)Math.Round(p.H))};
    }
    private DecorationWindow NewDecoration(View view,Native.DecorationLayer layer)
    {
        view.RequestedLayer=layer;
        try{return new DecorationWindow(this,view,layer);}
        catch(System.ComponentModel.Win32Exception ex) when(layer.Parent!=IntPtr.Zero)
        {
            Native.Log($"Desktop decoration child failed Win32 error {ex.NativeErrorCode}",ex);
            return new DecorationWindow(this,view,default);
        }
    }
    public void Lower(IntPtr native,Native.DecorationLayer layer)
    {
        if(closed||hidden)return;
        // Place the input layer before the decoration.
        foreach(var v in views.Values)
        {
            Native.SendToBack(v.Input.Handle,native);
            if(v.Decor.Handle==IntPtr.Zero||v.RequestedLayer!=layer)
            {
                v.Decor.Dispose();
                v.Decor=NewDecoration(v,layer);
                Apply(v,true,false);
            }
            v.Decor.Lower(native);
        }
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
            hidden=true;
            foreach(var v in views.Values)
            {
                if(Win.GetCapture()==v.Input.Handle)Win.ReleaseCapture();
                v.IndX=v.IndY=0;v.Decor.Hide();v.Input.Hide();
            }
        }
    }
    private Win.RECT Rect(View v)=>v.MovePreview is Box preview?PixelRect(preview):PhysicalRect(v.Bounds);
    private void Apply(View v,bool decorationDirty,bool inputDirty)
    {
        if(hidden)return;
        var rect=Rect(v);
        v.Input.Present(rect,inputDirty);
        v.Decor.Present(rect,decorationDirty);
        v.Decor.UpdateBlur(v.Backdrop==BackdropPreview.Glass);
    }
    public void Draw(IEnumerable<Space> spaces)
    {
        var local=new HashSet<Space>(spaces);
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
            Apply(view,decorationDirty,created);
        }
    }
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
    public bool PreviewAppearance(Space space,SpaceAppearance? appearance,BackdropPreview backdrop)
    {
        if(!views.TryGetValue(space,out var v))return false;
        v.PreviewStyle=appearance;v.Backdrop=backdrop;
        Apply(v,true,false);
        return v.Decor.BlurAccepted;
    }
    public Rectangle? EditorRect(Space space)
    {
        if(!views.TryGetValue(space,out var v))return null;
        var p=Display.Physical(v.Bounds);var s=Display.Scale;
        var title=OverlayControls.Title(v.Bounds.W,v.Bounds.H);
        // The explicit rename editor may be wider than the title on very narrow Spaces.
        return new((int)(p.X+title.X*s)-3,(int)(p.Y+5.5*s),(int)Math.Round(Math.Max(100,title.W)*s),(int)Math.Round(24*s));
    }
    private View Build(Space space)
    {
        var view=new View{Space=space,Bounds=space.Bounds.Clamp(Display.Width,Display.Height),Name=space.Name};
        view.Decor=NewDecoration(view,Session.DecorationLayer);
        view.Input=new InputWindow(this,view);
        return view;
    }
    internal View? ViewOf(Space space)=>views.GetValueOrDefault(space);
    public void Dispose()
    {
        if(closed)return;closed=true;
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
    protected readonly Native.DecorationLayer Placement;
    private bool visible;
    private double renderedScale;
    protected LayerWindow(SpaceSurface surface,SpaceSurface.View view,string cls,uint classStyle,bool clickThrough,Native.DecorationLayer placement=default)
    {
        Surface=surface;View=view;Placement=placement;
        bool child=placement.Parent!=IntPtr.Zero;
        uint ex=Win.WS_EX_LAYERED|Win.WS_EX_NOACTIVATE|(child?0:Win.WS_EX_TOOLWINDOW)|(clickThrough?0x20u:0);
        Create(cls,classStyle,IntPtr.Zero,child?Win.WS_CHILD:Win.WS_POPUP,ex,null,0,0,1,1,placement.Parent);
    }
    protected double Scale=>View.MovePreview.HasValue?View.PreviewScale:Surface.Display.Scale;
    protected abstract void Render(PixelBuffer buffer);
    public void Present(Win.RECT r,bool force)
    {
        if(Handle==IntPtr.Zero)return;
        var origin=new Win.POINT{X=r.Left,Y=r.Top};
        if(Placement.Parent!=IntPtr.Zero)Win.MapWindowPoints(IntPtr.Zero,Placement.Parent,ref origin,1);
        r=new Win.RECT{Left=origin.X,Top=origin.Y,Right=origin.X+r.Width,Bottom=origin.Y+r.Height};
        bool resized=Buffer==null||Buffer.Width!=r.Width||Buffer.Height!=r.Height;
        if(resized){Buffer?.Dispose();Buffer=new PixelBuffer(r.Width,r.Height);}
        if(resized||force||renderedScale!=Scale)
        {
            new Span<byte>((void*)Buffer!.Bits,Buffer.Width*Buffer.Height*4).Clear();
            Render(Buffer);renderedScale=Scale;
            var pos=new Win.POINT{X=r.Left,Y=r.Top};var size=new Win.SIZE{W=Buffer.Width,H=Buffer.Height};var src=new Win.POINT();
            var blend=new Win.BLEND{Op=0,Flags=0,Alpha=255,Format=1};
            if(Placement.Parent!=IntPtr.Zero)
            {
                // Set the child position in parent client coordinates. The compositor
                // update can then leave the position alone.
                Win.SetWindowPos(Handle,IntPtr.Zero,r.Left,r.Top,r.Width,r.Height,0x0004|0x0010);
                Win.UpdateLayeredWindowInPlace(Handle,IntPtr.Zero,IntPtr.Zero,ref size,Buffer.Dc,ref src,0,ref blend,2);
            }
            else Win.UpdateLayeredWindow(Handle,IntPtr.Zero,ref pos,ref size,Buffer.Dc,ref src,0,ref blend,2);
        }
        else if(r.Left!=rect.Left||r.Top!=rect.Top)Win.SetWindowPos(Handle,IntPtr.Zero,r.Left,r.Top,0,0,0x0001|0x0004|0x0010|0x0200); // NOSIZE|NOZORDER|NOACTIVATE|NOOWNERZORDER
        rect=r;
        if(!visible)
        {
            // Place an attached decoration behind Explorer's icons before showing it.
            var after=Placement.After!=IntPtr.Zero?Placement.After:(IntPtr)1;
            visible=Win.SetWindowPos(Handle,after,0,0,0,0,0x0001|0x0002|0x0010|0x0040|0x0200);
        }
    }
    public void Hide()
    {
        if(visible){Win.ShowWindow(Handle,0);visible=false;}
        Buffer?.Dispose();Buffer=null;
    }
    public override void Dispose(){base.Dispose();Buffer?.Dispose();Buffer=null;}
}

internal sealed class DecorationWindow(SpaceSurface surface,SpaceSurface.View view,Native.DecorationLayer layer)
    : LayerWindow(surface,view,"DeskSpaceDecoration",0,true,layer)
{
    public Native.DecorationLayer Layer=>Placement;
    public void Lower(IntPtr desktopView)
    {
        if(Placement.After==IntPtr.Zero)Native.SendToBack(Handle,desktopView);
        else Win.SetWindowPos(Handle,Placement.After,0,0,0,0,0x0001|0x0002|0x0010|0x0200);
    }
    private bool blurRequested;
    public bool BlurAccepted{get;private set;}
    public void UpdateBlur(bool enabled)
    {
        if(enabled==blurRequested)return;
        blurRequested=enabled;
        BlurAccepted=BackdropBlur.TrySet(Handle,enabled)&&enabled;
    }
    protected override IntPtr OnMessage(uint m,IntPtr w,IntPtr l)
    {
        if(m==Win.WM_MOUSEACTIVATE)return (IntPtr)3;
        return Default(m,w,l);
    }
    protected override void Render(PixelBuffer buffer)
    {
        using var c=Canvas.ForBits(buffer.Bits,buffer.Width,buffer.Height,Scale);
        double W=buffer.Width/Scale,H=buffer.Height/Scale;
        var a=View.PreviewStyle??View.Style??new SpaceAppearance();
        double header=Math.Min(OverlayControls.HeaderHeight,H);
        double bodyTop=a.HeaderOpacity.HasValue?header:0;
        double bodyHeight=H-bodyTop;
        if(bodyHeight>0)
        {
            double radius=Math.Min(12,Math.Min(W,bodyHeight)/2);
            double topRadius=bodyTop==0?radius:0;
            c.FillRound(AppearanceColors.Fill(a),0,bodyTop,W,bodyHeight,topRadius,topRadius,radius,radius);
            if(View.Backdrop==BackdropPreview.Frosted)
                c.FrostedHighlight(0,bodyTop,W,bodyHeight,topRadius,radius,a.BodyOpacity);
        }
        if(a.ShowBorder)c.BorderRound(AppearanceColors.Edge(a),0,0,W,H,12,1);
        c.FillRound(AppearanceColors.Header(a),0,0,W,header,12,12,0,0);
        var title=OverlayControls.Title(W,H);
        if(title.W>0)
            c.Text(View.Name,title.X,title.Y,title.W,title.H,Colors.Text,13,ellipsis:true,vcenter:true,family:"Segoe UI Semibold");
        if(View.IndX!=0||View.IndY!=0)c.ResizeHighlight(View.IndX,View.IndY,W,H);
    }
}

internal sealed class InputWindow(SpaceSurface surface,SpaceSurface.View view) : LayerWindow(surface,view,"DeskSpaceInput",0,false)
{
    private OverlayControlTarget[] targets=[];
    private OverlayControlTarget Hit(double x,double y)=>OverlayControls.Hit(targets,x,y);
    protected override unsafe void Render(PixelBuffer buffer)
    {
        uint* px=(uint*)buffer.Bits;int bw=buffer.Width,bh=buffer.Height;
        targets=OverlayControls.Targets(bw/Scale,bh/Scale);
        foreach(var t in targets)
        {
            var b=t.Bounds;
            // Half-open pixel rectangles agree with the DIP hit test, even at mixed DPI.
            int x0=Math.Clamp((int)Math.Ceiling(b.X*Scale),0,bw),y0=Math.Clamp((int)Math.Ceiling(b.Y*Scale),0,bh);
            int x1=Math.Clamp((int)Math.Ceiling(b.Right*Scale),0,bw),y1=Math.Clamp((int)Math.Ceiling(b.Bottom*Scale),0,bh);
            for(int y=y0;y<y1;y++)for(int x=x0;x<x1;x++)px[y*bw+x]=0x01000000u;
        }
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
                var hit=Hit(cp.X/Scale,cp.Y/Scale);
                int id=hit.Kind switch
                {
                    OverlayControlKind.Drag=>32646, // IDC_SIZEALL
                    OverlayControlKind.Resize=>hit.ResizeX==0?32645:hit.ResizeY==0?32644:hit.ResizeX==hit.ResizeY?32642:32643,
                    _=>32512
                };
                Win.SetCursor(Win.Cursor(id));return (IntPtr)1;
            }
            case Win.WM_LBUTTONDOWN:
            {
                var hit=Hit(Sx(l),Sy(l));
                if(s.Busy||hit.Kind==OverlayControlKind.None||mode!=Mode.None)return IntPtr.Zero;
                Win.SetCapture(Handle);
                if(Win.GetCapture()!=Handle)return IntPtr.Zero;
                s.BeginInteraction();start=Native.CursorPosition();moved=false;original=next=View.Bounds;
                if(hit.Kind==OverlayControlKind.Drag)mode=Mode.Move;
                else{mode=Mode.Resize;rx=hit.ResizeX;ry=hit.ResizeY;Surface.SetIndicator(View,rx,ry);}
                return IntPtr.Zero;
            }
            case Win.WM_MOUSEMOVE:
            {
                if(mode==Mode.None)
                {
                    if(!tracking){var t=new Win.TRACKMOUSE{Size=(uint)System.Runtime.InteropServices.Marshal.SizeOf<Win.TRACKMOUSE>(),Flags=2,Window=Handle};Win.TrackMouseEvent(ref t);tracking=true;}
                    var hit=Hit(Sx(l),Sy(l));
                    if(hit.Kind==OverlayControlKind.Resize)Surface.SetIndicator(View,hit.ResizeX,hit.ResizeY);
                    else Surface.SetIndicator(View,0,0);
                    return IntPtr.Zero;
                }
                var p=Native.CursorPosition();var d=Surface.Display;
                double dx=(p.X-start.X)/d.Scale,dy=(p.Y-start.Y)/d.Scale;
                if(mode==Mode.Move)
                {
                    if(!moved&&Math.Abs(dx)<4&&Math.Abs(dy)<4)return IntPtr.Zero;
                    moved=true;
                    var preview=s.MovePreview(space,d,start,p,original);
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
                if(mode!=Mode.None)
                {
                    releasing=true;try{Win.ReleaseCapture();}finally{releasing=false;}Finish(false);
                }
                return IntPtr.Zero;
            case Win.WM_CAPTURECHANGED:
                if(mode!=Mode.None&&!releasing)Finish(true);
                return IntPtr.Zero;
            case Win.WM_RBUTTONUP:
                if(mode==Mode.None&&OverlayControls.IsHeader(View.Bounds.W,View.Bounds.H,Sx(l),Sy(l)))
                    s.RequestMenu(space,Native.CursorPosition());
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
