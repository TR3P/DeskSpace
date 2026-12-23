using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using DeskSpace.Core;
namespace DeskSpace;

// The live session owns only Space geometry and decoration. Explorer is consulted
// solely for its desktop window handle/visibility, never for individual desktop items.
internal sealed class NativeSession : IDisposable
{
    private readonly Layout layout;
    private readonly LayoutStore store;
    private readonly Action<string> status;
    private readonly Func<bool?> startupEnabled;
    private readonly Action<bool> setStartup;
    private readonly UiTimer pulse=new(){Interval=TimeSpan.FromMilliseconds(50)};
    private readonly long startupStarted=Stopwatch.GetTimestamp();
    private bool initializing=true;
    private readonly UiTimer trim=new(){Interval=TimeSpan.FromSeconds(20)};
    private readonly UiTimer settle=new(){Interval=TimeSpan.FromMilliseconds(100)};
    private readonly Dictionary<string,SpaceSurface> surfaces=new();
    private readonly Native.ForegroundMonitor foreground;
    private Native.DesktopEvents? events;
    private IntPtr desktop;
    internal Native.DecorationLayer DecorationLayer{get;private set;}
    private Display[] displays=[];
    private bool desktopVisible,disposed,busy,topologyDirty=true,lowerQueued;
    private bool menuPending,menuOpen;
    private RenameBox? editor;
    private CustomizeWindow? customize;
    private SpaceDrawWindow? drawing;
    private readonly AlignmentGuideLayer guides=new();
    public bool SpacesVisible{get;private set;}=true;
    public bool Busy=>busy||menuPending||menuOpen||editor!=null||customize!=null||drawing!=null;

