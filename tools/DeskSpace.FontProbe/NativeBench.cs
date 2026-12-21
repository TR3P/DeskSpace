using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;

// Only the standalone diagnostic uses these renderers. Neither path changes
// any visible window or Windows settings. Raw ABI calls keep Native AOT viable.
internal static unsafe class NativeBench
{
    private const int Width=320,Height=48;
    private const string Sample="DeskSpace — Abc 123";
    private static string Clean(string s)=>s.Replace('\t',' ').Replace('\r',' ').Replace('\n',' ');
    private static string F(double? x)=>x?.ToString("F3",CultureInfo.InvariantCulture)??"";
    private static void Require(bool ok,string label){if(!ok)throw new InvalidOperationException(label+" failed.");}
    private static void Hr(int hr,string label){if(hr<0)throw new InvalidOperationException($"{label}: HRESULT 0x{hr:X8}");}
    private static nint Slot(nint obj,int index)=>((nint*)*(nint*)obj)[index];
    private static void Release(nint obj){if(obj!=0)((delegate* unmanaged<nint,uint>)Slot(obj,2))(obj);}

    public static string Run(string method,string requested)
    {
        double? init=null,surface=null,create=null,firstDraw=null,total=null;
        string status="error",resolved="",detail="";
        int pixels=0;
        nint dw=0,d2d=0,target=0,brush=0,format=0,dc=0,dib=0,oldBitmap=0,bits=0,font=0,oldFont=0;
        bool direct=method=="directwrite";
        try
        {
            var timer=Stopwatch.StartNew();
            if(direct)
            {
                var iidWrite=new Guid("b859ee5a-d838-4b5b-a2e8-1adc7d93db48");
                var iid2d=new Guid("06152247-6f50-465a-9245-118bfd3b6007");
                Hr(DWriteCreateFactory(0,ref iidWrite,out dw),"DWriteCreateFactory");
                Hr(D2D1CreateFactory(0,ref iid2d,0,out d2d),"D2D1CreateFactory");
            }
            init=timer.Elapsed.TotalMilliseconds;
            timer.Restart();
            dc=Native.CreateCompatibleDC(0);Require(dc!=0,"CreateCompatibleDC");
            var info=new BitmapInfoHeader{Size=40,Width=Width,Height=-Height,Planes=1,BitCount=32,Compression=0,SizeImage=0,XPelsPerMeter=0,YPelsPerMeter=0,ClrUsed=0,ClrImportant=0};
            dib=CreateDIBSection(dc,ref info,0,out bits,0,0);Require(dib!=0&&bits!=0,"CreateDIBSection");
            oldBitmap=SelectObject(dc,dib);Require(oldBitmap!=0&&oldBitmap!=new nint(-1),"SelectObject bitmap");
            new Span<byte>((void*)bits,Width*Height*4).Clear();
            if(direct)
            {
                // ID2D1Factory::CreateDCRenderTarget (slot 16). 96-DPI software target.
                // B8G8R8A8_UNORM / alpha ignore, intentionally opaque benchmark surface.
                var props=new RenderTargetProperties{Type=1,Format=87,AlphaMode=3,DpiX=96,DpiY=96,Usage=0,MinLevel=0};
                Hr(((delegate* unmanaged<nint,RenderTargetProperties*,nint*,int>)Slot(d2d,16))(d2d,&props,&target),"CreateDCRenderTarget");
                var area=new RectI{Left=0,Top=0,Right=Width,Bottom=Height};
                // ID2D1DCRenderTarget adds BindDC after all 57 inherited slots.
                Hr(((delegate* unmanaged<nint,nint,RectI*,int>)Slot(target,57))(target,dc,&area),"BindDC");
                ((delegate* unmanaged<nint,int,void>)Slot(target,34))(target,2); // grayscale text antialiasing
            }
            else
            {
                Require(SetBkMode(dc,1)!=0,"SetBkMode");
                Require(SetTextColor(dc,0x00F9F5F1)!=0xFFFFFFFF,"SetTextColor");
            }
            surface=timer.Elapsed.TotalMilliseconds;
            var full=Stopwatch.StartNew();
            timer.Restart();
            string family=requested=="Segoe UI Semibold"?"Segoe UI":requested;
            int weight=requested=="Segoe UI Semibold"?600:400;
            if(direct)
            {
                // IDWriteFactory::CreateTextFormat (slot 15), normal style/stretch.
                // Segoe UI Semibold is represented by the Segoe UI family, weight 600.
                fixed(char* name=family)
                fixed(char* locale="en-us")
                    Hr(((delegate* unmanaged<nint,char*,nint,int,int,int,float,char*,nint*,int>)Slot(dw,15))
                        (dw,name,0,weight,0,5,13,locale,&format),"CreateTextFormat");
            }
            else
            {
                var logical=new Native.LogFont{Height=-13,Weight=400,CharacterSet=1,Quality=4};
                for(int i=0;i<requested.Length&&i<31;i++)logical.FaceName[i]=requested[i];
                font=CreateFontIndirectW(ref logical);Require(font!=0,"CreateFontIndirectW");
                // GDI can defer physical font mapping until selection.
                oldFont=SelectObject(dc,font);Require(oldFont!=0&&oldFont!=new nint(-1),"SelectObject font");
            }
            create=timer.Elapsed.TotalMilliseconds;
            timer.Restart();
            if(direct)
            {
                var white=new ColorF{R=241f/255,G=245f/255,B=249f/255,A=1};
                var black=new ColorF{R=0,G=0,B=0,A=1};
                var rect=new RectF{Left=4,Top=4,Right=316,Bottom=44};
                Hr(((delegate* unmanaged<nint,ColorF*,nint,nint*,int>)Slot(target,8))(target,&white,0,&brush),"CreateSolidColorBrush");
                ((delegate* unmanaged<nint,void>)Slot(target,48))(target); // BeginDraw
                ((delegate* unmanaged<nint,ColorF*,void>)Slot(target,47))(target,&black); // Clear
                fixed(char* sample=Sample)
                    ((delegate* unmanaged<nint,char*,uint,nint,RectF*,nint,int,int,void>)Slot(target,27))
                        (target,sample,(uint)Sample.Length,format,&rect,brush,0,0);
                Hr(((delegate* unmanaged<nint,nint,nint,int>)Slot(target,49))(target,0,0),"EndDraw");
            }
            else
            {
                Require(TextOutW(dc,4,4,Sample,Sample.Length),"TextOutW");
            }
            Require(GdiFlush(),"GdiFlush");
            firstDraw=timer.Elapsed.TotalMilliseconds;
            total=full.Elapsed.TotalMilliseconds;

            // On opaque GDI/D2D surfaces count non-black RGB pixels, not alpha.
            // A successful draw is not proof of visual equivalence to GDI+.
            var data=new ReadOnlySpan<byte>((void*)bits,Width*Height*4);
            for(int i=0;i<data.Length;i+=4)if((data[i]|data[i+1]|data[i+2])!=0)pixels++;
            if(pixels==0)throw new InvalidOperationException("Text draw produced no visible RGB pixels.");
            if(direct)
            {
                // Validate the requested family and matching weight against the system
                // collection AFTER timing. This does not identify per-glyph fallback.
                VerifyDirectWrite(dw,family,weight,out resolved,out detail);
            }
            else
            {
                char* name=stackalloc char[128];
                new Span<char>(name,128).Clear();
                Require(GetTextFaceW(dc,128,name)>0,"GetTextFaceW");
                resolved=new string(name);
                detail="GDI selected face; 13px requested";
            }
            status="ok";
        }
        catch(Exception ex){detail=ex.Message;}
        finally
        {
            Release(brush);Release(format);Release(target);Release(d2d);Release(dw);
            if(oldFont!=0&&oldFont!=new nint(-1))SelectObject(dc,oldFont);
            if(font!=0)DeleteObject(font);
            if(oldBitmap!=0&&oldBitmap!=new nint(-1))SelectObject(dc,oldBitmap);
            if(dib!=0)DeleteObject(dib);
            if(dc!=0)Native.DeleteDC(dc);
        }
        return string.Join('\t',new[]{status,F(init),F(surface),"",F(create),F(firstDraw),F(total),
            Clean(resolved),"13.000",direct?"dip@96dpi":"px-requested",pixels.ToString(CultureInfo.InvariantCulture),Clean(detail)});
    }

