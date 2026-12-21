namespace DeskSpace.Core;

public enum OverlayControlKind { None, Drag, Resize }
public readonly record struct OverlayControlTarget(Box Bounds,OverlayControlKind Kind,int ResizeX=0,int ResizeY=0);

public static class OverlayControls
{
    public const double HeaderHeight=34;
    // Titles use the whole header again: no grip or menu button competes for space.
    public static Box Header(double width,double height)
        =>new(0,0,Math.Max(0,width),Math.Min(HeaderHeight,Math.Max(0,height)));
    public static Box Title(double width,double height)
    {
        var header=Header(width,height);
        double inset=Math.Min(12,header.W/5);
        return new(inset,0,Math.Max(0,header.W-2*inset),header.H);
    }
    public static bool IsHeader(double width,double height,double x,double y)
    {
        var b=Header(width,height);
        return x>=b.X&&x<b.Right&&y>=b.Y&&y<b.Bottom;
    }

    // The interior remains click-through. The header accepts movement and context
    // clicks, while the existing narrow edge and corner targets win for resize.
    public static OverlayControlTarget[] Targets(double width,double height)
    {
        double w=Math.Max(0,width),h=Math.Max(0,height);
        double edgeW=Math.Min(7,w/2),edgeH=Math.Min(7,h/2);
        double cornerW=Math.Min(13,w/2),cornerH=Math.Min(13,h/2);
        var list=new List<OverlayControlTarget>{
            new(Header(w,h),OverlayControlKind.Drag),
            new(new Box(0,0,w,edgeH),OverlayControlKind.Resize,0,-1),
            new(new Box(0,h-edgeH,w,edgeH),OverlayControlKind.Resize,0,1),
            new(new Box(0,0,edgeW,h),OverlayControlKind.Resize,-1,0),
            new(new Box(w-edgeW,0,edgeW,h),OverlayControlKind.Resize,1,0)
        };
        foreach(int x in new[]{-1,1})foreach(int y in new[]{-1,1})
            list.Add(new(new Box(x<0?0:w-cornerW,y<0?0:h-cornerH,cornerW,cornerH),OverlayControlKind.Resize,x,y));
        return list.Where(t=>t.Bounds.W>0&&t.Bounds.H>0).ToArray();
    }
    public static OverlayControlTarget Hit(IReadOnlyList<OverlayControlTarget> targets,double x,double y)
    {
        for(int i=targets.Count-1;i>=0;i--)
        {
            var target=targets[i];var b=target.Bounds;
            if(x>=b.X&&x<b.Right&&y>=b.Y&&y<b.Bottom)return target;
        }
        return default;
    }
}

public readonly record struct OverlayMonitor(string Id,double Width,double Height,bool Primary);

public readonly record struct AlignmentGuide(double X1,double Y1,double X2,double Y2);
public readonly record struct AlignmentResult(Box Bounds,AlignmentGuide[] Guides);

public static class OverlayGeometry
{
    // Only user-initiated geometry uses the magnetic alignment rules.
    // Layouts are never re-aligned when loading or changing display settings.
    public const double SnapDistance=8;
    // Only nearby surfaces may supply alignment targets; overlap checks still use all peers.
    public const double AlignmentProximity=128;
    public const double MinimumWidth=48,MinimumHeight=40;

    public static AlignmentResult Create(Box desired,int sx,int sy,double width,double height,IReadOnlyList<Box> peers)
    {
        // Keep the start corner fixed where possible, even for reverse drags.
        var b=desired.Clamp(width,height);
        double w=Math.Min(width,Math.Max(MinimumWidth,b.W)),h=Math.Min(height,Math.Max(MinimumHeight,b.H));
        b=new Box(sx<0?b.Right-w:b.X,sy<0?b.Bottom-h:b.Y,w,h).Clamp(width,height);
        return Align(b,width,height,peers,sx,sy,false);
    }

