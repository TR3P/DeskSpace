using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;

namespace DeskSpace;

// UI-thread-only GDI text rasterizer. GDI draws white on black into an opaque
// top-down DIB; its alpha bytes are undefined. Convert RGB coverage into PARGB
// and let the existing GDI+ canvas composite it (including its transform/clip).
// Never draw GDI text directly into a layered window's alpha channel.
internal static unsafe class NativeText
{
    private const uint SingleLine=0x20, VCenter=4, WordBreak=0x10, NoPrefix=0x800,
        EndEllipsis=0x8000, CalcRect=0x400;
    private const int MaxPixels=4*1024*1024, CachePixels=2*1024*1024, CacheEntries=128;
    private readonly record struct FontKey(string Family,int Pixels);
    private readonly record struct MaskKey(string Text,FontKey Font,int W,int H,uint Flags,uint Color);
    private readonly record struct MeasureKey(string Text,FontKey Font,int Width);
    private static readonly Dictionary<FontKey,IntPtr> fonts=new();
    private static readonly Dictionary<MaskKey,uint[]> masks=new();
    private static readonly Dictionary<MeasureKey,Win.SIZE> measures=new();
    private static int cachedPixels;
    internal static bool Enabled{get;}=
#if DESKSPACE_STARTUP_EXPERIMENT
        !string.Equals(Environment.GetEnvironmentVariable("DESKSPACE_TEXT_RENDERER"),"gdiplus",StringComparison.OrdinalIgnoreCase);
#else
        false; // This branch's experiment does not change ordinary release builds.
#endif

    [DllImport("user32.dll",CharSet=CharSet.Unicode,ExactSpelling=true)]
    private static extern int DrawTextW(IntPtr dc,string text,int length,ref Win.RECT rect,uint flags);
    [DllImport("gdi32.dll")] private static extern int SetBkMode(IntPtr dc,int mode);
    [DllImport("gdi32.dll")] private static extern bool GdiFlush();

    private static bool Valid(IntPtr handle)=>handle!=IntPtr.Zero&&handle!=new IntPtr(-1);
    private static FontKey Key(string family,double size,double scale)=>
        new(family,Math.Max(1,(int)Math.Round(size*scale)));
    private static IntPtr Font(FontKey key)
    {
        if(fonts.TryGetValue(key,out var font))return font;
        // No HFONT is selected in another DC at this point: all callers restore
        // the old font before returning, and drawing runs only on the UI thread.
        if(fonts.Count>=32)
        {
            foreach(var handle in fonts.Values)Win.DeleteObject(handle);
            fonts.Clear();
        }
        StartupProfile.Detail("native-text","CreateFontW",true);
        font=Win.CreateFontW(-key.Pixels,0,0,0,400,0,0,0,1,0,0,4,0,key.Family);
        StartupProfile.Detail("native-text","CreateFontW",false);
        if(Valid(font))fonts.Add(key,font);
        return font;
    }

    internal static bool TryMeasure(string text,double size,double maxWidth,string family,double scale,out (double W,double H) result)
    {
        result=default;
        var key=new MeasureKey(text,Key(family,size,scale),maxWidth>0?Math.Max(1,(int)Math.Floor(maxWidth*scale)):0);
        if(!measures.TryGetValue(key,out var measured))
        {
            var font=Font(key.Font);if(!Valid(font))return false;
            var dc=Win.CreateCompatibleDC(IntPtr.Zero);if(!Valid(dc))return false;
            IntPtr old=IntPtr.Zero;
            try
            {
                old=Win.SelectObject(dc,font);if(!Valid(old))return false;
                var r=new Win.RECT{Right=key.Width};
                uint flags=NoPrefix|CalcRect|(key.Width>0?WordBreak:SingleLine);
                if(DrawTextW(dc,text,text.Length,ref r,flags)==0)return false;
                measured=new Win.SIZE{W=r.Width,H=r.Height};
                if(measures.Count>=256)measures.Clear();
                if(text.Length<=512)measures[key]=measured;
            }
            finally{if(Valid(old))Win.SelectObject(dc,old);Win.DeleteDC(dc);}
        }
        result=(measured.W/scale,measured.H/scale);return true;
    }

