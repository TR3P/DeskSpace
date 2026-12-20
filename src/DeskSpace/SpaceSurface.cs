using System;
using System.Collections.Generic;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using System.Linq;
using DeskSpace.Core;
namespace DeskSpace;

// Per Space: one fully mouse-transparent decoration window and one input window, each exactly the size of
// the Space. (Earlier builds used two windows the size of the whole monitor; a layered window keeps a bitmap for
// its entire area even where nothing is drawn.) The input window is zero-alpha except for the invisible title and
// narrow resize hit targets. No desktop icon is ever drawn here.
internal sealed class SpaceSurface : IDisposable
{
    private sealed class View
    {
        public Space Space=null!;
        public Window FillWindow=null!,InputWindow=null!;
        public Grid Decoration=null!,Input=null!;
        public Border Fill=null!,Header=null!;
        public TextBlock Title=null!;
        public ResizeIndicator Indicator=null!;
        public Box Bounds;
        public SpaceAppearance? Style;
        public int ClipVersion=-1;public Box ClipBounds;
    }
    private readonly NativeSession session;
    public Display Display{get;}
    private readonly Dictionary<Space,View> views=new();
    private bool closed;
    private Box[] lastHoles=[];
    private int holesVersion;
    private bool editOverride;
    private readonly DispatcherTimer editTimer=new(){Interval=TimeSpan.FromMilliseconds(50)};
    private ShellBridge.Snapshot? hitSnapshot;
    private readonly Dictionary<string,Box> hitCache=new(StringComparer.OrdinalIgnoreCase);
    private static readonly ControlTemplate ThumbTemplate=MakeTemplate();
    private static ControlTemplate MakeTemplate()
    {
        var f=new FrameworkElementFactory(typeof(Border));
        f.SetValue(Border.BackgroundProperty,new TemplateBindingExtension(Control.BackgroundProperty));
        return new ControlTemplate(typeof(Thumb)){VisualTree=f};
    }
    private static Thumb Thumb(Cursor cursor)=>new(){Background=Theme.TransparentHit,Cursor=cursor,Focusable=false,Template=ThumbTemplate};
    public SpaceSurface(NativeSession session,Display display)
    {
        this.session=session;Display=display;
        editTimer.Tick+=(_,_)=>UpdateModifiers();
    }
    private System.Drawing.Rectangle Physical(Box b)
    {
        var p=Display.Physical(b);
        return new((int)Math.Round(p.X),(int)Math.Round(p.Y),Math.Max(1,(int)Math.Round(p.W)),Math.Max(1,(int)Math.Round(p.H)));
    }
    private Window MakeWindow(FrameworkElement content,bool decoration,View view)
    {
        var rect=Physical(view.Bounds);
        var w=new Window{Title="Desk Space containers",WindowStyle=WindowStyle.None,ResizeMode=ResizeMode.NoResize,
            AllowsTransparency=true,ShowInTaskbar=false,ShowActivated=false,Background=Brushes.Transparent,
            WindowStartupLocation=WindowStartupLocation.Manual,Left=rect.X/Display.Scale,
            Top=rect.Y/Display.Scale,Width=view.Bounds.W,Height=view.Bounds.H,Content=content,UseLayoutRounding=true,
            SnapsToDevicePixels=true,FontFamily=new FontFamily("Segoe UI")};
        w.SourceInitialized+=(_,_)=>{
            var source=HwndSource.FromHwnd(new WindowInteropHelper(w).Handle);
            if(source!=null)
            {
                Native.MakeNonActivating(source.Handle,decoration);
                source.AddHook((IntPtr _,int message,IntPtr wp,IntPtr lp,ref bool handled)=>{
                    if(message==0x21){handled=true;return new IntPtr(3);}
                    if(message is 0x7E or 0x2E0)session.EnvironmentChanged();
                    return IntPtr.Zero;
                });
            }
            Displays.Place(w,Physical(view.Bounds));
        };
        return w;
    }
    private void Place(View v)
    {
        try{var rect=Physical(v.Bounds);Displays.Place(v.InputWindow,rect);Displays.Place(v.FillWindow,rect);}
        catch(Exception ex){Native.Log("Place Space window",ex);}
    }
    public void Lower(IntPtr native)
    {
        if(closed)return;
        // The input layer is inserted first; the decoration is directly below it.
        foreach(var v in views.Values){Native.SendToBack(v.InputWindow,native);Native.SendToBack(v.FillWindow,native);}
    }
    public void Show(bool visible)
    {
        if(closed)return;
        if(visible){foreach(var v in views.Values){if(!v.InputWindow.IsVisible)v.InputWindow.Show();if(!v.FillWindow.IsVisible)v.FillWindow.Show();}}
        else
        {
            editTimer.Stop();editOverride=false;
            foreach(var v in views.Values){v.ClipVersion=-1;v.Input.Clip=null;v.InputWindow.Hide();v.FillWindow.Hide();}
        }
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
        if(!lastHoles.SequenceEqual(holes)){lastHoles=holes;holesVersion++;}
        if(holes.Length==0)editOverride=false;
        foreach(var old in new List<Space>(views.Keys))
            if(!local.Contains(old)){var v=views[old];views.Remove(old);v.InputWindow.Close();v.FillWindow.Close();}
        foreach(var space in local)
        {
            if(!views.TryGetValue(space,out var view))views[space]=view=Build(space);
            view.Title.Text=space.Name;
            if(view.Style==null||view.Style!=space.Appearance)
            {
                view.Fill.Background=AppearanceBrushes.Fill(space.Appearance);
                view.Fill.BorderBrush=AppearanceBrushes.Edge(space.Appearance);
                view.Fill.BorderThickness=new Thickness(space.Appearance.BorderOnly?2:1);
                view.Header.Background=AppearanceBrushes.Header(space.Appearance);
                // Avoid stacking the translucent border and header over each other.
                view.Header.Margin=space.Appearance.BorderOnly?new Thickness(2,2,2,0):new Thickness(0);
                view.Header.CornerRadius=space.Appearance.BorderOnly?new CornerRadius(10,10,0,0):new CornerRadius(12,12,0,0);
                view.Style=space.Appearance;
            }
            SetBounds(view,space.Bounds.Clamp(Display.Width,Display.Height));
            ApplyClip(view);
        }
        UpdateModifiers();
    }
    // Excludes the native icons' real click rectangles from the Space's input window so Explorer keeps
    // those clicks. Coordinates are converted into the window's own space.
    private void ApplyClip(View v)
    {
        if(editOverride||lastHoles.Length==0){v.Input.Clip=null;v.ClipVersion=-1;return;}
        if(v.ClipVersion==holesVersion&&v.ClipBounds==v.Bounds)return;
        var cut=new GeometryGroup{FillRule=FillRule.Nonzero};
        foreach(var b in lastHoles)
            if(b.Intersects(v.Bounds))cut.Children.Add(new RectangleGeometry(new Rect(b.X-v.Bounds.X,b.Y-v.Bounds.Y,b.W,b.H)));
        v.ClipVersion=holesVersion;v.ClipBounds=v.Bounds;
        if(cut.Children.Count==0){v.Input.Clip=null;return;}
        // A very large base rectangle keeps the clip valid while the window grows during a resize preview.
        var clip=new CombinedGeometry(GeometryCombineMode.Exclude,new RectangleGeometry(new Rect(-20000,-20000,40000,40000)),cut);
        clip.Freeze();v.Input.Clip=clip;
    }
    // Ctrl+Alt grants deliberate access to covered Space controls without changing Explorer. Keyboard events
    // call this directly; the timer only runs while the override is held (to notice the mouse release that ends an
    // initiated drag) or when raw keyboard events are unavailable.
    public void UpdateModifiers()
    {
        if(closed)return;
        bool desired=lastHoles.Length>0&&(Native.EditModifierDown||(editOverride&&(Native.LeftDown||Native.RightDown)));
        if(desired!=editOverride){editOverride=desired;foreach(var v in views.Values)ApplyClip(v);}
        bool needTimer=lastHoles.Length>0&&(editOverride||!session.KeyEvents);
        if(needTimer&&!editTimer.IsEnabled)editTimer.Start();
        else if(!needTimer&&editTimer.IsEnabled)editTimer.Stop();
    }
    // Moves and sizes both windows of a Space. The window is the Space, so there is nothing else to position.
    private void SetBounds(View v,Box b)
    {
        if(v.Bounds==b)return;
        v.Bounds=b;Place(v);
    }
    private View Build(Space space)
    {
        var background=new Border{Background=AppearanceBrushes.Fill(space.Appearance),BorderBrush=AppearanceBrushes.Edge(space.Appearance),BorderThickness=new Thickness(1),CornerRadius=new CornerRadius(12),IsHitTestVisible=false};
        var decoration=new Grid{IsHitTestVisible=false,ClipToBounds=true};
        decoration.Children.Add(background);
        var grid=new Grid{Background=Brushes.Transparent,ClipToBounds=true};
        var heading=new Grid{Height=34,VerticalAlignment=VerticalAlignment.Top,Background=Theme.TransparentHit};
        var visualHeading=new Grid{Height=34,VerticalAlignment=VerticalAlignment.Top,IsHitTestVisible=false};
        decoration.Children.Add(visualHeading);
        // Only header intercepts clicks; all pixels within the container's body are transparent on this HWND.
        var header=new Border{Background=AppearanceBrushes.Header(space.Appearance),CornerRadius=new CornerRadius(12,12,0,0)};visualHeading.Children.Add(header);
        var label=Theme.Label(space.Name,13);label.Margin=new Thickness(12,0,12,0);label.VerticalAlignment=VerticalAlignment.Center;
        label.TextTrimming=TextTrimming.CharacterEllipsis;label.IsHitTestVisible=false;visualHeading.Children.Add(label);
        var drag=Thumb(Cursors.SizeAll);heading.Children.Add(drag);grid.Children.Add(heading);
        drag.PreviewMouseLeftButtonDown+=(_,e)=>{if(e.ClickCount==2){e.Handled=true;session.Rename(space,label);}};
        heading.MouseRightButtonUp+=(_,e)=>{e.Handled=true;session.Menu(space,heading,label);};
        Box original=default;System.Drawing.Point start=default;bool moved=false;
        drag.DragStarted+=(_,_)=>{original=space.Bounds;start=Native.CursorPosition();moved=false;session.BeginInteraction();};
        drag.DragDelta+=(_,_)=>{var p=Native.CursorPosition();double dx=(p.X-start.X)/Display.Scale,dy=(p.Y-start.Y)/Display.Scale;
            if(!moved&&Math.Abs(dx)<4&&Math.Abs(dy)<4)return;moved=true;
            SetBounds(views[space],new Box(original.X+dx,original.Y+dy,original.W,original.H).Clamp(Display.Width,Display.Height));};
        drag.DragCompleted+=(_,e)=>{var p=Native.CursorPosition();
            try{if(moved&&!e.Canceled)session.MoveSpace(space,Display,start,p,original);}finally{session.EndInteraction();}};
        var indicator=new ResizeIndicator{Visibility=Visibility.Hidden,IsHitTestVisible=false};Panel.SetZIndex(indicator,1);decoration.Children.Add(indicator);
        for(int sx=-1;sx<=1;sx++)for(int sy=-1;sy<=1;sy++)
            if(sx!=0||sy!=0)AddResize(grid,space,indicator,sx,sy);
        var view=new View{Space=space,Decoration=decoration,Fill=background,Input=grid,Title=label,Indicator=indicator,Header=header,Bounds=space.Bounds.Clamp(Display.Width,Display.Height)};
        view.FillWindow=MakeWindow(decoration,true,view);view.InputWindow=MakeWindow(grid,false,view);
        // No flash above other apps: show empty windows, position, then the session lowers them before the next draw.
        view.InputWindow.Show();view.FillWindow.Show();
        return view;
    }
    private void AddResize(Grid grid,Space space,ResizeIndicator indicator,int sx,int sy)
    {
        var thumb=Thumb(sx==0?Cursors.SizeNS:sy==0?Cursors.SizeWE:sx==sy?Cursors.SizeNWSE:Cursors.SizeNESW);
        thumb.HorizontalAlignment=sx<0?HorizontalAlignment.Left:sx>0?HorizontalAlignment.Right:HorizontalAlignment.Stretch;
        thumb.VerticalAlignment=sy<0?VerticalAlignment.Top:sy>0?VerticalAlignment.Bottom:VerticalAlignment.Stretch;
        thumb.Width=sx==0?double.NaN:sy==0?7:13;thumb.Height=sy==0?double.NaN:sx==0?7:13;
        grid.Children.Add(thumb);
        thumb.MouseEnter+=(_,_)=>indicator.Show(sx,sy);thumb.MouseLeave+=(_,_)=>{if(!thumb.IsDragging)indicator.Hide(sx,sy);};
        Box origin=default,next=default;System.Drawing.Point start=default;
        thumb.DragStarted+=(_,_)=>{session.BeginInteraction();origin=next=space.Bounds;start=Native.CursorPosition();indicator.Show(sx,sy);};
        thumb.DragDelta+=(_,_)=>{var p=Native.CursorPosition();next=session.ResizePreview(space,Display,origin,sx,sy,(p.X-start.X)/Display.Scale,(p.Y-start.Y)/Display.Scale);SetBounds(views[space],next);};
        thumb.DragCompleted+=(_,e)=>{if(!thumb.IsMouseOver)indicator.Hide(sx,sy);
            try{if(!e.Canceled&&next!=origin)session.ResizeSpace(space,Display,next);}finally{session.EndInteraction();}};
    }
    public void Dispose()
    {
        if(closed)return;closed=true;editTimer.Stop();
        foreach(var v in views.Values){v.InputWindow.Close();v.FillWindow.Close();}
        views.Clear();
    }
}
