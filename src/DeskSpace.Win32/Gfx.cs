using System;
using System.Collections.Generic;
using System.Globalization;
using System.Runtime.InteropServices;
namespace DeskSpace;

// Colors are 0xAARRGGBB throughout.
internal static class Colors
{
    public const uint Text=0xFFF1F5F9,Muted=0xFFB0BDCC,Base=0xFF202730,Edge=0x667E98AA,Accent=0xFF93C5FD,
        MenuBorder=0xFF4A5B6B,MenuHover=0xFF3A4A5C,Separator=0xFF3A4857,Button=0xFF303B48,ButtonPrimary=0xFF2865A0,ButtonEdge=0xFF526070,
        ButtonHover=0xFF3D4B5B,ButtonPrimaryHover=0xFF3478BD;
    public static uint Parse(string hex)
    {
        var s=hex.TrimStart('#');
        uint v=uint.Parse(s,NumberStyles.HexNumber,CultureInfo.InvariantCulture);
        return s.Length<=6?0xFF000000|v:v;
    }
    public static uint WithAlpha(uint argb,byte a)=>((uint)a<<24)|(argb&0xFFFFFF);
}

// GDI+ flat API. Everything is drawn in device-independent units; a world transform applies the monitor scale,
// so shapes and text match the original WPF layout (13-unit Segoe UI, 12-unit corner radius, and so on).
internal sealed unsafe class Canvas : IDisposable
{
    private const string Lib="gdiplus.dll";
    [StructLayout(LayoutKind.Sequential)] private struct StartupInput{public uint Version;public IntPtr Callback;public int NoThread,NoCodecs;}
    [StructLayout(LayoutKind.Sequential)] private struct RectF{public float X,Y,W,H;}
    [DllImport(Lib)] private static extern int GdiplusStartup(out IntPtr token,ref StartupInput input,IntPtr output);
    [DllImport(Lib)] private static extern int GdipCreateBitmapFromScan0(int w,int h,int stride,int format,IntPtr scan0,out IntPtr bitmap);
    [DllImport(Lib)] private static extern int GdipGetImageGraphicsContext(IntPtr image,out IntPtr g);
    [DllImport(Lib)] private static extern int GdipCreateFromHDC(IntPtr hdc,out IntPtr g);
    [DllImport(Lib)] private static extern int GdipDeleteGraphics(IntPtr g);
    [DllImport(Lib)] private static extern int GdipDisposeImage(IntPtr image);
    [DllImport(Lib)] private static extern int GdipSetSmoothingMode(IntPtr g,int mode);
    [DllImport(Lib)] private static extern int GdipSetTextRenderingHint(IntPtr g,int hint);
    [DllImport(Lib)] private static extern int GdipSetInterpolationMode(IntPtr g,int mode);
    [DllImport(Lib)] private static extern int GdipScaleWorldTransform(IntPtr g,float sx,float sy,int order);
    [DllImport(Lib)] private static extern int GdipTranslateWorldTransform(IntPtr g,float dx,float dy,int order);
    [DllImport(Lib)] private static extern int GdipGraphicsClear(IntPtr g,uint argb);
    [DllImport(Lib)] private static extern int GdipSetClipRectI(IntPtr g,int x,int y,int w,int h,int mode);
    [DllImport(Lib)] private static extern int GdipCreatePath(int fill,out IntPtr path);
    [DllImport(Lib)] private static extern int GdipDeletePath(IntPtr path);
    [DllImport(Lib)] private static extern int GdipStartPathFigure(IntPtr path);
    [DllImport(Lib)] private static extern int GdipClosePathFigure(IntPtr path);
    [DllImport(Lib)] private static extern int GdipAddPathLine(IntPtr path,float x1,float y1,float x2,float y2);
    [DllImport(Lib)] private static extern int GdipAddPathArc(IntPtr path,float x,float y,float w,float h,float start,float sweep);
    [DllImport(Lib)] private static extern int GdipAddPathBezier(IntPtr path,float x1,float y1,float x2,float y2,float x3,float y3,float x4,float y4);
    [DllImport(Lib)] private static extern int GdipCreateSolidFill(uint argb,out IntPtr brush);
    [DllImport(Lib)] private static extern int GdipDeleteBrush(IntPtr brush);
    [DllImport(Lib)] private static extern int GdipFillPath(IntPtr g,IntPtr brush,IntPtr path);
    [DllImport(Lib)] private static extern int GdipCreatePen1(uint argb,float width,int unit,out IntPtr pen);
    [DllImport(Lib)] private static extern int GdipDeletePen(IntPtr pen);
    [DllImport(Lib)] private static extern int GdipSetPenLineCap197819(IntPtr pen,int start,int end,int dash);
    [DllImport(Lib)] private static extern int GdipSetPenLineJoin(IntPtr pen,int join);
    [DllImport(Lib)] private static extern int GdipDrawPath(IntPtr g,IntPtr pen,IntPtr path);
    [DllImport(Lib)] private static extern int GdipCreateFontFamilyFromName([MarshalAs(UnmanagedType.LPWStr)]string name,IntPtr collection,out IntPtr family);
    [DllImport(Lib)] private static extern int GdipCreateFont(IntPtr family,float size,int style,int unit,out IntPtr font);
    [DllImport(Lib)] private static extern int GdipStringFormatGetGenericTypographic(out IntPtr format);
    [DllImport(Lib)] private static extern int GdipCloneStringFormat(IntPtr format,out IntPtr clone);
    [DllImport(Lib)] private static extern int GdipDeleteStringFormat(IntPtr format);
    [DllImport(Lib)] private static extern int GdipSetStringFormatFlags(IntPtr format,int flags);
    [DllImport(Lib)] private static extern int GdipSetStringFormatAlign(IntPtr format,int align);
    [DllImport(Lib)] private static extern int GdipSetStringFormatLineAlign(IntPtr format,int align);
    [DllImport(Lib)] private static extern int GdipSetStringFormatTrimming(IntPtr format,int trimming);
    [DllImport(Lib)] private static extern int GdipDrawString(IntPtr g,[MarshalAs(UnmanagedType.LPWStr)]string s,int length,IntPtr font,ref RectF layout,IntPtr format,IntPtr brush);
    [DllImport(Lib)] private static extern int GdipMeasureString(IntPtr g,[MarshalAs(UnmanagedType.LPWStr)]string s,int length,IntPtr font,ref RectF layout,IntPtr format,out RectF bounds,out int codepoints,out int lines);
    [DllImport(Lib)] private static extern int GdipCreateBitmapFromStream(IntPtr stream,out IntPtr bitmap);
    [DllImport(Lib)] private static extern int GdipDrawImageRect(IntPtr g,IntPtr image,float x,float y,float w,float h);