    internal static bool TryRasterize(string text,string family,double size,double scale,int width,int height,
        uint color,bool wrap,bool ellipsis,bool vcenter,int align,out uint[] pixels)
    {
        pixels=Array.Empty<uint>();
        if(width<=0||height<=0||(long)width*height>MaxPixels)return false;
        uint flags=NoPrefix|(uint)Math.Clamp(align,0,2)|(wrap?WordBreak:SingleLine);
        if(ellipsis)flags|=EndEllipsis;
        if(vcenter&&!wrap)flags|=VCenter;
        var key=new MaskKey(text,Key(family,size,scale),width,height,flags,color);
        if(masks.TryGetValue(key,out var cached)){pixels=cached;return true;}
        var font=Font(key.Font);if(!Valid(font))return false;
        var dc=Win.CreateCompatibleDC(IntPtr.Zero);if(!Valid(dc))return false;
        IntPtr dib=IntPtr.Zero,oldBitmap=IntPtr.Zero,oldFont=IntPtr.Zero;
        try
        {
            var info=new Win.BITMAPINFOHEADER{Size=40,Width=width,Height=-height,Planes=1,BitCount=32};
            dib=Win.CreateDIBSection(dc,ref info,0,out var bits,IntPtr.Zero,0);
            if(!Valid(dib)||bits==IntPtr.Zero)return false;
            oldBitmap=Win.SelectObject(dc,dib);if(!Valid(oldBitmap))return false;
            oldFont=Win.SelectObject(dc,font);if(!Valid(oldFont))return false;
            if(SetBkMode(dc,1)==0||Win.SetTextColor(dc,0x00FFFFFF)==0xFFFFFFFF)return false;
            var source=new Span<uint>((void*)bits,width*height);source.Clear();
            var r=new Win.RECT{Right=width,Bottom=height};
            if(vcenter&&wrap)
            {
                var bounds=r;
                if(DrawTextW(dc,text,text.Length,ref bounds,flags|CalcRect)==0)return false;
                r.Top=Math.Max(0,(height-bounds.Height)/2);
            }
            StartupProfile.Detail("native-text","DrawTextW",true,width,height);
            int drawn=DrawTextW(dc,text,text.Length,ref r,flags);
            bool flushed=GdiFlush(); // Complete batched GDI writes before reading DIB memory.
            StartupProfile.Detail("native-text","DrawTextW",false,width,height);
            if(drawn==0||!flushed)return false;
            StartupProfile.Detail("native-text","premultiply",true,width,height);
            pixels=new uint[source.Length];
            for(int i=0;i<source.Length;i++)
            {
                uint rgb=source[i];
                // ANTI_ALIAS requests grayscale; average channels defensively rather
                // than retaining subpixel color fringes against arbitrary wallpaper.
                uint coverage=((rgb&255)+((rgb>>8)&255)+((rgb>>16)&255)+1)/3;
                pixels[i]=Premultiply(color,coverage);
            }
            StartupProfile.Detail("native-text","premultiply",false,width,height);
            if(text.Length<=512&&pixels.Length<=CachePixels)
            {
                if(masks.Count>=CacheEntries||cachedPixels+pixels.Length>CachePixels)
                {masks.Clear();cachedPixels=0;}
                masks[key]=pixels;cachedPixels+=pixels.Length;
            }
            return true;
        }
        finally
        {
            if(Valid(oldFont))Win.SelectObject(dc,oldFont);
            if(Valid(oldBitmap))Win.SelectObject(dc,oldBitmap);
            Win.DeleteDC(dc);
            if(Valid(dib))Win.DeleteObject(dib);
        }
    }

    internal static uint Premultiply(uint argb,uint coverage)
    {
        uint a=((argb>>24)*coverage+127)/255;
        uint r=(((argb>>16)&255)*a+127)/255,g=(((argb>>8)&255)*a+127)/255,b=((argb&255)*a+127)/255;
        return (a<<24)|(r<<16)|(g<<8)|b;
    }

    internal static void Shutdown()
    {
        foreach(var handle in fonts.Values)Win.DeleteObject(handle);
        fonts.Clear();masks.Clear();measures.Clear();cachedPixels=0;
    }
}
