namespace DeskSpace.Core;

public sealed record MonitorReturn(string MonitorId,Box Bounds);
public sealed record LayoutMonitor(string Id,double Width,double Height,bool Primary,SpaceGrid Grid,double LooseWidth,double LooseHeight);
public static class MonitorLayout
{
    // Monitor-local DIPs are persisted, never desktop-wide coordinates. A temporary
    // monitor and an original return location coexist until the original is back.
    public static void Reconcile(Layout layout,IReadOnlyList<LayoutMonitor> monitors,IEnumerable<string> existingLoose)
    {
        if(monitors.Count==0)return;
        var primary=monitors.FirstOrDefault(m=>m.Primary)??monitors[0];
        var byId=monitors.ToDictionary(m=>m.Id);
        var order=monitors.OrderByDescending(m=>m.Primary).ToArray();
        var occupied=monitors.ToDictionary(m=>m.Id,_=>new List<Box>());
        var loose=existingLoose.Distinct(StringComparer.OrdinalIgnoreCase).ToArray();
        var pendingSpaces=new List<Space>();
        var pendingLoose=new List<string>();
        foreach(var s in layout.Spaces)
        {
            if(string.IsNullOrEmpty(s.MonitorId))s.MonitorId=primary.Id;
            if(s.ReturnTo!=null&&byId.ContainsKey(s.ReturnTo.MonitorId)||!byId.ContainsKey(s.MonitorId))
            {pendingSpaces.Add(s);continue;}
            var m=byId[s.MonitorId];
            s.Bounds=m.Grid.SnapInside(s.Bounds,m.Width,m.Height);
            occupied[m.Id].Add(s.Bounds);
        }
        foreach(var key in loose)
        {
            string id=layout.LooseMonitor(key,primary.Id);
            if(!layout.LoosePositions.TryGetValue(key,out var position))
            {
                if(byId.ContainsKey(id))continue;
                position=new Box(8,8,primary.LooseWidth,primary.LooseHeight);
                layout.PlaceLoose(key,id,position);
            }
            if(layout.LooseReturns.TryGetValue(key,out var ret)&&byId.ContainsKey(ret.MonitorId)||!byId.ContainsKey(id))
            {pendingLoose.Add(key);continue;}
            var m=byId[id];
            var b=new Box(position.X,position.Y,m.LooseWidth,m.LooseHeight).Clamp(m.Width,m.Height);
            // Native/resident loose positions remain preferred; avoid resident Spaces.
            if(occupied[id].Any(b.Intersects))
            {
                var free=GridPlacement.NearestFree(b,m.Width,m.Height,occupied[id]);
                if(free==null)continue;b=free.Value;
            }
            layout.PlaceLoose(key,id,b);occupied[id].Add(b);
        }
        // Restore returned homes first; then move disconnected Spaces where there is room.
        foreach(var s in pendingSpaces.OrderByDescending(s=>s.ReturnTo!=null&&byId.ContainsKey(s.ReturnTo.MonitorId)))
        {
            if(s.ReturnTo is MonitorReturn home&&byId.TryGetValue(home.MonitorId,out var destination))
            {
                var desired=destination.Grid.SnapInside(home.Bounds,destination.Width,destination.Height);
                s.MonitorId=destination.Id;s.Bounds=GridPlacement.NearestFree(desired,destination.Width,destination.Height,occupied[destination.Id])??desired;
                s.ReturnTo=null;occupied[destination.Id].Add(s.Bounds);continue;
            }
            s.ReturnTo??=new(s.MonitorId,s.Bounds);
            var wanted=s.ReturnTo.Bounds;
            LayoutMonitor chosen=primary;
            Box? freeBox=null;
            // Preserve full dimensions where another connected display can fit them,
            // before accepting a smaller clamped rectangle on the primary.
            foreach(var m in order.OrderBy(m=>wanted.W>m.Width||wanted.H>m.Height))
            {
                var candidate=m.Grid.SnapInside(wanted,m.Width,m.Height);
                var free=GridPlacement.NearestFree(candidate,m.Width,m.Height,occupied[m.Id]);
                if(free!=null){chosen=m;freeBox=free;break;}
            }
            s.MonitorId=chosen.Id;s.Bounds=freeBox??chosen.Grid.SnapInside(wanted,chosen.Width,chosen.Height);
            occupied[chosen.Id].Add(s.Bounds);
        }
        foreach(var key in pendingLoose)
        {
            var current=layout.LoosePositions[key];
            var id=layout.LooseMonitor(key,primary.Id);
            if(layout.LooseReturns.TryGetValue(key,out var home)&&byId.TryGetValue(home.MonitorId,out var destination))
            {
                var b=new Box(home.Bounds.X,home.Bounds.Y,destination.LooseWidth,destination.LooseHeight).Clamp(destination.Width,destination.Height);
                layout.PlaceLoose(key,destination.Id,GridPlacement.NearestFree(b,destination.Width,destination.Height,occupied[destination.Id])??b);
                layout.LooseReturns.Remove(key);occupied[destination.Id].Add(layout.LoosePositions[key]);continue;
            }
            if(!layout.LooseReturns.ContainsKey(key))layout.LooseReturns[key]=new(id,current);
            var wanted=layout.LooseReturns[key].Bounds;
            LayoutMonitor chosen=primary;Box? spot=null;
            foreach(var m in order)
            {
                var candidate=new Box(wanted.X,wanted.Y,m.LooseWidth,m.LooseHeight).Clamp(m.Width,m.Height);
                spot=GridPlacement.NearestFree(candidate,m.Width,m.Height,occupied[m.Id]);
                if(spot!=null){chosen=m;break;}
            }
            var bounds=spot??new Box(wanted.X,wanted.Y,chosen.LooseWidth,chosen.LooseHeight).Clamp(chosen.Width,chosen.Height);
            layout.PlaceLoose(key,chosen.Id,bounds);occupied[chosen.Id].Add(bounds);
        }
    }
}