    private static IntPtr token;
    private static readonly Dictionary<(string,float,int),IntPtr> Fonts=new();
    private static readonly Dictionary<string,IntPtr> Families=new();
    private static readonly Dictionary<int,IntPtr> Formats=new();
    public static void Startup(){if(token!=IntPtr.Zero)return;var input=new StartupInput{Version=1};GdiplusStartup(out token,ref input,IntPtr.Zero);}
    private static IntPtr Font(string family,float size,bool bold)
    {
        var key=(family,size,bold?1:0);
        if(Fonts.TryGetValue(key,out var f))return f;
        if(!Families.TryGetValue(family,out var fam))
        {
            StartupProfile.Detail("font","GdipCreateFontFamilyFromName",true);
            GdipCreateFontFamilyFromName(family,IntPtr.Zero,out fam);
            StartupProfile.Detail("font","GdipCreateFontFamilyFromName",false);
            Families[family]=fam;
        }
        StartupProfile.Detail("font","GdipCreateFont",true);
        GdipCreateFont(fam,size,bold?1:0,2,out f);
        StartupProfile.Detail("font","GdipCreateFont",false);
        Fonts[key]=f;return f;
    }
    // wrap: allow multiple lines; ellipsis: single line trimmed with an ellipsis; vcenter: center within the rectangle.
    private static IntPtr Format(bool wrap,bool ellipsis,bool vcenter,int hAlign)
    {
        int key=(wrap?1:0)|(ellipsis?2:0)|(vcenter?4:0)|(hAlign<<3);
        if(Formats.TryGetValue(key,out var f))return f;
        GdipStringFormatGetGenericTypographic(out var generic);GdipCloneStringFormat(generic,out f);
        GdipSetStringFormatFlags(f,wrap?0x4000:0x4000|0x1000); // NoClip [| NoWrap]
        GdipSetStringFormatTrimming(f,ellipsis?3:0);
        GdipSetStringFormatLineAlign(f,vcenter?1:0);GdipSetStringFormatAlign(f,hAlign);
        Formats[key]=f;return f;
    }

