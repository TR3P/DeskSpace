namespace DeskSpace.Core;

// All calculations below are in physical desktop pixels, including negative monitor coordinates.
// Shell icon anchors are kept distinct from the larger cell/label footprint.
public static class NativeArrangement
{
    public static Box Footprint(int x,int y,int icon,int cellW,int cellH)
        =>new(x-Math.Max(0,(cellW-icon)/2.0),y-4,cellW,cellH);
    public static Box Interior(Box space,double scale)
        =>new(space.X+12*scale,space.Y+46*scale,Math.Max(0,space.W-24*scale),Math.Max(0,space.H-58*scale));
    public static bool Contains(Box bounds,Box item,double tolerance=0)
        =>item.X>=bounds.X-tolerance&&item.Y>=bounds.Y-tolerance&&item.Right<=bounds.Right+tolerance&&item.Bottom<=bounds.Bottom+tolerance;
    public static bool AnchorInside(Box bounds,int x,int y,int icon)
        =>x+icon/2.0>=bounds.X&&x+icon/2.0<bounds.Right&&y+icon/2.0>=bounds.Y&&y+icon/2.0<bounds.Bottom;
    // The Shell cell includes padding; only protect the actual header and resize hit zones.
    public static bool IntersectsControls(Box space,Box icon)
    {
        if(!space.Intersects(icon))return false;
        var header=new Box(space.X,space.Y,space.W,Math.Min(34,space.H));
        if(header.Intersects(icon))return true;
        var inner=new Box(space.X+7,space.Y+7,Math.Max(0,space.W-14),Math.Max(0,space.H-14));
        if(!Contains(inner,icon))return true;
        return new Box(space.X,space.Bottom-13,13,13).Intersects(icon)||
            new Box(space.Right-13,space.Bottom-13,13,13).Intersects(icon);
    }
    // Reject an accessibility result for the entire list or an unrelated item.
    // Use the conservative cell if Explorer cannot supply an individual hit rectangle.
    public static Box HitBounds(Box cell,Box? measured,int x,int y,int icon)
    {
        if(measured is not Box r||r.W<icon||r.H<icon||r.W>cell.W*2||r.H>cell.H*2||
            !AnchorInside(r,x,y,icon))return cell;
        return new Box(r.X-2,r.Y-2,r.W+4,r.H+4);
    }
    // During a move, keep the grabbed logical point under the cursor across the
    // virtual desktop. Never clamp to the starting monitor: clipping/snap and
    // overlap rules belong to the final drop, not the visual preview.
    public static Box DragRegion(Box original,Box sourceWork,double sourceScale,double targetScale,
        double startX,double startY,double pointerX,double pointerY)
    {
        double grabX=(startX-sourceWork.X)/sourceScale-original.X;
        double grabY=(startY-sourceWork.Y)/sourceScale-original.Y;
        return new Box(pointerX-grabX*targetScale,pointerY-grabY*targetScale,
            original.W*targetScale,original.H*targetScale);
    }
    // Normalize a drawing gesture in physical pixels, keeping both corners within
    // the selected monitor's usable work area. Ignore clicks and very thin drags.
    public static Box? SelectionRegion(Box work,double scale,double startX,double startY,double endX,double endY)
    {
        double x1=Math.Clamp(startX,work.X,work.Right),x2=Math.Clamp(endX,work.X,work.Right);
        double y1=Math.Clamp(startY,work.Y,work.Bottom),y2=Math.Clamp(endY,work.Y,work.Bottom);
        double w=Math.Abs(x2-x1),h=Math.Abs(y2-y1);
        return w<8*scale||h<8*scale?null:new Box(Math.Min(x1,x2),Math.Min(y1,y2),w,h);
    }
    // Region geometry follows the native grid; no shell move is involved.
    public static Box SnapRegion(Box desired,Box work,int icon,int cellW,int cellH,double scale,(int X,int Y)? anchor)
    {
        if(cellW<=0||cellH<=0||scale<=0)return desired;
        var origin=anchor is {} a?Footprint(a.X,a.Y,icon,cellW,cellH):new Box(work.X+12*scale,work.Y+46*scale,cellW,cellH);
        (double start,double size) Axis(double wanted,double length,double min,double available,double phase,double step,double chrome)
        {
            var maxCount=Math.Max(1,(int)Math.Floor((available-chrome)/step));
            var count=Math.Clamp((int)Math.Round((length-chrome)/step,MidpointRounding.AwayFromZero),1,maxCount);
            var size=Math.Min(available,chrome+count*step);
            var low=Math.Ceiling((min-phase)/step-1e-8);
            var high=Math.Floor((min+available-size-phase)/step+1e-8);
            if(low<=high)return (phase+Math.Clamp(Math.Round((wanted-phase)/step),low,high)*step,size);
            // At a tight work-area edge, prefer keeping the requested size on screen.
            return (Math.Clamp(wanted,min,min+available-size),size);
        }
        var x=Axis(desired.X,desired.W,work.X,work.W,origin.X-12*scale,cellW,24*scale);
        var y=Axis(desired.Y,desired.H,work.Y,work.H,origin.Y-46*scale,cellH,58*scale);
        return new(x.start,y.start,x.size,y.size);
    }
    // Plan ALL icons before moving any. Native alignment can use an observed grid origin.
    public static Dictionary<string,(int X,int Y)>? Plan(Box interior,int icon,int cellW,int cellH,
        IReadOnlyList<string> keys,IEnumerable<Box> blocked,(int X,int Y)? gridAnchor=null)
    {
        if(cellW<=0||cellH<=0||icon<=0)return null;
        var result=new Dictionary<string,(int,int)>(StringComparer.OrdinalIgnoreCase);
        if(keys.Count==0)return result;
        if(interior.W<cellW||interior.H<cellH)return null;
        var obstacles=blocked.ToList();
        double offset=Math.Max(0,(cellW-icon)/2.0);
        int minX=(int)Math.Ceiling(interior.X+offset),minY=(int)Math.Ceiling(interior.Y+4);
        int Align(int min,int origin,int step)=>origin+(int)Math.Ceiling((min-origin)/(double)step)*step;
        int startX=gridAnchor is {} g?Align(minX,g.X,cellW):minX;
        int startY=gridAnchor is {} a?Align(minY,a.Y,cellH):minY;
        foreach(var key in keys.Distinct(StringComparer.OrdinalIgnoreCase))
        {
            bool found=false;
            for(int y=startY;y-4+cellH<=interior.Bottom&&!found;y+=cellH)
                for(int x=startX;x-offset+cellW<=interior.Right;x+=cellW)
                {
                    var footprint=Footprint(x,y,icon,cellW,cellH);
                    if(!Contains(interior,footprint)||obstacles.Any(footprint.Intersects))continue;
                    result[key]=(x,y);obstacles.Add(footprint);found=true;break;
                }
            if(!found)return null;
        }
        return result;
    }
}
