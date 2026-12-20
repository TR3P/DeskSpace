using System;
using System.Windows.Media;
using DeskSpace.Core;

namespace DeskSpace;

internal static class AppearanceBrushes
{
    private static Color Rgb(SpaceAppearance a)=>(Color)ColorConverter.ConvertFromString(a.Color);
    private static Brush Brush(Color c,byte alpha)
    {
        var b=new SolidColorBrush(Color.FromArgb(alpha,c.R,c.G,c.B));b.Freeze();return b;
    }
    public static Brush Fill(SpaceAppearance a)=>a.BorderOnly?Brushes.Transparent:Brush(Rgb(a),(byte)Math.Round(SpaceAppearance.FillOpacity*255));
    public static Brush Edge(SpaceAppearance a)
    {
        if(a.BorderOnly)return Header(a);
        if(a.Color==SpaceAppearance.DefaultColor)return Theme.Edge;
        var c=Rgb(a);
        byte Light(byte channel)=>(byte)(channel+(255-channel)*.35);
        return Brush(Color.FromRgb(Light(c.R),Light(c.G),Light(c.B)),160);
    }
    public static Brush Header(SpaceAppearance a)
    {
        if(a.Color==SpaceAppearance.DefaultColor)return Theme.Brush("#AA202730");
        var c=Rgb(a);
        byte Dark(byte channel)=>(byte)(channel*.40);
        return Brush(Color.FromRgb(Dark(c.R),Dark(c.G),Dark(c.B)),220);
    }
}