    private IntPtr g,bitmap;
    public double Scale{get;}
    private Canvas(double scale){Scale=scale;}
    // Draw into a 32-bit premultiplied-alpha pixel buffer (layered windows).
    public static Canvas ForBits(IntPtr bits,int w,int h,double scale)
    {
        var c=new Canvas(scale);
        StartupProfile.Detail("canvas","GdipCreateBitmapFromScan0",true,w,h);
        GdipCreateBitmapFromScan0(w,h,w*4,0x000E200B,bits,out c.bitmap);
        StartupProfile.Detail("canvas","GdipCreateBitmapFromScan0",false,w,h);
        StartupProfile.Detail("canvas","GdipGetImageGraphicsContext",true,w,h);
        GdipGetImageGraphicsContext(c.bitmap,out c.g);
        StartupProfile.Detail("canvas","GdipGetImageGraphicsContext",false,w,h);
        StartupProfile.Detail("canvas","setup",true,w,h);
        c.Setup(4);
        StartupProfile.Detail("canvas","setup",false,w,h);
        return c;
    }
    // Draw onto an opaque device context (menus, the controls window).
    public static Canvas ForDc(IntPtr dc,double scale)
    {
        var c=new Canvas(scale);GdipCreateFromHDC(dc,out c.g);c.Setup(5);return c;
    }
    private void Setup(int textHint)
    {
        GdipSetSmoothingMode(g,4);GdipSetTextRenderingHint(g,textHint);GdipSetInterpolationMode(g,7);
        GdipScaleWorldTransform(g,(float)Scale,(float)Scale,0);
    }
    public void Clear(uint argb=0)=>GdipGraphicsClear(g,argb);
    public void Translate(double x,double y)=>GdipTranslateWorldTransform(g,(float)x,(float)y,0);
    public void Dispose()
    {
        StartupProfile.Detail("canvas","dispose",true);
        if(g!=IntPtr.Zero)GdipDeleteGraphics(g);if(bitmap!=IntPtr.Zero)GdipDisposeImage(bitmap);g=bitmap=IntPtr.Zero;
        StartupProfile.Detail("canvas","dispose",false);
    }

    // ---- shapes ----
    private static void Corner(IntPtr p,double x,double y,double r,float start)
    {
        if(r>0)GdipAddPathArc(p,(float)x,(float)y,(float)(2*r),(float)(2*r),start,90);
    }
    private static IntPtr RoundPath(double x,double y,double w,double h,double tl,double tr,double br,double bl)
    {
        GdipCreatePath(0,out var p);
        // Each corner arc continues the previous line; a zero radius is just a square corner.
        if(tl>0)Corner(p,x,y,tl,180);else GdipAddPathLine(p,(float)x,(float)y,(float)x,(float)y);
        GdipAddPathLine(p,(float)(x+tl),(float)y,(float)(x+w-tr),(float)y);
        if(tr>0)Corner(p,x+w-2*tr,y,tr,270);
        GdipAddPathLine(p,(float)(x+w),(float)(y+tr),(float)(x+w),(float)(y+h-br));
        if(br>0)Corner(p,x+w-2*br,y+h-2*br,br,0);
        GdipAddPathLine(p,(float)(x+w-br),(float)(y+h),(float)(x+bl),(float)(y+h));
        if(bl>0)Corner(p,x,y+h-2*bl,bl,90);
        GdipClosePathFigure(p);return p;
    }
    private void Fill(IntPtr path,uint argb)
    {
        GdipCreateSolidFill(argb,out var b);GdipFillPath(g,b,path);GdipDeleteBrush(b);
    }
    private void Stroke(IntPtr path,uint argb,double width,bool round=false)
    {
        GdipCreatePen1(argb,(float)width,0,out var pen);
        if(round){GdipSetPenLineCap197819(pen,2,2,2);GdipSetPenLineJoin(pen,2);}
        GdipDrawPath(g,pen,path);GdipDeletePen(pen);
    }
    public void FillRound(uint argb,double x,double y,double w,double h,double tl,double tr,double br,double bl)
    {
        if((argb>>24)==0)return;var p=RoundPath(x,y,w,h,tl,tr,br,bl);Fill(p,argb);GdipDeletePath(p);
    }
    public void FillRound(uint argb,double x,double y,double w,double h,double r)=>FillRound(argb,x,y,w,h,r,r,r,r);
    // Border of the given thickness whose outer edge is the rounded rectangle.
    public void BorderRound(uint argb,double x,double y,double w,double h,double r,double t)
    {
        if((argb>>24)==0)return;
        var p=RoundPath(x+t/2,y+t/2,w-t,h-t,Math.Max(0,r-t/2),Math.Max(0,r-t/2),Math.Max(0,r-t/2),Math.Max(0,r-t/2));
        Stroke(p,argb,t);GdipDeletePath(p);
    }

