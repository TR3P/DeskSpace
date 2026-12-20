using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Threading;
using DeskSpace.Core;
namespace DeskSpace;

internal sealed class NativeSession : IDisposable
{
    private readonly Layout layout;
    private readonly LayoutStore store;
    private readonly Action<string> status;
    private readonly Func<bool?> startupEnabled;
    private readonly Action<bool> setStartup;
    private readonly Dispatcher dispatcher=Dispatcher.CurrentDispatcher;
    private readonly DispatcherTimer pulse=new(){Interval=TimeSpan.FromMilliseconds(1000)};
    private readonly DispatcherTimer trim=new(){Interval=TimeSpan.FromSeconds(20)};
    private readonly DispatcherTimer settle=new(){Interval=TimeSpan.FromMilliseconds(450)};
    private readonly Dictionary<string,SpaceSurface> surfaces=new();
    private readonly Native.ForegroundMonitor foreground;
    private readonly Native.KeyboardSink keys;
    private long lastFallback;
    private Native.DesktopEvents? events;
    private ShellBridge.Snapshot? current;
    private Display[] displays=[];
    private bool disposed,busy,topologyDirty=true,lowerQueued,wasMouseDown;
    private uint inputStamp;
    private ContextMenu? openMenu;
    private Native.MenuMouseMonitor? menuMouse;
    private readonly DispatcherTimer menuFallback=new(){Interval=TimeSpan.FromMilliseconds(25)};
    private bool previousMenuButtonDown;
    private Window? editor;
    // True when keyboard events arrive by message; Space surfaces then need no modifier polling.
    public bool KeyEvents=>keys.Installed;
    public bool Busy=>busy||openMenu!=null||editor!=null;
    public NativeSession(Layout layout,LayoutStore store,Action<string> status,Func<bool?> startupEnabled,Action<bool> setStartup)
    {
        this.layout=layout;this.store=store;this.status=status;this.startupEnabled=startupEnabled;this.setStartup=setStartup;
        menuFallback.Tick+=(_,_)=>{bool down=Native.AnyMouseDown;if(down&&!previousMenuButtonDown)CheckMenuOutside(Native.CursorPosition());previousMenuButtonDown=down;};
        foreground=new Native.ForegroundMonitor(()=>{
            if(disposed||lowerQueued)return;lowerQueued=true;
            dispatcher.BeginInvoke(DispatcherPriority.Background,new Action(()=>{lowerQueued=false;LowerAll();if(current!=null&&Native.DesktopForeground(current.View))Schedule();}));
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
    public void EnvironmentChanged(){topologyDirty=true;Schedule();}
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
        events=new Native.DesktopEvents(next.View,()=>dispatcher.BeginInvoke(DispatcherPriority.Background,new Action(Schedule)));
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
        ReconcileMembership();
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
        if(disposed||current==null||!current.Visible)return;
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
            if(MessageBox.Show("Restore the saved native icon positions? Files will not be moved or deleted.","Desk Space",MessageBoxButton.YesNo,MessageBoxImage.Question)!=MessageBoxResult.Yes)return;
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
    public void CreateSpace()
    {
        if(Busy)return;
        var snap=Fresh();if(snap==null)return;
        if(displays.Length==0){displays=Displays.Read();if(displays.Length==0)return;}
        var display=At(Native.CursorPosition())??Primary!;var grid=display.Grid(snap);
        var p=display.Local(Native.CursorPosition());
        var desired=SnapRegion(display,new Box(p.X,p.Y,grid.Width(2),grid.Height(1)),snap);
        var b=desired;
        if(IntersectsSpace(display,b))
        {
            var candidates=new List<Box>();
            for(double y=0;y<display.Height;y+=grid.CellHeight)
                for(double x=0;x<display.Width;x+=grid.CellWidth)
                {
                    var c=SnapRegion(display,desired with {X=x,Y=y},snap);
                    if(!IntersectsSpace(display,c))candidates.Add(c);
                }
            if(candidates.Count==0){status("No room for another Space.");return;}
            b=candidates.MinBy(c=>Math.Pow(c.X-desired.X,2)+Math.Pow(c.Y-desired.Y,2));
        }
        layout.Spaces.Add(new Space{Name="New Space",MonitorId=display.Id,Bounds=b});
        ReconcileMembership(false);Save();Draw();
    }
    public void MoveSpace(Space space,Display source,System.Drawing.Point start,System.Drawing.Point end,Box original)
    {
        var snap=Fresh();if(snap==null)return;
        var target=At(end)??source;
        var grab=source.Local(start);var pointer=target.Local(end);
        var desired=SnapRegion(target,new Box(pointer.X-(grab.X-original.X),pointer.Y-(grab.Y-original.Y),original.W,original.H),snap);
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
    public void Rename(Space space,TextBlock? label=null)
    {
        if(editor!=null)return;
        var title=label?.PointToScreen(new Point(0,0));
        var display=FindDisplay(space.MonitorId);
        var input=new TextBox{Text=space.Name,Background=Theme.Base,Foreground=Theme.Text,BorderBrush=Theme.Accent,BorderThickness=new Thickness(1),Padding=new Thickness(2,0,2,0),FontSize=13,VerticalContentAlignment=VerticalAlignment.Center};
        var w=new Window{WindowStyle=WindowStyle.None,ResizeMode=ResizeMode.NoResize,ShowInTaskbar=false,Background=Theme.Base,Content=input,Width=Math.Max(100,label?.ActualWidth??space.Bounds.W-24),Height=24,WindowStartupLocation=WindowStartupLocation.Manual};
        if(title is Point p&&display!=null)
        {
            w.Left=p.X/display.Scale;w.Top=(p.Y-3)/display.Scale;
            w.SourceInitialized+=(_,_)=>Displays.Place(w,new System.Drawing.Rectangle((int)p.X-3,(int)p.Y-3,(int)Math.Round(w.Width*display.Scale),(int)Math.Round(w.Height*display.Scale)));
        }
        editor=w;bool done=false;
        void Finish(bool save)
        {
            if(done||disposed)return;done=true;
            if(save&&!string.IsNullOrWhiteSpace(input.Text)){space.Name=input.Text.Trim();if(label!=null)label.Text=space.Name;Save();}
            else if(label!=null)label.Text=space.Name;
            editor=null;w.Close();Draw();ScheduleIfStopped();
        }
        input.TextChanged+=(_,_)=>{if(label!=null)label.Text=input.Text;};
        w.PreviewKeyDown+=(_,e)=>{if(e.Key==Key.Enter){e.Handled=true;Finish(true);}else if(e.Key==Key.Escape){e.Handled=true;Finish(false);}};
        w.Deactivated+=(_,_)=>Finish(true);w.Loaded+=(_,_)=>{input.Focus();input.SelectAll();};
        w.Show();w.Activate();
    }
    public void Menu(Space space,FrameworkElement target,TextBlock? label=null)
    {
        if(openMenu!=null)return;
        var menu=Theme.Menu(("Rename Space",()=>Rename(space,label)),("Arrange icons",()=>Arrange(space,false)),("Sort by name",()=>Arrange(space,true)),
            ("-",null),
            (space.Appearance.BorderOnly?"Show filled background":"Border-only mode",()=>{space.Appearance=space.Appearance with {BorderOnly=!space.Appearance.BorderOnly};Save();}),
            ("Reset appearance",()=>{space.Appearance=new();Save();}),
            ("-",null),("Delete Space",()=>{layout.Spaces.Remove(space);Save();}),("-",null));
        menu.Items.Insert(4,Theme.ColorMenu(space.Appearance.Color,hex=>{
            space.Appearance=space.Appearance with {Color=hex};Save();
            if(openMenu!=null)openMenu.IsOpen=false;
        }));
        menu.Items.Add(Theme.CheckMenu("Start with Windows",startupEnabled(),enabled=>{
            menu.IsOpen=false;setStartup(enabled);
        }));
        openMenu=menu;menu.PlacementTarget=target;menu.Placement=System.Windows.Controls.Primitives.PlacementMode.MousePoint;
        // Explicitly detach on all closure paths. The next menu cannot be cleared
        // accidentally by a late dispatcher callback from this menu.
        menu.Closed+=(_,_)=>{
            if(!ReferenceEquals(openMenu,menu))return;
            openMenu=null;menuMouse?.Dispose();menuMouse=null;menuFallback.Stop();
            if(!disposed)dispatcher.BeginInvoke(DispatcherPriority.Background,new Action(()=>{if(!disposed){Draw();ScheduleIfStopped();}}));
        };
        menu.IsOpen=true;
        if(menu.IsOpen&&ReferenceEquals(openMenu,menu))
        {
            menuMouse=new Native.MenuMouseMonitor(CheckMenuOutside);
            if(!menuMouse.Installed){previousMenuButtonDown=Native.AnyMouseDown;menuFallback.Start();}
        }
    }
    private void CheckMenuOutside(System.Drawing.Point point)
    {
        var menu=openMenu;
        if(menu==null||!menu.IsOpen||!Theme.OutsideMenu(menu,point))return;
        dispatcher.BeginInvoke(DispatcherPriority.Send,new Action(()=>{
            if(ReferenceEquals(openMenu,menu))menu.IsOpen=false;
        }));
    }
    public void ClearSpaces()
    {
        if(Busy||layout.Spaces.Count==0)return;
        if(MessageBox.Show("Remove all Space containers? Native icons and files will stay where they are.","Desk Space",MessageBoxButton.YesNo,MessageBoxImage.Question)!=MessageBoxResult.Yes)return;
        layout.Spaces.Clear();Save();Draw();
    }
    public void ImportLegacy()
    {
        if(Busy)return;
        var path=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"DeskSpace","layout.json");
        if(!File.Exists(path)){Inform("No Desk Space 0.2 layout was found.");return;}
        if(layout.Spaces.Count!=0){Inform("Import is only available when the native layout is empty, to avoid replacing your Spaces.");return;}
        if(MessageBox.Show("Import 0.2 Spaces and attempt to reposition their native icons? The old layout file is not modified.","Desk Space",MessageBoxButton.YesNo,MessageBoxImage.Question)!=MessageBoxResult.Yes)return;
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
    private static void Inform(string text)=>MessageBox.Show(text,"Desk Space",MessageBoxButton.OK,MessageBoxImage.Information);
    public void Dispose()
    {
        if(disposed)return;disposed=true;pulse.Stop();settle.Stop();trim.Stop();foreground.Dispose();keys.Dispose();events?.Dispose();
        if(openMenu!=null)openMenu.IsOpen=false;menuMouse?.Dispose();menuMouse=null;menuFallback.Stop();if(editor!=null)editor.Close();
        foreach(var surface in surfaces.Values)surface.Dispose();surfaces.Clear();Save();
    }
}
