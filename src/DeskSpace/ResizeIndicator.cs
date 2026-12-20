using System;
using System.Windows;
using System.Windows.Media;

namespace DeskSpace;

// Decorative only: the Thumb retains the original 7-DIP edge and 13-DIP corner hit targets.
internal sealed class ResizeIndicator : FrameworkElement
{
    private int sx,sy;
    public void Show(int x,int y){sx=x;sy=y;Visibility=Visibility.Visible;InvalidateVisual();}
    public void Hide(int x,int y){if(sx==x&&sy==y)Visibility=Visibility.Hidden;}
    private static readonly Pen Highlight=MakePen();
    private static Pen MakePen()
    {
        var pen=new Pen(Theme.Accent,2){StartLineCap=PenLineCap.Round,EndLineCap=PenLineCap.Round};
        pen.Freeze();return pen;
    }
    protected override void OnRender(DrawingContext dc)
    {
        double w=ActualWidth,h=ActualHeight;
        if(w<24||h<24)return;
        const double r=11; // 12 outer radius minus the Space's 1-DIP border.
        if(sx==0){double y=sy<0?1:h-1;dc.DrawLine(Highlight,new Point(r+1,y),new Point(w-r-1,y));return;}
        if(sy==0){double x=sx<0?1:w-1;dc.DrawLine(Highlight,new Point(x,r+1),new Point(x,h-r-1));return;}
        Point P(double x,double y)=>new(sx<0?x:w-x,sy<0?y:h-y);
        double k=r*0.5522847498,mid=r+1;
        var geometry=new StreamGeometry();
        using(var g=geometry.Open())
        {
            g.BeginFigure(P(1,mid+7),false,false);
            g.LineTo(P(1,mid),true,false);
            g.BezierTo(P(1,mid-k),P(mid-k,1),P(mid,1),true,false);
            g.LineTo(P(mid+7,1),true,false);
        }
        dc.DrawGeometry(null,Highlight,geometry);
    }
}