    // ---- text ----
    internal static int NativeTextFallbacks{get;private set;}
    private bool DrawNativeText(string s,double x,double y,double w,double h,uint argb,double size,bool wrap,bool ellipsis,bool vcenter,string family,int hAlign)
    {
        // The bitmap dimensions and HFONT are physical pixels; the existing world
        // transform applies the DIP destination and any menu translation exactly once.
        int pw=(int)Math.Floor(w*Scale),ph=(int)Math.Floor(h*Scale);
        if(pw<=0||ph<=0)return true;
        if(!NativeText.TryRasterize(s,family,size,Scale,pw,ph,argb,wrap,ellipsis,vcenter,hAlign,out var pixels))return false;
        fixed(uint* data=pixels)
        {
            int status=GdipCreateBitmapFromScan0(pw,ph,pw*4,0x000E200B,(IntPtr)data,out var image);
            if(status!=0||image==IntPtr.Zero)return false;
            try
            {
                StartupProfile.Detail("native-text","composite",true,pw,ph);
                // Text is already rasterized at the target resolution. Avoid bicubic filtering of glyph coverage.
                GdipSetInterpolationMode(g,5); // NearestNeighbor
                try{status=GdipDrawImageRect(g,image,(float)x,(float)y,(float)(pw/Scale),(float)(ph/Scale));}
                finally{GdipSetInterpolationMode(g,7);}
                StartupProfile.Detail("native-text","composite",false,pw,ph);
                return status==0;
            }
            finally{GdipDisposeImage(image);}
        }
    }
    public void Text(string s,double x,double y,double w,double h,uint argb,double size=13,bool wrap=false,bool ellipsis=false,bool vcenter=false,string family="Segoe UI",int hAlign=0)
    {
        if(string.IsNullOrEmpty(s)||w<=0||h<=0||(argb>>24)==0)return;
        if(NativeText.Enabled)
        {
            if(DrawNativeText(s,x,y,w,h,argb,size,wrap,ellipsis,vcenter,family,hAlign))return;
            NativeTextFallbacks++;StartupProfile.Mark("native-text-fallback");
        }
        var r=new RectF{X=(float)x,Y=(float)y,W=(float)w,H=(float)h};
        GdipCreateSolidFill(argb,out var b);
        var font=Font(family,(float)size,false);
        var format=Format(wrap,ellipsis,vcenter,hAlign);
        StartupProfile.Detail("text","GdipDrawString",true);
        GdipDrawString(g,s,s.Length,font,ref r,format,b);
        StartupProfile.Detail("text","GdipDrawString",false);
        GdipDeleteBrush(b);
    }
    public (double W,double H) Measure(string s,double size=13,double maxWidth=0,string family="Segoe UI")
    {
        if(string.IsNullOrEmpty(s))return (0,0);
        if(NativeText.Enabled)
        {
            if(NativeText.TryMeasure(s,size,maxWidth,family,Scale,out var result))return result;
            NativeTextFallbacks++;StartupProfile.Mark("native-text-fallback");
        }
        var r=new RectF{W=maxWidth>0?(float)maxWidth:0,H=0};
        GdipMeasureString(g,s,s.Length,Font(family,(float)size,false),ref r,Format(maxWidth>0,false,false,0),out var b,out _,out _);
        return (b.W,b.H);
    }
    public static (double W,double H) MeasureText(string s,double size=13,double maxWidth=0,string family="Segoe UI",double scale=1)
    {
        if(string.IsNullOrEmpty(s))return (0,0);
        if(NativeText.Enabled&&NativeText.TryMeasure(s,size,maxWidth,family,scale,out var result))return result;
        var dc=Win.GetDC(IntPtr.Zero);var c=ForDc(dc,scale);
        try{return c.Measure(s,size,maxWidth,family);}finally{c.Dispose();Win.ReleaseDC(IntPtr.Zero,dc);}
    }