    private static void VerifyDirectWrite(nint dw,string request,int weight,out string family,out string detail)
    {
        nint collection=0,foundFamily=0,font=0;
        family="";detail="";
        try
        {
            Hr(((delegate* unmanaged<nint,nint*,int,int>)Slot(dw,3))(dw,&collection,0),"GetSystemFontCollection");
            uint index=0;int exists=0;
            fixed(char* name=request)
                Hr(((delegate* unmanaged<nint,char*,uint*,int*,int>)Slot(collection,5))(collection,name,&index,&exists),"FindFamilyName");
            if(exists==0){detail="Requested family not found; actual glyph fallback unverified.";return;}
            Hr(((delegate* unmanaged<nint,uint,nint*,int>)Slot(collection,4))(collection,index,&foundFamily),"GetFontFamily");
            Hr(((delegate* unmanaged<nint,int,int,int,nint*,int>)Slot(foundFamily,7))(foundFamily,weight,5,0,&font),"GetFirstMatchingFont");
            int actualWeight=((delegate* unmanaged<nint,int>)Slot(font,4))(font);
            family=request;
            detail=$"DirectWrite family exists; requested weight {weight}, closest weight {actualWeight}; per-glyph fallback not verified.";
        }
        catch(Exception ex){detail="Font identity verification: "+ex.Message;}
        finally{Release(font);Release(foundFamily);Release(collection);}
    }

