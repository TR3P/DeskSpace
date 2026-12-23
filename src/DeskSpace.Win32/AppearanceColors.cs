using System;
using DeskSpace.Core;
namespace DeskSpace;

// Same colour rules as the WPF brushes, expressed as 0xAARRGGBB.
internal static class AppearanceColors
{
    private static uint Rgb(SpaceAppearance a)=>Colors.Parse(a.Color)&0xFFFFFF;
    private static uint Argb(uint rgb,byte alpha)=>((uint)alpha<<24)|(rgb&0xFFFFFF);
    public static uint Fill(SpaceAppearance a)=>Argb(Rgb(a),Alpha(a.BodyOpacity));
    private static byte Alpha(int percent)=>(byte)Math.Round(percent*255.0/100);
    public static int HeaderPercent(SpaceAppearance a)=>a.HeaderOpacity??(a.Color==SpaceAppearance.DefaultColor?67:86);
    public static uint Edge(SpaceAppearance a)
    {
        if(a.Color==SpaceAppearance.DefaultColor)return Colors.Edge;
        var c=Rgb(a);byte r=(byte)(c>>16),g=(byte)(c>>8),b=(byte)c;
        byte Light(byte ch)=>(byte)(ch+(255-ch)*.35);
        return Argb((uint)(Light(r)<<16|Light(g)<<8|Light(b)),160);
    }
    public static uint Header(SpaceAppearance a)
    {
        if(a.Color==SpaceAppearance.DefaultColor)return Argb(Rgb(a),a.HeaderOpacity is int opacity?Alpha(opacity):(byte)170);
        var c=Rgb(a);byte r=(byte)(c>>16),g=(byte)(c>>8),b=(byte)c;
        byte Dark(byte ch)=>(byte)(ch*.40);
        return Argb((uint)(Dark(r)<<16|Dark(g)<<8|Dark(b)),a.HeaderOpacity is int custom?Alpha(custom):(byte)220);
    }
}