    // ---- images ----
    public static IntPtr LoadImage(byte[] data)
    {
        var mem=Win.GlobalAlloc(2,(UIntPtr)data.Length);var p=Win.GlobalLock(mem);
        Marshal.Copy(data,0,p,data.Length);Win.GlobalUnlock(mem);
        if(Win.CreateStreamOnHGlobal(mem,true,out var stream)<0)return IntPtr.Zero;
        GdipCreateBitmapFromStream(stream,out var image);return image; // the stream is owned by the image until it is disposed
    }
    public static void DisposeImage(IntPtr image){if(image!=IntPtr.Zero)GdipDisposeImage(image);}
    public void Image(IntPtr image,double x,double y,double w,double h){if(image!=IntPtr.Zero)GdipDrawImageRect(g,image,(float)x,(float)y,(float)w,(float)h);}

    // ---- line art ----
    public void Line(uint argb,double width,double x1,double y1,double x2,double y2,int unused=0)
    {
        GdipCreatePath(0,out var p);GdipAddPathLine(p,(float)x1,(float)y1,(float)x2,(float)y2);Stroke(p,argb,width,true);GdipDeletePath(p);
    }
    // The resize highlight: a straight run along an edge, or an L with a rounded corner.
    public void ResizeHighlight(int sx,int sy,double w,double h)
    {
        if(w<24||h<24)return;
        const double r=11;
        if(sx==0){double y=sy<0?1:h-1;Line(Colors.Accent,2,r+1,y,w-r-1,y);return;}
        if(sy==0){double x=sx<0?1:w-1;Line(Colors.Accent,2,x,r+1,x,h-r-1);return;}
        double k=r*0.5522847498,mid=r+1;
        PointF P(double x,double y)=>new((float)(sx<0?x:w-x),(float)(sy<0?y:h-y));
        var a=P(1,mid+7);var b=P(1,mid);var c1=P(1,mid-k);var c2=P(mid-k,1);var d=P(mid,1);var e=P(mid+7,1);
        GdipCreatePath(0,out var p);
        GdipAddPathLine(p,a.X,a.Y,b.X,b.Y);
        GdipAddPathBezier(p,b.X,b.Y,c1.X,c1.Y,c2.X,c2.Y,d.X,d.Y);
        GdipAddPathLine(p,d.X,d.Y,e.X,e.Y);
        Stroke(p,Colors.Accent,2,true);GdipDeletePath(p);
    }
    private readonly record struct PointF(float X,float Y);
    // Draws an SVG-style path (M L H V C A Z, absolute coordinates) inside a 16x16 box at (x,y).
    public void Glyph(string data,uint argb,double x,double y,double size=16)
    {
        GdipCreatePath(0,out var p);
        double s=size/16.0,cx=0,cy=0,sx0=0,sy0=0;
        var t=data.Split([' ',','],StringSplitOptions.RemoveEmptyEntries);
        // Tokenise commands that are glued to numbers ("M2" -> "M","2").
        var tokens=new List<string>();
        foreach(var piece in t)
        {
            int i=0;
            while(i<piece.Length)
            {
                if(char.IsLetter(piece[i])){tokens.Add(piece[i].ToString());i++;continue;}
                int j=i;while(j<piece.Length&&!char.IsLetter(piece[j]))j++;
                tokens.Add(piece[i..j]);i=j;
            }
        }
        int n=0;char cmd='M';
        double Num()=>double.Parse(tokens[n++],CultureInfo.InvariantCulture);
        float X(double v)=>(float)(x+v*s);float Y(double v)=>(float)(y+v*s);
        while(n<tokens.Count)
        {
            if(char.IsLetter(tokens[n][0]))cmd=tokens[n++][0];
            switch(cmd)
            {
                case 'M':{cx=Num();cy=Num();sx0=cx;sy0=cy;GdipStartPathFigure(p);cmd='L';break;}
                case 'L':{double nx=Num(),ny=Num();GdipAddPathLine(p,X(cx),Y(cy),X(nx),Y(ny));cx=nx;cy=ny;break;}
                case 'H':{double nx=Num();GdipAddPathLine(p,X(cx),Y(cy),X(nx),Y(cy));cx=nx;break;}
                case 'V':{double ny=Num();GdipAddPathLine(p,X(cx),Y(cy),X(cx),Y(ny));cy=ny;break;}
                case 'C':{double x1=Num(),y1=Num(),x2=Num(),y2=Num(),x3=Num(),y3=Num();GdipAddPathBezier(p,X(cx),Y(cy),X(x1),Y(y1),X(x2),Y(y2),X(x3),Y(y3));cx=x3;cy=y3;break;}
                case 'A':
                {
                    double rx=Num(),ry=Num();Num();int large=(int)Num(),sweep=(int)Num();double ex=Num(),ey=Num();
                    AddArc(p,cx,cy,rx,ry,large!=0,sweep!=0,ex,ey,x,y,s);cx=ex;cy=ey;break;
                }
                case 'Z':case 'z':{GdipClosePathFigure(p);cx=sx0;cy=sy0;break;}
                default:n=tokens.Count;break;
            }
        }
        Stroke(p,argb,1.25*s,true);GdipDeletePath(p);
    }
    // SVG endpoint arc -> centre parameterisation (no axis rotation is used by any glyph).
    private static void AddArc(IntPtr p,double x1,double y1,double rx,double ry,bool large,bool sweep,double x2,double y2,double ox,double oy,double s)
    {
        double dx=(x1-x2)/2,dy=(y1-y2)/2;
        double lambda=dx*dx/(rx*rx)+dy*dy/(ry*ry);
        if(lambda>1){rx*=Math.Sqrt(lambda);ry*=Math.Sqrt(lambda);}
        double num=rx*rx*ry*ry-rx*rx*dy*dy-ry*ry*dx*dx,den=rx*rx*dy*dy+ry*ry*dx*dx;
        double coef=(large==sweep?-1:1)*Math.Sqrt(Math.Max(0,num/den));
        double cxp=coef*rx*dy/ry,cyp=-coef*ry*dx/rx;
        double cx=cxp+(x1+x2)/2,cy=cyp+(y1+y2)/2;
        double a1=Math.Atan2((dy-cyp)/ry,(dx-cxp)/rx);
        double a2=Math.Atan2((-dy-cyp)/ry,(-dx-cxp)/rx);
        double d=a2-a1;
        if(sweep&&d<0)d+=2*Math.PI;else if(!sweep&&d>0)d-=2*Math.PI;
        GdipAddPathArc(p,(float)(ox+(cx-rx)*s),(float)(oy+(cy-ry)*s),(float)(2*rx*s),(float)(2*ry*s),(float)(a1*180/Math.PI),(float)(d*180/Math.PI));
    }
}