    [StructLayout(LayoutKind.Sequential)] private struct BitmapInfoHeader
    {
        public uint Size;public int Width,Height;public ushort Planes,BitCount;
        public uint Compression,SizeImage;public int XPelsPerMeter,YPelsPerMeter;public uint ClrUsed,ClrImportant;
    }
    [StructLayout(LayoutKind.Sequential)] private struct RenderTargetProperties
    {
        public int Type,Format,AlphaMode;public float DpiX,DpiY;public int Usage,MinLevel;
    }
    [StructLayout(LayoutKind.Sequential)] private struct RectI{public int Left,Top,Right,Bottom;}
    [StructLayout(LayoutKind.Sequential)] private struct RectF{public float Left,Top,Right,Bottom;}
    [StructLayout(LayoutKind.Sequential)] private struct ColorF{public float R,G,B,A;}

    [DllImport("gdi32.dll")] private static extern nint CreateDIBSection(nint dc,ref BitmapInfoHeader info,uint usage,out nint bits,nint section,uint offset);
    [DllImport("gdi32.dll")] private static extern nint SelectObject(nint dc,nint obj);
    [DllImport("gdi32.dll")] private static extern bool DeleteObject(nint obj);
    [DllImport("gdi32.dll",ExactSpelling=true)] private static extern nint CreateFontIndirectW(ref Native.LogFont font);
    [DllImport("gdi32.dll")] private static extern int SetBkMode(nint dc,int mode);
    [DllImport("gdi32.dll")] private static extern uint SetTextColor(nint dc,uint color);
    [DllImport("gdi32.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] private static extern bool TextOutW(nint dc,int x,int y,string text,int count);
    [DllImport("gdi32.dll",ExactSpelling=true)] private static extern int GetTextFaceW(nint dc,int count,char* name);
    [DllImport("gdi32.dll")] private static extern bool GdiFlush();
    [DllImport("dwrite.dll",ExactSpelling=true)] private static extern int DWriteCreateFactory(int type,ref Guid iid,out nint factory);
    [DllImport("d2d1.dll",ExactSpelling=true)] private static extern int D2D1CreateFactory(int type,ref Guid iid,nint options,out nint factory);
}
