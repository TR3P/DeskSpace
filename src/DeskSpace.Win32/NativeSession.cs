using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using DeskSpace.Core;
namespace DeskSpace;

internal sealed class NativeSession : IDisposable
{
    private readonly Layout layout;
    private readonly LayoutStore store;
    private readonly Action<string> status;
    private readonly Func<bool?> startupEnabled;
    private readonly Action<bool> setStartup;
    private readonly UiTimer pulse=new(){Interval=TimeSpan.FromMilliseconds(1000)};
    private readonly UiTimer trim=new(){Interval=TimeSpan.FromSeconds(20)};
    private readonly UiTimer settle=new(){Interval=TimeSpan.FromMilliseconds(450)};
    private readonly Dictionary<string,SpaceSurface> surfaces=new();
    private readonly Native.ForegroundMonitor foreground;
    private readonly Native.KeyboardSink keys;
    private long lastFallback;
    private Native.DesktopEvents? events;
    private ShellBridge.Snapshot? current;
    private Display[] displays=[];
    private bool disposed,busy,topologyDirty=true,lowerQueued,wasMouseDown;
    private uint inputStamp;
    private bool menuOpen;
    private RenameBox? editor;
    private SpaceDrawWindow? drawing;
    public bool SpacesVisible{get;private set;}=true;
    // True when keyboard events arrive by message; Space surfaces then need no modifier polling.
    public bool KeyEvents=>keys.Installed;
    public bool Busy=>busy||menuOpen||editor!=null||drawing!=null;
    public NativeSession(Layout layout,LayoutStore store,Action<string> status,Func<bool?> startupEnabled,Action<bool> setStartup)
    {
        this.layout=layout;this.store=store;this.status=status;this.startupEnabled=startupEnabled;this.setStartup=setStartup;
        foreground=new Native.ForegroundMonitor(()=>{
            if(disposed||lowerQueued)return;lowerQueued=true;
            Ui.Post(()=>{lowerQueued=false;LowerAll();if(current!=null&&Native.DesktopForeground(current.View))Schedule();});
        });
        keys=new Native.KeyboardSink(()=>{
            if(disposed)return;
            foreach(var s in surfaces.Values)s.UpdateModifiers();
            // Arrow-key moves, Delete, F2 and similar edits on a focused desktop.
            if(current!=null&&Native.DesktopForeground(current.View))ScheduleIfStopped();
        });
        settle.Tick+=(_,_)=>{settle.Stop();if(Busy||Native.LeftDown||Native.RightDown){Schedule();return;}Refresh();};
        pulse.Tick+=(_,_)=>Pulse();
        trim.Tick+=(_,_)=>{trim.Stop();if(!Busy)Native.TrimMemory();};
        Refresh();pulse.Start();
    }
    private Display? FindDisplay(string id)=>displays.FirstOrDefault(d=>d.Id==id);
    private Display? At(System.Drawing.Point point)=>displays.FirstOrDefault(d=>d.Work.Contains(point));
    private Display? Primary=>displays.FirstOrDefault(d=>d.Primary)??displays.FirstOrDefault();
    private void Schedule()
    {
        if(disposed)return;settle.Stop();settle.Start();
    }
    public void EnvironmentChanged(){topologyDirty=true;drawing?.Cancel();Schedule();}
    private void Pulse()
    {
        if(disposed)return;
        if(current==null||!Native.IsWindow(current.View)||Native.IsWindowVisible(current.View)!=current.Visible)
        {ScheduleIfStopped();return;}
        // No idle Shell enumeration while another app owns the foreground. Cheap input
        // activity check is a fallback for Explorer builds that omit item location events.
        bool down=Native.LeftDown||Native.RightDown;
        uint stamp=Native.InputStamp();
        if(Native.DesktopForeground(current.View)&&!down)
        {
            // A released button is a likely icon move; refresh immediately. Any other input (mouse movement) only
            // triggers the fallback at a low rate, since the Explorer event hook reports real changes.
            long now=Environment.TickCount64;
            if(wasMouseDown||(stamp!=inputStamp&&now-lastFallback>=4000)){lastFallback=now;ScheduleIfStopped();}
        }
        wasMouseDown=down;inputStamp=stamp;
    }
    private void ScheduleIfStopped(){if(!settle.IsEnabled)settle.Start();}
    private void WatchView(ShellBridge.Snapshot next)
    {
        if(current?.View==next.View&&events!=null)return;
        events?.Dispose();
        events=new Native.DesktopEvents(next.View,()=>Ui.Post(Schedule));
    }
    private void Refresh()
    {
        if(disposed)return;if(Busy){ScheduleIfStopped();return;}
        var next=ShellBridge.Read();
        if(next==null||!next.Visible)
        {
            if(next!=null){WatchView(next);current=next;}else{current=null;events?.Dispose();events=null;}
            foreach(var s in surfaces.Values)s.Show(false);
            status(next==null?"Waiting for the Windows desktop…":"Windows desktop icons are hidden. Desk Space respects that setting.");
            return;
        }
        WatchView(next);
        // Nothing changed since the last pass: skip membership, hit-testing and drawing entirely.
        if(!topologyDirty&&displays.Length!=0&&Same(current,next))return;
        current=next;
        if(topologyDirty||displays.Length==0)
        {
            var changed=Displays.Read();
            if(changed.Length==0){ScheduleIfStopped();return;}
            if(!changed.SequenceEqual(displays))
            {
                foreach(var s in surfaces.Values)s.Dispose();surfaces.Clear();
                displays=changed;RelocateHomes();
            }
            topologyDirty=false;
        }
        ReconcileMembership(SpacesVisible);
        Draw();
        status(current.AutoArrange?"Windows Auto arrange icons is enabled. Desk Space will not reposition icons.":"Desk Space is organizing native Windows icons.");
    }
    private static bool Same(ShellBridge.Snapshot? a,ShellBridge.Snapshot b)=>a!=null&&a.Visible&&a.View==b.View&&a.AutoArrange==b.AutoArrange&&
        a.IconSize==b.IconSize&&a.CellWidth==b.CellWidth&&a.CellHeight==b.CellHeight&&a.Entries.SequenceEqual(b.Entries);
    private ShellBridge.Snapshot? Fresh()
    {
        var next=ShellBridge.Read();
        if(next==null||!next.Visible){status("The Windows desktop is unavailable or its icons are hidden.");return null;}
        WatchView(next);current=next;return next;
    }
    private List<string> Members(Space space,ShellBridge.Snapshot snap,Display display)
    {
        var interior=NativeArrangement.Interior(display.Physical(space.Bounds),display.Scale);
        return snap.Entries.Where(e=>NativeArrangement.AnchorInside(interior,e.X,e.Y,snap.IconSize)).Select(e=>e.Key).ToList();
    }
    private void ReconcileMembership(bool expand=true)
    {
        if(current==null||!current.Visible)return;
        var claimed=new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        bool dirty=false;
        foreach(var space in layout.Spaces)
        {
            var display=FindDisplay(space.MonitorId);if(display==null)continue; // retain disconnected home membership
            var b=space.Bounds.Clamp(display.Width,display.Height);
            if(b!=space.Bounds){space.Bounds=b;dirty=true;}
            var members=Members(space,current,display).Where(claimed.Add).ToList();
            // Native order is authoritative; preserve the stored ordering where possible.
            var set=members.ToHashSet(StringComparer.OrdinalIgnoreCase);
            var ordered=space.Items.Where(set.Contains).Concat(members.Where(x=>!space.Items.Contains(x,StringComparer.OrdinalIgnoreCase))).ToList();
            if(!space.Items.SequenceEqual(ordered,StringComparer.OrdinalIgnoreCase))
            {
                if(expand&&!current.AutoArrange&&ordered.Any(x=>!space.Items.Contains(x,StringComparer.OrdinalIgnoreCase)))
                    ExpandForNativeDrop(space,display,current,ordered);
                space.Items=ordered;dirty=true;
            }
        }
        if(dirty)Save();
    }
    private void ExpandForNativeDrop(Space space,Display display,ShellBridge.Snapshot snap,IReadOnlyList<string> members)
    {
        var set=members.ToHashSet(StringComparer.OrdinalIgnoreCase);
        var footprints=snap.Entries.Where(e=>set.Contains(e.Key)).Select(e=>display.Local(snap.Footprint(e))).ToArray();
        if(footprints.Length==0)return;
        var grid=display.Grid(snap);var b=space.Bounds;
        double left=Math.Max(0,Math.Ceiling((b.X+12-footprints.Min(f=>f.X))/grid.CellWidth))*grid.CellWidth;
        double right=Math.Max(0,Math.Ceiling((footprints.Max(f=>f.Right)-(b.Right-12))/grid.CellWidth))*grid.CellWidth;
        double top=Math.Max(0,Math.Ceiling((b.Y+46-footprints.Min(f=>f.Y))/grid.CellHeight))*grid.CellHeight;
        double bottom=Math.Max(0,Math.Ceiling((footprints.Max(f=>f.Bottom)-(b.Bottom-12))/grid.CellHeight))*grid.CellHeight;
        var grown=new Box(b.X-left,b.Y-top,b.W+left+right,b.H+top+bottom);
        if(grown==b||grown.X<0||grown.Y<0||grown.Right>display.Width||grown.Bottom>display.Height||
            Obstacles(display,snap,space,members).Any(grown.Intersects))return;
        space.SetBounds(grown,true);
    }
    private void Save()
    {
        try{store.Save(layout);}catch(Exception ex){status("Layout save failed: "+ex.Message);Native.Log("Layout save",ex);}
    }
    public void RequestTrim(){if(!disposed){trim.Stop();trim.Start();}}
    private void Draw()
    {
        if(disposed)return;
        if(!SpacesVisible||current==null||!current.Visible)
        {foreach(var surface in surfaces.Values)surface.Show(false);return;}
        foreach(var display in displays)
        {
            var spaces=layout.Spaces.Where(s=>s.MonitorId==display.Id).ToArray();
            if(spaces.Length==0){if(surfaces.Remove(display.Id,out var empty))empty.Dispose();continue;}
            if(!surfaces.TryGetValue(display.Id,out var surface))surfaces[display.Id]=surface=new SpaceSurface(this,display);
            surface.Show(true);surface.Draw(spaces,current);
        }
        LowerAll();RequestTrim();
    }
    private void LowerAll()
    {
        if(disposed||Busy||current==null||!current.Visible||!Native.IsWindow(current.View))return;
        foreach(var s in surfaces.Values)s.Lower(current.View);
    }
    private List<Box> Obstacles(Display display,ShellBridge.Snapshot snap,Space? exclude,IEnumerable<string> members)
    {
        var set=members.ToHashSet(StringComparer.OrdinalIgnoreCase);
        return layout.Spaces.Where(s=>s!=exclude&&s.MonitorId==display.Id).Select(s=>s.Bounds)
            .Concat(snap.Entries.Where(e=>!set.Contains(e.Key)).Select(e=>display.Local(snap.Footprint(e)))
                .Where(b=>b.Intersects(new Box(0,0,display.Width,display.Height)))).ToList();
    }
    private Dictionary<string,(int X,int Y)>? Plan(Space space,Display display,Box bounds,ShellBridge.Snapshot snap,IReadOnlyList<string> members)
    {
        if(Obstacles(display,snap,space,members).Any(bounds.Intersects))return null;
        var area=NativeArrangement.Interior(display.Physical(bounds),display.Scale);
        var memberSet=members.ToHashSet(StringComparer.OrdinalIgnoreCase);
        var blocked=snap.Entries.Where(e=>!memberSet.Contains(e.Key)).Select(snap.Footprint).ToArray();
        // Native icons often share a grid phase within a display. Respect it first and
        // allow an unaligned plan only if no slots fit that phase; Shell readback verifies.
        var anchor=snap.Entries.FirstOrDefault(e=>display.Work.Contains(e.X,e.Y));
        var aligned=anchor==null?null:NativeArrangement.Plan(area,snap.IconSize,snap.CellWidth,snap.CellHeight,members,blocked,(anchor.X,anchor.Y));
        return aligned??NativeArrangement.Plan(area,snap.IconSize,snap.CellWidth,snap.CellHeight,members,blocked);
    }
    private bool Apply(Space space,Display display,Box bounds,IReadOnlyList<string> wanted,bool resize=false)
    {
        var snap=current;
        if(snap==null||!snap.Visible||snap.AutoArrange)return false;
        var exists=snap.Entries.Select(e=>e.Key).ToHashSet(StringComparer.OrdinalIgnoreCase);
        var members=wanted.Where(exists.Contains).Distinct(StringComparer.OrdinalIgnoreCase).ToArray();
        var plan=Plan(space,display,bounds,snap,members);
        if(plan==null)return false;
        var area=NativeArrangement.Interior(display.Physical(bounds),display.Scale);
        var original=snap.Entries.Where(e=>plan.ContainsKey(e.Key)).ToDictionary(e=>e.Key,e=>(e.X,e.Y),StringComparer.OrdinalIgnoreCase);
        bool alreadyFits=resize&&snap.Entries.Where(e=>plan.ContainsKey(e.Key)).All(e=>NativeArrangement.Contains(area,snap.Footprint(e),3));
        if(!alreadyFits&&plan.Count>0)
        {
            try{SaveOriginal(snap);}catch(Exception ex){Native.Log("Save original positions",ex);status("Could not back up original icon positions. No positioning attempted.");return false;}
            if(!ShellBridge.Position(snap,plan))
            {
                var failed=ShellBridge.Read();
                if(failed!=null&&failed.View==snap.View&&failed.Visible&&!failed.AutoArrange)
                    ShellBridge.Position(failed,original);
                current=ShellBridge.Read()??snap;
                return false;
            }
            // Reads are bounded to the explicit user action, not continuous background reconstruction.
            ShellBridge.Snapshot? verified=ShellBridge.Read();
            bool Fits(ShellBridge.Snapshot? v)=>v!=null&&v.Visible&&v.View==snap.View&&members.All(key=>v.Entries.Any(e=>
                string.Equals(e.Key,key,StringComparison.OrdinalIgnoreCase)&&NativeArrangement.AnchorInside(area,e.X,e.Y,v.IconSize)));
            if(!Fits(verified)){System.Threading.Thread.Sleep(100);verified=ShellBridge.Read();}
            if(!Fits(verified))
            {
                if(verified!=null&&verified.View==snap.View&&!verified.AutoArrange&&verified.Visible)ShellBridge.Position(verified,original);
                current=ShellBridge.Read()??snap;
                Native.Log("Native icon positioning did not verify; attempted rollback");
                return false;
            }
            current=verified;
        }
        space.MonitorId=display.Id;space.SetBounds(bounds,resize);space.Items=members.ToList();return true;
    }
    private sealed record OriginalPositions(string[] Monitors,Dictionary<string,Position> Positions);
    private sealed record Position(int X,int Y);
    private string OriginalPath=>Path.Combine(store.Folder,"original-positions.json");
    private void SaveOriginal(ShellBridge.Snapshot snap)
    {
        if(File.Exists(OriginalPath))return;
        // First deliberate repositioning saves an independent physical-coordinate snapshot.
        Directory.CreateDirectory(store.Folder);
        var original=new OriginalPositions(displays.Select(d=>$"{d.Id}|{d.Work}|{d.Dpi}").ToArray(),
            snap.Entries.ToDictionary(e=>e.Key,e=>new Position(e.X,e.Y),StringComparer.OrdinalIgnoreCase));
        using var fs=new FileStream(OriginalPath,FileMode.CreateNew,FileAccess.Write,FileShare.None);
        JsonSerializer.Serialize(fs,original);fs.Flush(true);
    }
    public void RestoreOriginal()
    {
        if(Busy)return;
        try
        {
            if(!File.Exists(OriginalPath)){Inform("No native icon positions have been changed by this installation.");return;}
            var original=JsonSerializer.Deserialize<OriginalPositions>(File.ReadAllText(OriginalPath));
            var snap=Fresh();
            if(original==null||snap==null||snap.AutoArrange||!original.Monitors.SequenceEqual(displays.Select(d=>$"{d.Id}|{d.Work}|{d.Dpi}")))
            {Inform("Restore requires the original monitor arrangement and Windows Auto arrange icons turned off.");return;}
            if(!Win.Ask("Restore the saved native icon positions? Files will not be moved or deleted."))return;
            var existing=snap.Entries.Select(e=>e.Key).ToHashSet(StringComparer.OrdinalIgnoreCase);
            var desired=original.Positions.Where(k=>existing.Contains(k.Key)).ToDictionary(k=>k.Key,k=>(k.Value.X,k.Value.Y),StringComparer.OrdinalIgnoreCase);
            if(!ShellBridge.Position(snap,desired))Inform("Windows did not accept the restore request.");
            else status("Native positions restored where Windows accepted them.");
            Refresh();
        }
        catch(Exception ex){Inform("Could not restore positions: "+ex.Message);}
    }
    private void RelocateHomes()
    {
        if(current==null||displays.Length==0)return;
        bool changed=false;
        foreach(var space in layout.Spaces)
        {
            if(string.IsNullOrWhiteSpace(space.MonitorId)){space.MonitorId=Primary!.Id;changed=true;}
            var present=FindDisplay(space.MonitorId);
            var home=space.ReturnTo==null?null:FindDisplay(space.ReturnTo.MonitorId);
            if(present!=null&&home==null)continue;
            var origin=space.ReturnTo??new MonitorReturn(space.MonitorId,space.Bounds);
            if(current.AutoArrange)continue;
            var candidates=home!=null?new[]{home}:displays.OrderByDescending(d=>d.Primary).ToArray();
            foreach(var dst in candidates)
            {
                var desired=origin.Bounds.Clamp(dst.Width,dst.Height);
                var free=GridPlacement.NearestFree(desired,dst.Width,dst.Height,Obstacles(dst,current,space,space.Items));
                if(free==null)continue;
                if(Apply(space,dst,free.Value,space.Items))
                {space.ReturnTo=home!=null?null:origin;changed=true;break;}
            }
        }
        if(changed)Save();
    }
    public void BeginInteraction(){busy=true;}
    public void EndInteraction(){busy=false;Draw();ScheduleIfStopped();}
    private Box SnapRegion(Display display,Box bounds,ShellBridge.Snapshot snap)
    {
        var anchor=snap.Entries.FirstOrDefault(e=>display.Work.Contains(e.X,e.Y))??snap.Entries.FirstOrDefault();
        return display.Local(NativeArrangement.SnapRegion(display.Physical(bounds),
            new Box(display.Work.X,display.Work.Y,display.Work.Width,display.Work.Height),
            snap.IconSize,snap.CellWidth,snap.CellHeight,display.Scale,anchor==null?null:(anchor.X,anchor.Y)));
    }
    private bool IntersectsSpace(Display display,Box bounds,Space? except=null)
        =>layout.Spaces.Any(s=>s!=except&&s.MonitorId==display.Id&&s.Bounds.Intersects(bounds));
    public void ToggleSpaces()
    {
        if(disposed||busy||menuOpen)return;
        drawing?.Cancel();
        editor?.Cancel();
        SpacesVisible=!SpacesVisible;
        if(SpacesVisible)
        {
            // Refresh before showing so a hidden/restarted Explorer is not exposed.
            Refresh();Draw();
        }
        else Draw();
    }
    public void CreateSpace()
    {
        if(disposed)return;
        if(drawing!=null){drawing.Cancel();return;}
        if(Busy||Native.AnyMouseDown)return;
        Refresh();
        var snap=Fresh();
        if(snap==null){Inform("Show the Windows desktop icons before creating a Space.");return;}
        var pointer=Native.CursorPosition();
        var display=displays.FirstOrDefault(d=>d.Bounds.Contains(pointer))??Primary;
        if(display==null||topologyDirty)return;
        // The preview uses exactly the same grid and overlap rules as the final drop.
        drawing=new SpaceDrawWindow(display,
            raw=>{var b=SnapRegion(display,display.Local(raw),snap);return (b,!IntersectsSpace(display,b));},
            raw=>
            {
                drawing=null;
                if(disposed)return;
                if(raw is Box selected&&!topologyDirty)
                {
                    var fresh=Fresh();
                    if(fresh!=null&&FindDisplay(display.Id)==display)
                    {
                        var b=SnapRegion(display,display.Local(selected),fresh);
                        if(b==SnapRegion(display,display.Local(selected),snap)&&!IntersectsSpace(display,b))
                        {
                            var space=new Space{Name="New Space",MonitorId=display.Id,Bounds=b};
                            layout.Spaces.Add(space);SpacesVisible=true;
                            ReconcileMembership(false);Save();Draw();Rename(space);
                        }
                        else status("Space not created: the desktop grid or available area changed.");
                    }
                }
                ScheduleIfStopped();
            });
        drawing.Open();
    }
    // Use the complete monitor bounds (including its taskbar) to identify a drag
    // destination. Only the final snapped placement uses the usable work area.
    private Display MoveTarget(Display source,System.Drawing.Point pointer)
        =>displays.FirstOrDefault(d=>d.Bounds.Contains(pointer))??source;
    public (Box Physical,double Scale) MovePreview(Display source,System.Drawing.Point start,System.Drawing.Point pointer,Box original)
    {
        var target=MoveTarget(source,pointer);
        var work=new Box(source.Work.X,source.Work.Y,source.Work.Width,source.Work.Height);
        return (NativeArrangement.DragRegion(original,work,source.Scale,target.Scale,start.X,start.Y,pointer.X,pointer.Y),target.Scale);
    }
    public void MoveSpace(Space space,Display source,System.Drawing.Point start,System.Drawing.Point end,Box original)
    {
        var snap=Fresh();if(snap==null)return;
        var target=MoveTarget(source,end);
        var preview=MovePreview(source,start,end,original);
        var desired=SnapRegion(target,target.Local(preview.Physical),snap);
        if(IntersectsSpace(target,desired,space)){status("Spaces cannot overlap.");return;}
        space.MonitorId=target.Id;space.ReturnTo=null;space.SetBounds(desired);
        ReconcileMembership(false);Save();
    }
    public Box ResizePreview(Space space,Display display,Box origin,int sx,int sy,double dx,double dy)
    {
        if(current==null)return origin;
        var aligned=SnapRegion(display,origin,current);
        var candidate=display.Grid(current).Resize(aligned,sx,sy,dx,dy,display.Width,display.Height);
        return IntersectsSpace(display,candidate,space)?origin:candidate;
    }
    public void ResizeSpace(Space space,Display display,Box next)
    {
        var snap=Fresh();if(snap==null)return;
        if(IntersectsSpace(display,next,space))return;
        space.SetBounds(next,true);ReconcileMembership(false);Save();
    }
    private void Arrange(Space space,bool sort)
    {
        var snap=Fresh();var display=FindDisplay(space.MonitorId);if(snap==null||display==null)return;
        var members=Members(space,snap,display);
        if(sort)members=members.OrderBy(x=>Path.GetFileName(x),StringComparer.CurrentCultureIgnoreCase).ToList();
        if(Apply(space,display,space.Bounds,members))Save();else Inform("Turn off Windows Auto arrange, or make additional room in this Space.");
        Draw();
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
                Draw();ScheduleIfStopped();
            });
    }
    public void Menu(Space space)
    {
        if(menuOpen||editor!=null||disposed)return;
        var menu=new PopupMenu();
        menu.Item("Rename Space",()=>Rename(space));
        menu.Item("Arrange icons",()=>Arrange(space,false));
        menu.Item("Sort by name",()=>Arrange(space,true));
        menu.Separator();
        menu.ColorChoices(space.Appearance.Color,hex=>{space.Appearance=space.Appearance with {Color=hex};Save();});
        menu.Item(space.Appearance.BorderOnly?"Show filled background":"Border-only mode",()=>{space.Appearance=space.Appearance with {BorderOnly=!space.Appearance.BorderOnly};Save();});
        menu.Item("Reset appearance",()=>{space.Appearance=new();Save();});
        menu.Separator();
        menu.Item("Delete Space",()=>{layout.Spaces.Remove(space);Save();});
        menu.Separator();
        menu.Check("Start with Windows",startupEnabled(),enabled=>setStartup(enabled));
        Action? chosen=null;
        menuOpen=true;
        try{var p=Native.CursorPosition();chosen=menu.Show(p.X,p.Y);}
        finally{menuOpen=false;}
        // Run the choice after the menu loop (and this mouse message) have unwound.
        Ui.Post(()=>
        {
            if(disposed)return;
            try{chosen?.Invoke();}catch(Exception ex){Native.Log("Menu action",ex);}
            Draw();ScheduleIfStopped();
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
        if(layout.Spaces.Count!=0){Inform("Import is only available when the native layout is empty, to avoid replacing your Spaces.");return;}
        if(!Win.Ask("Import 0.2 Spaces and attempt to reposition their native icons? The old layout file is not modified."))return;
        try
        {
            var old=LayoutStore.Parse(File.ReadAllText(path));if(old==null)return;old.Normalize();
            if(Fresh()==null)return;int skipped=0;
            foreach(var source in old.Spaces)
            {
                var display=FindDisplay(source.MonitorId)??Primary;
                if(display==null){skipped++;continue;}
                var s=new Space{Name=source.Name,MonitorId=display.Id,Bounds=source.Bounds.Clamp(display.Width,display.Height)};
                var free=GridPlacement.NearestFree(s.Bounds,display.Width,display.Height,Obstacles(display,current!,null,source.Items));
                if(free!=null&&Apply(s,display,free.Value,source.Items))layout.Spaces.Add(s);else skipped++;
            }
            Save();Draw();Inform($"Imported {layout.Spaces.Count} Space(s). {skipped} could not fit safely. All native icons remain available.");
        }
        catch(Exception ex){Inform("Could not import: "+ex.Message);}
    }
    private static void Inform(string text)=>Win.Info(text);
    public void Dispose()
    {
        if(disposed)return;disposed=true;pulse.Stop();settle.Stop();trim.Stop();foreground.Dispose();keys.Dispose();events?.Dispose();
        PopupMenu.CloseOpen();drawing?.Cancel();editor?.Cancel();
        foreach(var surface in surfaces.Values)surface.Dispose();surfaces.Clear();Save();
    }
}