    public static AlignmentResult Move(Box desired,double width,double height,IReadOnlyList<Box> peers)
        =>Align(desired.Clamp(width,height),width,height,peers,0,0,true);

    public static AlignmentResult Resize(Box original,int sx,int sy,double dx,double dy,double width,double height,IReadOnlyList<Box> peers)
    {
        var b=original.Clamp(width,height);
        if((sx==0||dx==0)&&(sy==0||dy==0))return new(b,[]);
        double Size(double length,double delta,int side,double available,double minimum)
            =>side==0?length:Math.Clamp(length+side*delta,Math.Min(length,minimum),Math.Max(length,available));
        double w=Size(b.W,dx,sx,sx<0?b.Right:width-b.X,MinimumWidth);
        double h=Size(b.H,dy,sy,sy<0?b.Bottom:height-b.Y,MinimumHeight);
        var raw=new Box(sx<0?b.Right-w:b.X,sy<0?b.Bottom-h:b.Y,w,h);
        return Align(raw,width,height,peers,sx,sy,false);
    }

    private enum GuideKind { Edge,Center,Size,Gap }
    private readonly record struct AxisSnap(double Delta,GuideKind Kind,double Target,Box Peer,Box Other,bool Monitor=false);

    private static AlignmentResult Align(Box raw,double width,double height,IReadOnlyList<Box> peers,int sx,int sy,bool move)
    {
        bool Nearby(Box peer)
        {
            // Shortest rectangle-to-rectangle distance in monitor-local DIPs.
            double dx=Math.Max(0,Math.Max(raw.X-peer.Right,peer.X-raw.Right));
            double dy=Math.Max(0,Math.Max(raw.Y-peer.Bottom,peer.Y-raw.Bottom));
            return dx*dx+dy*dy<=AlignmentProximity*AlignmentProximity;
        }
        var nearby=peers.Where(Nearby).ToArray();
        List<AxisSnap?> Candidates(bool x,int side,double limit)
        {
            var result=new List<AxisSnap>();
            double Start(Box b)=>x?b.X:b.Y;
            double End(Box b)=>x?b.Right:b.Bottom;
            double Length(Box b)=>x?b.W:b.H;
            double Center(Box b)=>(Start(b)+End(b))/2;
            bool Across(Box b)=>x?raw.Y<b.Bottom&&raw.Bottom>b.Y:raw.X<b.Right&&raw.Right>b.X;
            void Add(double delta,GuideKind kind,double target,Box peer=default,Box other=default,bool monitor=false)
            {
                if(Math.Abs(delta)<=SnapDistance)
                    result.Add(new(delta,kind,target,peer,other,monitor));
            }
            if(!move&&side==0)return [null];
            if(move||side<0)Add(-Start(raw),GuideKind.Edge,0,monitor:true);
            if(move||side>0)Add(limit-End(raw),GuideKind.Edge,limit,monitor:true);
            foreach(var peer in nearby)
            {
                foreach(double edge in new[]{Start(peer),End(peer)})
                {
                    if(move||side<0)Add(edge-Start(raw),GuideKind.Edge,edge,peer);
                    if(move||side>0)Add(edge-End(raw),GuideKind.Edge,edge,peer);
                }
                if(move)Add(Center(peer)-Center(raw),GuideKind.Center,Center(peer),peer);
                else
                {
                    // A matching width or height has its own dimension guides.
                    double delta=side*(Length(peer)-Length(raw));
                    Add(delta,GuideKind.Size,0,peer);
                }
            }
            if(move)
            {
                // Equal gaps between the nearest neighbors on the same row or column.
                var before=nearby.Where(p=>Across(p)&&End(p)<=Start(raw)+SnapDistance)
                    .OrderByDescending(End).Select(p=>(Box?)p).FirstOrDefault();
                var after=nearby.Where(p=>Across(p)&&Start(p)>=End(raw)-SnapDistance)
                    .OrderBy(Start).Select(p=>(Box?)p).FirstOrDefault();
                if(before is Box a&&after is Box b&&Start(b)-End(a)>=Length(raw))
                {
                    double target=(End(a)+Start(b)-Length(raw))/2;
                    Add(target-Start(raw),GuideKind.Gap,target,a,b);
                }
            }
            // Nearest target wins; ties prefer actual edges, then centers/sizes/gaps.
            // Include the unsnapped position as a fallback when a snap would overlap.
            var sorted=result.OrderBy(c=>Math.Abs(c.Delta)).ThenBy(c=>c.Kind)
                .DistinctBy(c=>c.Delta).Select(c=>(AxisSnap?)c).ToList();
            sorted.Add(null);return sorted;
        }
        var xs=Candidates(true,sx,width);var ys=Candidates(false,sy,height);
        Box Apply(AxisSnap? x,AxisSnap? y)
        {
            double dx=x?.Delta??0,dy=y?.Delta??0;
            if(move)return raw with {X=raw.X+dx,Y=raw.Y+dy};
            return new(raw.X+(sx<0?dx:0),raw.Y+(sy<0?dy:0),raw.W+sx*dx,raw.H+sy*dy);
        }
        bool Fits(Box b)=>b.X>=0&&b.Y>=0&&b.Right<=width&&b.Bottom<=height&&
            b.W>=Math.Min(raw.W,MinimumWidth)&&b.H>=Math.Min(raw.H,MinimumHeight)&&!peers.Any(b.Intersects);
        // Try two-axis alignment first, then single-axis, then raw. Only accept
        // geometries inside the work area which do not intersect another Space.
        var pairs=from x in xs from y in ys
                  orderby (x.HasValue?1:0)+(y.HasValue?1:0) descending,
                    Math.Abs(x?.Delta??0)+Math.Abs(y?.Delta??0)
                  select (X:x,Y:y);
        foreach(var pair in pairs)
        {
            var b=Apply(pair.X,pair.Y);
            if(!Fits(b))continue;
            var guides=new List<AlignmentGuide>();
            AddGuides(true,pair.X,b,guides);AddGuides(false,pair.Y,b,guides);
            return new(b,guides.Distinct().ToArray());
        }
        return new(raw,[]); // caller preserves its existing overlap rejection
    }

