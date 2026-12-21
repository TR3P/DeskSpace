using System;
using System.Collections.Generic;
using System.IO;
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
    private readonly UiTimer pulse=new(){Interval=TimeSpan.FromMilliseconds(500)};
    private readonly UiTimer trim=new(){Interval=TimeSpan.FromSeconds(20)};
    private readonly UiTimer settle=new(){Interval=TimeSpan.FromMilliseconds(100)};
    private readonly UiTimer editPoll=new(){Interval=TimeSpan.FromMilliseconds(50)};
    private readonly Dictionary<string,SpaceSurface> surfaces=new();
    private readonly Native.ForegroundMonitor foreground;
    private readonly Native.KeyboardSink keys;
    private Native.DesktopEvents? events;
    private IntPtr desktop;
    private Display[] displays=[];
    private bool desktopVisible,disposed,busy,topologyDirty=true,lowerQueued,editing;
    private bool menuOpen;
    private RenameBox? editor;
    private SpaceDrawWindow? drawing;
    public bool SpacesVisible{get;private set;}=true;
    public bool Busy=>busy||menuOpen||editor!=null||drawing!=null;

    public NativeSession(Layout layout,LayoutStore store,Action<string> status,Func<bool?> startupEnabled,Action<bool> setStartup)
    {
        this.layout=layout;this.store=store;this.status=status;this.startupEnabled=startupEnabled;this.setStartup=setStartup;
        foreground=new Native.ForegroundMonitor(()=>{
            if(disposed||lowerQueued)return;lowerQueued=true;
            Ui.Post(()=>{lowerQueued=false;LowerAll();});
        });
        keys=new Native.KeyboardSink(UpdateEditing);
        settle.Tick+=(_,_)=>{settle.Stop();Refresh();};
        pulse.Tick+=(_,_)=>Pulse();
        editPoll.Tick+=(_,_)=>UpdateEditing();
        trim.Tick+=(_,_)=>{trim.Stop();if(!Busy)Native.TrimMemory();};
        Refresh();pulse.Start();
    }
    private Display? FindDisplay(string id)=>displays.FirstOrDefault(d=>d.Id==id);
    private Display? Primary=>displays.FirstOrDefault(d=>d.Primary)??displays.FirstOrDefault();
    private bool DesktopUsable=>desktopVisible&&desktop!=IntPtr.Zero&&Native.IsWindow(desktop)&&Native.IsWindowVisible(desktop);
    private void Schedule()
    {
        if(!disposed&&!settle.IsEnabled)settle.Start();
    }
    public void EnvironmentChanged()
    {
        if(disposed)return;
        topologyDirty=true;drawing?.Cancel();Schedule();
    }
    private void Pulse()
    {
        if(disposed)return;
        // Cheap lifetime/visibility fallback; no desktop icon enumeration or activity polling.
        if(!Busy&&(topologyDirty||desktop==IntPtr.Zero||!Native.IsWindow(desktop)||Native.IsWindowVisible(desktop)!=desktopVisible))
            Schedule();
        // Recheck modifiers even if a keyboard notification was missed (e.g. lock/unlock).
        if(editing||Native.EditModifierDown||!keys.Installed)UpdateEditing();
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
        if(Busy)return;
        bool changed=topologyDirty;
        var next=Native.DesktopView();
        bool visible=next!=IntPtr.Zero&&Native.IsWindowVisible(next);
        if(next!=desktop||visible!=desktopVisible)changed=true;
        WatchView(next);desktopVisible=visible;
        if(topologyDirty||displays.Length==0)
        {
            var found=Displays.Read();
            if(found.Length==0){topologyDirty=true;HideSurfaces();Schedule();return;}
            if(!found.SequenceEqual(displays))
            {
                foreach(var s in surfaces.Values)s.Dispose();surfaces.Clear();
                displays=found;changed=true;
                if(OverlayGeometry.Reconcile(layout,displays.Select(d=>d.Overlay).ToArray()))Save();
            }
            topologyDirty=false;
        }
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
        foreach(var s in surfaces.Values)s.Show(false);
        editing=false;editPoll.Stop();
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
        editing=OverlayInputPolicy.ShowControls(SpacesVisible,desktopVisible,Native.EditModifierDown,editing&&busy);
        foreach(var display in displays)
        {
            var spaces=OverlayGeometry.Visible(layout,display.Overlay);
            if(spaces.Count==0){if(surfaces.Remove(display.Id,out var empty))empty.Dispose();continue;}
            if(!surfaces.TryGetValue(display.Id,out var surface))surfaces[display.Id]=surface=new SpaceSurface(this,display);
            surface.SetEditing(editing);surface.Show(true);surface.Draw(spaces);
        }
        UpdateEditPoll();LowerAll();RequestTrim();
    }
    private void UpdateEditing()
    {
        if(disposed)return;
        bool held=Native.EditModifierDown;
        bool captured=editing&&busy;
        bool desired=(held||captured)&&surfaces.Count>0&&OverlayInputPolicy.ShowControls(SpacesVisible,DesktopUsable,held,captured);
        if(desired!=editing)
        {
            editing=desired;
            foreach(var surface in surfaces.Values)surface.SetEditing(editing);
            LowerAll();
        }
        UpdateEditPoll();
    }
    private void UpdateEditPoll()
    {
        // Raw input handles transitions without continuous polling. Poll fast only
        // during editing (or if raw input registration failed), to release controls safely.
        bool need=SpacesVisible&&desktopVisible&&surfaces.Count>0&&(editing||!keys.Installed);
        if(need&&!editPoll.IsEnabled)editPoll.Start();
        else if(!need&&editPoll.IsEnabled)editPoll.Stop();
    }
    private void LowerAll()
    {
        if(disposed||Busy||!SpacesVisible||!DesktopUsable)return;
        foreach(var s in surfaces.Values)s.Lower(desktop);
    }
    public void BeginInteraction(){busy=true;}
    public void EndInteraction(){busy=false;if(topologyDirty)Schedule();Draw();}
    private Box SnapRegion(Display display,Box bounds,OverlayGridSettings grid)
        =>OverlayGeometry.Create(bounds,display.Width,display.Height,grid);
    private bool IntersectsSpace(Display display,Box bounds,Space? except=null)
        =>layout.Spaces.Any(s=>s!=except&&s.MonitorId==display.Id&&s.Bounds.Clamp(display.Width,display.Height).Intersects(bounds));
    public void SetGrid(OverlayGridSettings grid)
    {
        if(disposed||Busy)return;
        layout.OverlayGrid=grid.Normalize();Save();
        // Existing rectangles are deliberately unchanged. New geometry uses the selected grid.
    }
    public void ToggleSpaces()
    {
        if(disposed||busy||menuOpen)return;
        drawing?.Cancel();editor?.Cancel();SpacesVisible=!SpacesVisible;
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
        var grid=layout.OverlayGrid;
        drawing=new SpaceDrawWindow(display,
            raw=>{var b=SnapRegion(display,display.Local(raw),grid);return (b,!IntersectsSpace(display,b));},
            raw=>
            {
                drawing=null;
                if(disposed)return;
                if(raw is Box selected&&!topologyDirty&&DesktopUsable&&FindDisplay(display.Id)==display&&grid==layout.OverlayGrid)
                {
                    var b=SnapRegion(display,display.Local(selected),grid);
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
    public (Box Physical,double Scale) MovePreview(Display source,System.Drawing.Point start,System.Drawing.Point pointer,Box original)
    {
        var target=MoveTarget(source,pointer);
        var work=new Box(source.Work.X,source.Work.Y,source.Work.Width,source.Work.Height);
        return (OverlayGeometry.Drag(original,work,source.Scale,target.Scale,start.X,start.Y,pointer.X,pointer.Y),target.Scale);
    }
    public void MoveSpace(Space space,Display source,System.Drawing.Point start,System.Drawing.Point end,Box original)
    {
        if(!DesktopUsable||topologyDirty)return;
        var target=MoveTarget(source,end);
        var preview=MovePreview(source,start,end,original);
        var desired=OverlayGeometry.Move(target.Local(preview.Physical),target.Width,target.Height,layout.OverlayGrid);
        if(IntersectsSpace(target,desired,space)){status("Spaces cannot overlap.");return;}
        space.MonitorId=target.Id;space.ReturnTo=null;space.SetBounds(desired);Save();
    }
    public Box ResizePreview(Space space,Display display,Box origin,int sx,int sy,double dx,double dy)
    {
        var candidate=OverlayGeometry.Resize(origin,sx,sy,dx,dy,display.Width,display.Height,layout.OverlayGrid);
        return IntersectsSpace(display,candidate,space)?origin:candidate;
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
    public void Menu(Space space)
    {
        if(menuOpen||editor!=null||disposed)return;
        var menu=new PopupMenu();
        menu.Item("Rename Space",()=>Rename(space));
        menu.Separator();
        menu.ColorChoices(space.Appearance.Color,hex=>{space.Appearance=space.Appearance with {Color=hex};Save();});
        menu.Item(space.Appearance.BorderOnly?"Show filled background":"Border-only mode",()=>{space.Appearance=space.Appearance with {BorderOnly=!space.Appearance.BorderOnly};Save();});
        menu.Item("Reset appearance",()=>{space.Appearance=new();Save();});
        menu.Separator();
        menu.Item("Delete Space",()=>{layout.Spaces.Remove(space);Save();});
        menu.Separator();
        menu.Check("Start with Windows",startupEnabled(),enabled=>setStartup(enabled));
        Action? chosen=null;menuOpen=true;
        try{var p=Native.CursorPosition();chosen=menu.Show(p.X,p.Y);}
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
    public void ImportLegacy()
    {
        if(Busy)return;
        var path=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"DeskSpace","layout.json");
        if(!File.Exists(path)){Inform("No Desk Space 0.2 layout was found.");return;}
        if(layout.Spaces.Count!=0){Inform("Import is only available when the current layout is empty, to avoid replacing your Spaces.");return;}
        if(!Win.Ask("Import the 0.2 Space containers? No desktop icons will be repositioned and the old layout file will not change."))return;
        try
        {
            var old=LayoutStore.Parse(File.ReadAllText(path));if(old==null)return;old.NormalizeOverlay();
            Refresh();if(displays.Length==0)return;
            int skipped=0;
            foreach(var source in old.Spaces)
            {
                var display=FindDisplay(source.MonitorId)??Primary;
                if(display==null){skipped++;continue;}
                var wanted=source.Bounds.Clamp(display.Width,display.Height);
                var free=GridPlacement.NearestFree(wanted,display.Width,display.Height,
                    layout.Spaces.Where(s=>s.MonitorId==display.Id).Select(s=>s.Bounds));
                if(free is not Box b){skipped++;continue;}
                layout.Spaces.Add(new Space{Name=source.Name,MonitorId=display.Id,Bounds=b,Appearance=source.Appearance});
            }
            Save();Draw();Inform($"Imported {layout.Spaces.Count} Space(s). {skipped} could not fit. Desktop icons were not changed.");
        }
        catch(Exception ex){Inform("Could not import: "+ex.Message);}
    }
    private static void Inform(string text)=>Win.Info(text);
    public void Dispose()
    {
        if(disposed)return;disposed=true;pulse.Stop();settle.Stop();trim.Stop();editPoll.Stop();foreground.Dispose();keys.Dispose();events?.Dispose();
        PopupMenu.CloseOpen();drawing?.Cancel();editor?.Cancel();
        foreach(var surface in surfaces.Values)surface.Dispose();surfaces.Clear();Save();
    }
}