    public NativeSession(Layout layout,LayoutStore store,Action<string> status,Func<bool?> startupEnabled,Action<bool> setStartup)
    {
        this.layout=layout;this.store=store;this.status=status;this.startupEnabled=startupEnabled;this.setStartup=setStartup;
        foreground=new Native.ForegroundMonitor(()=>{
            if(disposed||lowerQueued)return;lowerQueued=true;
            Ui.Post(()=>{lowerQueued=false;LowerAll();});
        });
        settle.Tick+=(_,_)=>{settle.Stop();Refresh();UpdatePulseInterval();};
        pulse.Tick+=(_,_)=>Pulse();
        trim.Tick+=(_,_)=>{trim.Stop();if(!Busy)Native.TrimMemory();};
        Refresh();UpdatePulseInterval();if(!pulse.IsEnabled)pulse.Start();
    }
    private Display? FindDisplay(string id)=>displays.FirstOrDefault(d=>d.Id==id);
    private Display? Primary=>displays.FirstOrDefault(d=>d.Primary)??displays.FirstOrDefault();
    private bool DesktopUsable=>desktopVisible&&desktop!=IntPtr.Zero&&Native.IsWindow(desktop)&&Native.IsWindowVisible(desktop);
    private void Schedule()
    {
        if(disposed||settle.IsEnabled)return;
        // Shell notifications during initial discovery need not wait for the normal debounce.
        settle.Interval=TimeSpan.FromMilliseconds(initializing?10:100);
        settle.Start();
    }
    public void EnvironmentChanged()
    {
        if(disposed)return;
        topologyDirty=true;guides.Dispose();drawing?.Cancel();customize?.Cancel();Schedule();
    }
    private void Pulse()
    {
        if(disposed)return;
        if(initializing)
        {
            // Attempt discovery immediately on each startup pulse, without the steady-state settle timer.
            if(!Busy)Refresh();
            UpdatePulseInterval();
            return;
        }
        // Cheap lifetime/visibility fallback; no desktop icon enumeration or activity polling.
        if(customize!=null&&!DesktopUsable)customize.Cancel();
        if(DesktopUsable&&Native.FindDecorationLayer(desktop)!=DecorationLayer)LowerAll();
        if(!Busy&&(topologyDirty||desktop==IntPtr.Zero||!Native.IsWindow(desktop)||Native.IsWindowVisible(desktop)!=desktopVisible))
            Schedule();
    }
    private void UpdatePulseInterval()
    {
        double elapsed=Stopwatch.GetElapsedTime(startupStarted).TotalSeconds;
        int ms=!initializing||elapsed>=30?500:elapsed>=15?250:elapsed>=5?100:50;
        if(pulse.Interval.TotalMilliseconds==ms)return;
        bool running=pulse.IsEnabled;
        if(running)pulse.Stop();
        pulse.Interval=TimeSpan.FromMilliseconds(ms);
        if(running)pulse.Start();
    }
    private void WatchView(IntPtr next)
    {
        if(desktop==next)return;
        events?.Dispose();events=null;
        desktop=next;
        if(next!=IntPtr.Zero)events=new Native.DesktopEvents(next,()=>Ui.Post(Schedule));
    }
    private void Refresh()
    {
        if(disposed)return;
        if(customize!=null&&!DesktopUsable)customize.Cancel();
        if(Busy)return;
        bool changed=topologyDirty;
        var next=Native.DesktopView();
        bool visible=next!=IntPtr.Zero&&Native.IsWindowVisible(next);
        if(next!=desktop||visible!=desktopVisible)changed=true;
        WatchView(next);desktopVisible=visible;
        var layer=visible?Native.FindDecorationLayer(desktop):default;
        if(layer!=DecorationLayer)changed=true;
        DecorationLayer=layer;
        // At early logon, don't reconcile or persist layouts against an incomplete
        // monitor topology before Explorer has created its desktop.
        if(initializing&&desktop==IntPtr.Zero)
        {
            status("Waiting for the Windows desktop…");
            return;
        }
        if(topologyDirty||displays.Length==0)
        {
            var found=Displays.Read();
            if(found.Length==0){topologyDirty=true;HideSurfaces();if(!initializing)Schedule();return;}
            if(!found.SequenceEqual(displays))
            {
                foreach(var s in surfaces.Values)s.Dispose();surfaces.Clear();
                displays=found;changed=true;
                if(OverlayGeometry.Reconcile(layout,displays.Select(d=>d.Overlay).ToArray()))Save();
            }
            topologyDirty=false;
        }
        // A valid but hidden desktop is ready too: respect Windows' icon visibility
        // and return to the normal idle pulse instead of polling aggressively.
        initializing=false;
        if(!desktopVisible)
        {
            HideSurfaces();
            status(desktop==IntPtr.Zero?"Waiting for the Windows desktop…":"Windows desktop icons are hidden. Desk Space respects that setting.");
            return;
        }
        if(changed||surfaces.Count==0&&layout.Spaces.Count>0)Draw();
        status("Desk Space is displaying visual overlays.");
    }
    private void HideSurfaces()
    {
        guides.Dispose();
        foreach(var s in surfaces.Values)s.Show(false);
    }
    private void Save()
    {
        try{store.Save(layout);}catch(Exception ex){status("Layout save failed: "+ex.Message);Native.Log("Layout save",ex);}
    }
    public void RequestTrim(){if(!disposed){trim.Stop();trim.Start();}}
    private void Draw()
    {
        if(disposed)return;
        if(!SpacesVisible||!DesktopUsable){HideSurfaces();return;}
        foreach(var display in displays)
        {
            var spaces=OverlayGeometry.Visible(layout,display.Overlay);
            if(spaces.Count==0){if(surfaces.Remove(display.Id,out var empty))empty.Dispose();continue;}
            if(!surfaces.TryGetValue(display.Id,out var surface))surfaces[display.Id]=surface=new SpaceSurface(this,display);
            surface.Show(true);surface.Draw(spaces);
        }
        LowerAll();RequestTrim();
    }
    private void LowerAll()
    {
        if(disposed||(Busy&&customize==null)||!SpacesVisible||!DesktopUsable)return;
        DecorationLayer=Native.FindDecorationLayer(desktop);
        foreach(var s in surfaces.Values)s.Lower(desktop,DecorationLayer);
    }
    public void BeginInteraction(){busy=true;}
    public void EndInteraction(){guides.Dispose();busy=false;if(topologyDirty)Schedule();Draw();}
    private Box[] Peers(Display display,Space? except=null)
        =>layout.Spaces.Where(s=>s!=except&&s.MonitorId==display.Id)
            .Select(s=>s.Bounds.Clamp(display.Width,display.Height)).ToArray();
    private bool IntersectsSpace(Display display,Box bounds,Space? except=null)
        =>Peers(display,except).Any(bounds.Intersects);
    public void ToggleSpaces()
    {
        if(disposed||busy||menuPending||menuOpen)return;
        drawing?.Cancel();editor?.Cancel();customize?.Cancel();SpacesVisible=!SpacesVisible;
        if(SpacesVisible)Refresh();
        Draw();
    }
    public void CreateSpace()
    {
        if(disposed)return;
        if(drawing!=null){drawing.Cancel();return;}
        if(Busy||Native.AnyMouseDown)return;
        Refresh();
        if(!DesktopUsable){Inform("Show the Windows desktop icons before creating a Space.");return;}
        var pointer=Native.CursorPosition();
        var display=displays.FirstOrDefault(d=>d.Bounds.Contains(pointer))??Primary;
        if(display==null||topologyDirty)return;
        drawing=new SpaceDrawWindow(display,
            (raw,sx,sy)=>
            {
                var result=OverlayGeometry.Create(display.Local(raw),sx,sy,display.Width,display.Height,Peers(display));
                return (result.Bounds,!IntersectsSpace(display,result.Bounds),result.Guides);
            },
            selected=>
            {
                drawing=null;
                if(disposed)return;
                if(selected is Box b&&!topologyDirty&&DesktopUsable&&FindDisplay(display.Id)==display)
                {
                    if(!IntersectsSpace(display,b))
                    {
                        var space=new Space{Name="New Space",MonitorId=display.Id,Bounds=b};
                        layout.Spaces.Add(space);SpacesVisible=true;
                        Save();Draw();Rename(space);
                    }
                    else status("Space not created: the available area changed.");
                }
                if(topologyDirty)Schedule();
            });
        drawing.Open();
    }
    // Monitor-local DIPs are retained even across mixed-DPI/negative-coordinate displays.
    private Display MoveTarget(Display source,System.Drawing.Point pointer)
        =>displays.FirstOrDefault(d=>d.Bounds.Contains(pointer))??source;
    private AlignmentResult MovePlacement(Space space,Display source,Display target,System.Drawing.Point start,System.Drawing.Point pointer,Box original)
    {
        var work=new Box(source.Work.X,source.Work.Y,source.Work.Width,source.Work.Height);
        var raw=OverlayGeometry.Drag(original,work,source.Scale,target.Scale,start.X,start.Y,pointer.X,pointer.Y);
        return OverlayGeometry.Move(target.Local(raw),target.Width,target.Height,Peers(target,space));
    }
    public (Box Physical,double Scale) MovePreview(Space space,Display source,System.Drawing.Point start,System.Drawing.Point pointer,Box original)
    {
        var target=MoveTarget(source,pointer);
        var result=MovePlacement(space,source,target,start,pointer,original);
        if(!topologyDirty&&DesktopUsable)guides.Show(target,result.Guides,desktop);
        else guides.Dispose();
        return (target.Physical(result.Bounds),target.Scale);
    }
    public void MoveSpace(Space space,Display source,System.Drawing.Point start,System.Drawing.Point end,Box original)
    {
        if(!DesktopUsable||topologyDirty)return;
        var target=MoveTarget(source,end);
        var desired=MovePlacement(space,source,target,start,end,original).Bounds;
        if(IntersectsSpace(target,desired,space)){status("Spaces cannot overlap.");return;}
        space.MonitorId=target.Id;space.ReturnTo=null;space.SetBounds(desired);Save();
    }
    public Box ResizePreview(Space space,Display display,Box origin,int sx,int sy,double dx,double dy)
    {
        var result=OverlayGeometry.Resize(origin,sx,sy,dx,dy,display.Width,display.Height,Peers(display,space));
        if(!DesktopUsable||topologyDirty||IntersectsSpace(display,result.Bounds,space))
        {guides.Dispose();return origin;}
        guides.Show(display,result.Guides,desktop);
        return result.Bounds;
    }
    public void ResizeSpace(Space space,Display display,Box next)
    {
        if(!DesktopUsable||topologyDirty||IntersectsSpace(display,next,space))return;
        space.SetBounds(next,true);Save();
    }
    private SpaceSurface? SurfaceOf(Space space)=>surfaces.Values.FirstOrDefault(s=>s.ViewOf(space)!=null);
    public void Rename(Space space)
    {
        if(editor!=null||disposed)return;
        var surface=SurfaceOf(space);var rect=surface?.EditorRect(space);
        if(surface==null||rect==null)return;
        editor=new RenameBox(rect.Value,space.Name,surface.Display.Scale,
            text=>SurfaceOf(space)?.SetTitle(space,text),
            (save,text)=>
            {
                editor=null;
                if(disposed)return;
                if(save&&!string.IsNullOrWhiteSpace(text)){space.Name=text.Trim();Save();}
                else SurfaceOf(space)?.SetTitle(space,space.Name);
                Draw();if(topologyDirty)Schedule();
            });
    }
    public void RequestMenu(Space space,System.Drawing.Point position)
    {
        if(disposed||Busy||!SpacesVisible||!DesktopUsable)return;
        // Enter the Win32 menu loop only after the triggering mouse message and
        // any mouse capture have unwound. The pointer position is captured now.
        menuPending=true;
        Ui.Post(()=>
        {
            menuPending=false;
            if(disposed||Busy||topologyDirty||!SpacesVisible||!DesktopUsable||SurfaceOf(space)==null)return;
            Menu(space,position);
        });
    }
    private void Customize(Space space)
    {
        var surface=SurfaceOf(space);
        var view=surface?.ViewOf(space);
        if(disposed||Busy||surface==null||view==null)return;
        customize=new CustomizeWindow(surface.Display,surface.PhysicalRect(view.Bounds),space.Appearance,
            (style,backdrop)=>surface.PreviewAppearance(space,style,backdrop),
            style=>
            {
                customize=null;
                if(disposed)return;
                surface.PreviewAppearance(space,null,BackdropPreview.Basic);
                if(style!=null&&style!=space.Appearance){space.Appearance=style;Save();}
                Draw();Schedule();
            });
    }
    private void Menu(Space space,System.Drawing.Point position)
    {
        if(menuOpen||editor!=null||disposed)return;
        var menu=new PopupMenu();
        menu.Item("Rename Space",()=>Rename(space));
        menu.Separator();
        menu.Item("Customize…",()=>Customize(space));
        menu.ColorChoices(space.Appearance.Color,hex=>{space.Appearance=space.Appearance with {Color=hex};Save();});
        menu.Item("Reset appearance",()=>{space.Appearance=new();Save();});
        menu.Separator();
        menu.Item("Delete Space",()=>{layout.Spaces.Remove(space);Save();});
        menu.Separator();
        menu.Check("Start with Windows",startupEnabled(),enabled=>setStartup(enabled));
        Action? chosen=null;menuOpen=true;
        try{chosen=menu.Show(position.X,position.Y);}
        finally{menuOpen=false;}
        Ui.Post(()=>
        {
            if(disposed)return;
            try{chosen?.Invoke();}catch(Exception ex){Native.Log("Menu action",ex);}
            Draw();if(topologyDirty)Schedule();
        });
    }
    public void ClearSpaces()
    {
        if(Busy||layout.Spaces.Count==0)return;
        if(!Win.Ask("Remove all Space containers? Native icons and files will stay where they are."))return;
        layout.Spaces.Clear();Save();Draw();
    }
    private static void Inform(string text)=>Win.Info(text);
    public void Dispose()
    {
        if(disposed)return;disposed=true;pulse.Stop();settle.Stop();trim.Stop();foreground.Dispose();events?.Dispose();
        PopupMenu.CloseOpen();guides.Dispose();drawing?.Cancel();editor?.Cancel();customize?.Cancel();
        foreach(var surface in surfaces.Values)surface.Dispose();surfaces.Clear();Save();
    }
}