    private static void AddGuides(bool x,AxisSnap? candidate,Box b,List<AlignmentGuide> guides)
    {
        if(candidate is not AxisSnap snap)return;
        double Start(Box r)=>x?r.X:r.Y;
        double End(Box r)=>x?r.Right:r.Bottom;
        double AcrossStart(Box r)=>x?r.Y:r.X;
        double AcrossEnd(Box r)=>x?r.Bottom:r.Right;
        double Mid(Box r)=>(AcrossStart(r)+AcrossEnd(r))/2;
        void Along(double a,double z,double at)=>guides.Add(x?new(a,at,z,at):new(at,a,at,z));
        void Across(double a,double z,double at)=>guides.Add(x?new(at,a,at,z):new(a,at,z,at));
        if(snap.Kind==GuideKind.Size)
        {
            Along(Start(b),End(b),Mid(b));
            Along(Start(snap.Peer),End(snap.Peer),Mid(snap.Peer));
        }
        else if(snap.Kind==GuideKind.Gap)
        {
            double GapMid(Box neighbor)=>(Math.Max(AcrossStart(b),AcrossStart(neighbor))+
                Math.Min(AcrossEnd(b),AcrossEnd(neighbor)))/2;
            Along(End(snap.Peer),Start(b),GapMid(snap.Peer));
            Along(End(b),Start(snap.Other),GapMid(snap.Other));
        }
        else
        {
            double from=AcrossStart(b),to=AcrossEnd(b);
            if(!snap.Monitor){from=Math.Min(from,AcrossStart(snap.Peer));to=Math.Max(to,AcrossEnd(snap.Peer));}
            Across(from,to,snap.Target);
        }
    }

