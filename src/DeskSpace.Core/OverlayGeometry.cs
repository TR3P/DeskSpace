namespace DeskSpace.Core;

// All editable Space geometry is independent of Windows icon metrics. Grid values are DIPs.
public sealed record OverlayGridSettings
{
    public int CellWidth { get; init; } = 96;
    public int CellHeight { get; init; } = 90;
    public OverlayGridSettings Normalize()=>this with {
        CellWidth=Math.Clamp(CellWidth,8,256),CellHeight=Math.Clamp(CellHeight,8,256)
    };
}

public enum OverlayControlKind { None, Drag, Menu, Resize }
public readonly record struct OverlayControlTarget(Box Bounds,OverlayControlKind Kind,int ResizeX=0,int ResizeY=0);

public static class OverlayControls
{
    public const double HeaderHeight=34;
    // The visual controls and the native input targets share exactly the same DIP
    // rectangles. On very narrow Spaces the controls shrink, never overlap.
    public static (Box Drag,Box Menu,Box Title) Header(double width,double height)
    {
        double w=Math.Max(0,width),h=Math.Min(HeaderHeight,Math.Max(0,height));
        // Compact grips on narrow vertical Spaces leave room for the title.
        double inset=Math.Min(8,Math.Min(w/6,w*.05)),y=Math.Min(7,h/4);
        double desiredWidth=Math.Clamp((w-48)/4,12,24);
        double gap=w>=160?4:2;
        double controlWidth=Math.Min(desiredWidth,Math.Max(0,(w-inset*2-gap*2)/2));
        double controlHeight=Math.Min(24,Math.Max(0,h-y-2));
        var drag=new Box(inset,y,controlWidth,controlHeight);
        var menu=new Box(w-inset-controlWidth,y,controlWidth,controlHeight);
        double titleX=Math.Min(w,drag.Right+gap);
        return (drag,menu,new Box(titleX,0,Math.Max(0,menu.X-titleX-gap),h));
    }

    // The body/title remain click-through; only the narrow edge/corner targets and
    // two explicit header controls accept clicks. Buttons take priority over corners
    // where they meet on unusually small Spaces.
    public static OverlayControlTarget[] Targets(double width,double height)
    {
        double w=Math.Max(0,width),h=Math.Max(0,height);
        double edgeW=Math.Min(7,w/2),edgeH=Math.Min(7,h/2);
        double cornerW=Math.Min(13,w/2),cornerH=Math.Min(13,h/2);
        var list=new List<OverlayControlTarget>{
            new(new Box(0,0,w,edgeH),OverlayControlKind.Resize,0,-1),
            new(new Box(0,h-edgeH,w,edgeH),OverlayControlKind.Resize,0,1),
            new(new Box(0,0,edgeW,h),OverlayControlKind.Resize,-1,0),
            new(new Box(w-edgeW,0,edgeW,h),OverlayControlKind.Resize,1,0)
        };
        foreach(int x in new[]{-1,1})foreach(int y in new[]{-1,1})
            list.Add(new(new Box(x<0?0:w-cornerW,y<0?0:h-cornerH,cornerW,cornerH),OverlayControlKind.Resize,x,y));
        var header=Header(w,h);
        list.Add(new(header.Drag,OverlayControlKind.Drag));
        list.Add(new(header.Menu,OverlayControlKind.Menu));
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

public static class OverlayGeometry
{
    // The padding matches the existing Space design; no observed icon positions are involved.
    public static Box Create(Box desired,double width,double height,OverlayGridSettings settings)
    {
        var grid=settings.Normalize();
        double Size(double length,double available,double step,double chrome)
        {
            var count=Math.Clamp(Math.Round((length-chrome)/step,MidpointRounding.AwayFromZero),
                1,Math.Max(1,Math.Floor((available-chrome)/step)));
            return Math.Min(available,chrome+count*step);
        }
        var w=Size(desired.W,width,grid.CellWidth,24);
        var h=Size(desired.H,height,grid.CellHeight,58);
        return Move(new(desired.X,desired.Y,w,h),width,height,grid);
    }

    // Moving an existing layout never changes its dimensions, including after a grid change.
    public static Box Move(Box desired,double width,double height,OverlayGridSettings settings)
    {
        var grid=settings.Normalize();
        var b=desired.Clamp(width,height);
        double Axis(double position,double available,double step)
        {
            if(available<=0)return 0;
            var snapped=Math.Round(position/step,MidpointRounding.AwayFromZero)*step;
            // Allow the final work-area edge even when it is not on the grid.
            return Math.Clamp(snapped,0,available);
        }
        return b with { X=Axis(b.X,width-b.W,grid.CellWidth),Y=Axis(b.Y,height-b.H,grid.CellHeight) };
    }

    // Resize in whole-cell increments relative to the saved rectangle. Unchanged axes and
    // the opposite edge stay fixed; old layouts are not re-snapped just by editing them.
    public static Box Resize(Box original,int sx,int sy,double dx,double dy,double width,double height,OverlayGridSettings settings)
    {
        var b=original.Clamp(width,height);var grid=settings.Normalize();
        double Size(double length,double delta,int side,double step,double available,double minimum)
        {
            if(side==0)return length;
            double change=Math.Round(side*delta/step,MidpointRounding.AwayFromZero)*step;
            // Permit existing smaller Spaces and the final partial step at a work-area edge.
            return Math.Clamp(length+change,Math.Min(length,minimum),Math.Max(length,available));
        }
        var w=Size(b.W,dx,sx,grid.CellWidth,sx<0?b.Right:width-b.X,48);
        var h=Size(b.H,dy,sy,grid.CellHeight,sy<0?b.Bottom:height-b.Y,40);
        return new Box(sx<0?b.Right-w:b.X,sy<0?b.Bottom-h:b.Y,w,h).Clamp(width,height);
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
