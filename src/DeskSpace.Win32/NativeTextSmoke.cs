#if DESKSPACE_STARTUP_EXPERIMENT
using System;

namespace DeskSpace;

// Run before the instance mutex or any Explorer/UI interaction. This is a
// memory-only Windows smoke test, not an interactive visual acceptance test.
internal static unsafe class NativeTextSmoke
{
    private static void Check(bool condition,int code)
    {
        if(!condition)throw new SmokeFailure(code);
    }
    private sealed class SmokeFailure(int code):Exception
    {
        internal int Code{get;}=code;
    }

    internal static int Run()
    {
        try
        {
            Check(NativeText.Enabled,10);
            Check(NativeText.Premultiply(0x80FF8040,255)==0x80804020,11);
            Check(NativeText.Premultiply(0x80FF8040,128)==0x40402010,12);
            Check(NativeText.Premultiply(0xFFFFFFFF,0)==0,13);
            Canvas.Startup();
            foreach(double scale in new[]{1.0,1.25,1.5,2.0})
            {
                const string title="DeskSpace & 漢字 — long title";
                int w=(int)(90*scale),h=(int)(28*scale);
                Check(NativeText.TryRasterize(title,"Segoe UI Semibold",13,scale,w,h,0x80F1F5F9,
                    false,true,true,0,out var mask),20);
                Check(NativeText.TryRasterize(title,"Segoe UI Semibold",13,scale,w,h,0x80F1F5F9,
                    false,true,true,0,out var cached)&&ReferenceEquals(mask,cached),21);
                bool visible=false;
                foreach(uint p in mask)
                {
                    uint a=p>>24;
                    Check(a<=128&&(p&255)<=a&&((p>>8)&255)<=a&&((p>>16)&255)<=a,22);
                    if(a>0)visible=true;
                }
                Check(visible,23);
                var measure=Canvas.MeasureText("Create & rename Space",13,scale:scale);
                Check(measure.W>0&&measure.H>0,24);
                using var buffer=new PixelBuffer((int)(180*scale),(int)(70*scale));
                Check(buffer.Bits!=IntPtr.Zero&&buffer.Dc!=IntPtr.Zero,25);
                using(var c=Canvas.ForBits(buffer.Bits,buffer.Width,buffer.Height,scale))
                {
                    c.Clear();
                    c.Text(title,12,8,90,28,0x80F1F5F9,ellipsis:true,vcenter:true,family:"Segoe UI Semibold");
                    // Include a shape drawn AFTER the text, as in owner-drawn menus.
                    c.FillRound(0xFF123456,130,10,16,16,0);
                }
                var data=new ReadOnlySpan<uint>((void*)buffer.Bits,buffer.Width*buffer.Height);
                bool hasText=false,hasShape=false;
                for(int y=0;y<buffer.Height;y++)for(int x=0;x<buffer.Width;x++)
                {
                    uint p=data[y*buffer.Width+x],a=p>>24;
                    Check((p&255)<=a&&((p>>8)&255)<=a&&((p>>16)&255)<=a,26);
                    if(x>=10*scale&&x<104*scale&&y>=6*scale&&y<38*scale&&a>0)
                    {Check(a<=128,27);hasText=true;}
                    if(x>132*scale&&x<143*scale&&y>12*scale&&y<23*scale&&a==255)hasShape=true;
                    if(x<8*scale||y>40*scale)Check(a==0,28);
                }
                Check(hasText&&hasShape,29);
                // Exercise HDC drawing and the translated coordinate system used by popup menus.
                using(var c=Canvas.ForDc(buffer.Dc,scale))
                {
                    c.Clear(0xFF202730);
                    c.Translate(10,10);
                    c.Text("Menu & item",4,0,120,28,0x80F1F5F9,vcenter:true);
                }
                bool menuText=false;
                for(int y=(int)(10*scale);y<(int)(38*scale);y++)
                    for(int x=(int)(14*scale);x<(int)(134*scale);x++)
                        if((data[y*buffer.Width+x]&0xFFFFFF)!=0x202730)menuText=true;
                Check(menuText,31);
                Check(Canvas.NativeTextFallbacks==0,30);
            }
            return 0;
        }
        catch(SmokeFailure e){return e.Code;}
        catch{return 99;}
        finally{NativeText.Shutdown();}
    }
}
#endif