    public static Box Drag(Box original,Box sourceWork,double sourceScale,double targetScale,
        double startX,double startY,double pointerX,double pointerY)
    {
        double grabX=(startX-sourceWork.X)/sourceScale-original.X;
        double grabY=(startY-sourceWork.Y)/sourceScale-original.Y;
        return new(pointerX-grabX*targetScale,pointerY-grabY*targetScale,
            original.W*targetScale,original.H*targetScale);
    }

    public static Box? Selection(Box work,double scale,double startX,double startY,double endX,double endY)
    {
        double x1=Math.Clamp(startX,work.X,work.Right),x2=Math.Clamp(endX,work.X,work.Right);
        double y1=Math.Clamp(startY,work.Y,work.Bottom),y2=Math.Clamp(endY,work.Y,work.Bottom);
        double w=Math.Abs(x2-x1),h=Math.Abs(y2-y1);
        return w<8*scale||h<8*scale?null:new Box(Math.Min(x1,x2),Math.Min(y1,y2),w,h);
    }

    // Only Space rectangles are relocated. If there is no free rectangle, retain the
    // saved assignment and return location rather than overlap another Space.
    public static bool Reconcile(Layout layout,IReadOnlyList<OverlayMonitor> monitors)
    {
        if(monitors.Count==0)return false;
        var sorted=monitors.OrderByDescending(m=>m.Primary).ToArray();
        var byId=monitors.ToDictionary(m=>m.Id);
        var dirty=false;
        foreach(var space in layout.Spaces)
            if(string.IsNullOrWhiteSpace(space.MonitorId)){space.MonitorId=sorted[0].Id;dirty=true;}
        IEnumerable<Box> Obstacles(OverlayMonitor m,Space except)=>layout.Spaces
            .Where(s=>s!=except&&s.MonitorId==m.Id).Select(s=>s.Bounds.Clamp(m.Width,m.Height));
        // First restore homes if they have returned, then relocate Spaces from disconnected monitors.
        foreach(var space in layout.Spaces.ToArray())
        {
            bool present=byId.ContainsKey(space.MonitorId);
            bool returning=space.ReturnTo is {} ret&&byId.ContainsKey(ret.MonitorId);
            if(present&&!returning)continue;
            var origin=space.ReturnTo??new MonitorReturn(space.MonitorId,space.Bounds);
            var candidates=returning?new[]{byId[origin.MonitorId]}:sorted
                .OrderBy(m=>origin.Bounds.W>m.Width||origin.Bounds.H>m.Height).ToArray();
            foreach(var target in candidates)
            {
                var desired=origin.Bounds.Clamp(target.Width,target.Height);
                var free=GridPlacement.NearestFree(desired,target.Width,target.Height,Obstacles(target,space));
                if(free is not Box b)continue;
                space.MonitorId=target.Id;space.Bounds=b;space.ReturnTo=returning?null:origin;dirty=true;
                break;
            }
        }
        // Preserve resident positions exactly whenever they still fit. If a work area
        // shrank, clamp only if a non-overlapping spot is available.
        foreach(var space in layout.Spaces)
        {
            if(!byId.TryGetValue(space.MonitorId,out var m))continue;
            var desired=space.Bounds.Clamp(m.Width,m.Height);
            if(desired==space.Bounds)continue;
            var free=GridPlacement.NearestFree(desired,m.Width,m.Height,Obstacles(m,space));
            if(free is Box b){space.Bounds=b;dirty=true;}
        }
        return dirty;
    }

    // When a work area changes drastically, prefer hiding a conflicting rectangle
    // (its persisted geometry remains intact) to displaying overlapping controls.
    public static IReadOnlyList<Space> Visible(Layout layout,OverlayMonitor monitor)
    {
        var result=new List<Space>();
        var used=new List<Box>();
        foreach(var s in layout.Spaces.Where(s=>s.MonitorId==monitor.Id))
        {
            var bounds=s.Bounds.Clamp(monitor.Width,monitor.Height);
            if(used.Any(bounds.Intersects))continue;
            used.Add(bounds);result.Add(s);
        }
        return result;
    }
}
