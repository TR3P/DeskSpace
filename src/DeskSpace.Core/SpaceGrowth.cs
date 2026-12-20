namespace DeskSpace.Core;

public readonly record struct SpaceGrid(double CellWidth,double CellHeight,double HorizontalChrome,double VerticalChrome)
{
    public double Width(int columns)=>HorizontalChrome+Math.Max(1,columns)*CellWidth;
    public double Height(int rows)=>VerticalChrome+Math.Max(1,rows)*CellHeight;
    public int Columns(double width)=>Math.Max(1,(int)Math.Floor((width-HorizontalChrome+1e-6)/CellWidth));
    public int Rows(double height)=>Math.Max(0,(int)Math.Floor((height-VerticalChrome+1e-6)/CellHeight));
    public int Capacity(Box b)=>Columns(b.W)*Rows(b.H);
    public Box SnapInside(Box original,double screenWidth,double screenHeight)
    {
        var b=original.Clamp(screenWidth,screenHeight);
        int columns=Math.Clamp((int)Math.Round((b.W-HorizontalChrome)/CellWidth,MidpointRounding.AwayFromZero),1,Math.Max(1,Columns(screenWidth)));
        int rows=Math.Clamp((int)Math.Round((b.H-VerticalChrome)/CellHeight,MidpointRounding.AwayFromZero),1,Math.Max(1,Rows(screenHeight)));
        return new Box(b.X,b.Y,Math.Min(screenWidth,Width(columns)),Math.Min(screenHeight,Height(rows))).Clamp(screenWidth,screenHeight);
    }
    public Box Resize(Box original,int sx,int sy,double dx,double dy,double screenWidth,double screenHeight)
    {
        var b=SnapInside(original,screenWidth,screenHeight);
        int cols=Columns(b.W),rows=Math.Max(1,Rows(b.H));
        int maxCols=Math.Max(1,Columns(sx<0?b.Right:screenWidth-b.X));
        int maxRows=Math.Max(1,Rows(sy<0?b.Bottom:screenHeight-b.Y));
        if(sx!=0)cols=Math.Clamp(cols+(int)Math.Round(sx*dx/CellWidth,MidpointRounding.AwayFromZero),1,maxCols);
        if(sy!=0)rows=Math.Clamp(rows+(int)Math.Round(sy*dy/CellHeight,MidpointRounding.AwayFromZero),1,maxRows);
        double w=sx==0?b.W:Width(cols),h=sy==0?b.H:Height(rows);
        return new Box(sx<0?b.Right-w:b.X,sy<0?b.Bottom-h:b.Y,w,h).Clamp(screenWidth,screenHeight);
    }
}
/// Pure layout calculation matching the WPF Space's cell dimensions and chrome.
/// Returns the best reachable size; scrolling remains necessary if it cannot fit all items.
public static class SpaceGrowth
{
    public const double HorizontalChrome = 22;
    public const double VerticalChrome = 48;
    public static int Columns(double width) => Math.Max(1,(int)Math.Floor((width-HorizontalChrome)/GridPlacement.CellWidth));
    public static int Rows(double height) => Math.Max(0,(int)Math.Floor((height-VerticalChrome)/GridPlacement.CellHeight));
    public static int Capacity(Box b) => Columns(b.W)*Rows(b.H);
    public static Box Grow(Box original,int count,double width,double height,IEnumerable<Box> occupied)
        => Grow(original,count,width,height,occupied,new SpaceGrid(GridPlacement.CellWidth,GridPlacement.CellHeight,HorizontalChrome,VerticalChrome));
    public static Box Grow(Box original,int count,double width,double height,IEnumerable<Box> occupied,SpaceGrid grid)
    {
        var initial = original.Clamp(width,height);
        if(count<=grid.Capacity(initial))return initial;
        var obstacles=occupied.ToArray();
        int startC=grid.Columns(initial.W), startR=grid.Rows(initial.H);
        int maxC=Math.Max(startC,grid.Columns(width)),maxR=Math.Max(startR,grid.Rows(height));
        int bestCapacity=Math.Min(count,grid.Capacity(initial));
        double bestScore=double.PositiveInfinity;
        Box best=initial;
        // Search whole-cell growth in both directions. Retain the original rectangle inside each candidate.
        // Avoid moving the origin if otherwise similar choices fit.
        for(int c=startC;c<=maxC;c++)
        for(int r=startR;r<=maxR;r++)
        {
            int capacity=Math.Min(count,c*r);
            if(capacity<=Math.Min(count,grid.Capacity(initial)) || capacity<bestCapacity)continue;
            double w=Math.Max(initial.W,c==startC?initial.W:grid.Width(c));
            double h=Math.Max(initial.H,r==startR?initial.H:grid.Height(r));
            if(w>width||h>height)continue;
            double minX=Math.Max(0,initial.Right-w),maxX=Math.Min(initial.X,width-w);
            double minY=Math.Max(0,initial.Bottom-h),maxY=Math.Min(initial.Y,height-h);
            if(minX>maxX+0.001||minY>maxY+0.001)continue;
            // Include edges of blockers as possible anchors, so splitting growth left/right or up/down is possible.
            var xs=Positions(minX,maxX,initial.X,initial.X+(initial.W-w)/2,obstacles.SelectMany(o=>new[]{o.X-w,o.Right}));
            var ys=Positions(minY,maxY,initial.Y,initial.Y+(initial.H-h)/2,obstacles.SelectMany(o=>new[]{o.Y-h,o.Bottom}));
            double areaGrowth=(w*h-initial.W*initial.H)/(initial.W*initial.H);
            double ratioChange=Math.Abs(Math.Log((w/h)/(initial.W/initial.H)));
            foreach(double x in xs)
            foreach(double y in ys)
            {
                var b=new Box(x,y,w,h);
                if(obstacles.Any(b.Intersects))continue;
                double backwards=(initial.X-x)/grid.CellWidth+(initial.Y-y)/grid.CellHeight;
                // Prefer minimum useful growth, stable proportions, and growing right/down at the current origin.
                double score=areaGrowth+ratioChange*0.45+backwards*0.5;
                if(capacity>bestCapacity||score<bestScore-1e-8)
                {best=b;bestCapacity=capacity;bestScore=score;}
            }
        }
        return best;
    }
    private static double[] Positions(double lo,double hi,double current,double center,IEnumerable<double> obstacleEdges)
    {
        if(hi<lo)hi=lo;
        return new[]{lo,hi,Math.Clamp(current,lo,hi),Math.Clamp(center,lo,hi)}
            .Concat(obstacleEdges.Where(v=>v>=lo&&v<=hi)).Distinct().ToArray();
    }
}