// Premultiplied 32-bit pixel buffer behind a layered window.
internal sealed class PixelBuffer : IDisposable
{
    public IntPtr Dc{get;private set;}
    public IntPtr Bits{get;private set;}
    public int Width{get;private set;}
    public int Height{get;private set;}
    private IntPtr bitmap,previous;
    public PixelBuffer(int w,int h)
    {
        Width=Math.Max(1,w);Height=Math.Max(1,h);
        var info=new Win.BITMAPINFOHEADER{Size=40,Width=Width,Height=-Height,Planes=1,BitCount=32};
        StartupProfile.Detail("pixel-buffer","CreateCompatibleDC",true,Width,Height);
        Dc=Win.CreateCompatibleDC(IntPtr.Zero);
        StartupProfile.Detail("pixel-buffer","CreateCompatibleDC",false,Width,Height);
        StartupProfile.Detail("pixel-buffer","CreateDIBSection",true,Width,Height);
        bitmap=Win.CreateDIBSection(Dc,ref info,0,out var bits,IntPtr.Zero,0);
        StartupProfile.Detail("pixel-buffer","CreateDIBSection",false,Width,Height);
        StartupProfile.Detail("pixel-buffer","SelectObject",true,Width,Height);
        Bits=bits;previous=Win.SelectObject(Dc,bitmap);
        StartupProfile.Detail("pixel-buffer","SelectObject",false,Width,Height);
    }
    public void Dispose()
    {
        if(Dc==IntPtr.Zero)return;
        Win.SelectObject(Dc,previous);Win.DeleteObject(bitmap);Win.DeleteDC(Dc);Dc=IntPtr.Zero;Bits=IntPtr.Zero;
    }
}
