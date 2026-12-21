using System;
using System.Collections.Generic;
using DeskSpace.Core;
namespace DeskSpace;

// Guides exist only during an active gesture. Each is a thin, click-through
// layered window, not a full-screen bitmap or input surface.
internal sealed class AlignmentGuideLayer : IDisposable
{
    private readonly List<GuideWindow> windows=new();
    public void Show(Display display,IReadOnlyList<AlignmentGuide> guides,IntPtr desktop)
    {
        try
        {
            int used=0;
            foreach(var guide in guides)
            {
                var rect=PhysicalRect(display,guide);
                if(rect.Width<=0||rect.Height<=0)continue;
                if(used==windows.Count)windows.Add(new GuideWindow());
                windows[used++].Present(rect,desktop);
            }
            while(windows.Count>used){windows[^1].Dispose();windows.RemoveAt(windows.Count-1);}
        }
        catch(Exception ex){Dispose();Native.Log("Alignment guide",ex);}
    }
    private static Win.RECT PhysicalRect(Display d,AlignmentGuide g)
    {
        int x1=(int)Math.Round(d.Work.Left+g.X1*d.Scale),x2=(int)Math.Round(d.Work.Left+g.X2*d.Scale);
        int y1=(int)Math.Round(d.Work.Top+g.Y1*d.Scale),y2=(int)Math.Round(d.Work.Top+g.Y2*d.Scale);
        int half=Math.Max(1,(int)Math.Round(d.Scale));
        int left=Math.Min(x1,x2),right=Math.Max(x1,x2);
        int top=Math.Min(y1,y2),bottom=Math.Max(y1,y2);
        if(x1==x2){left-=half;right+=half+1;}
        if(y1==y2){top-=half;bottom+=half+1;}
        return new(){Left=Math.Max(left,d.Work.Left),Right=Math.Min(right,d.Work.Right),
            Top=Math.Max(top,d.Work.Top),Bottom=Math.Min(bottom,d.Work.Bottom)};
    }
    public void Dispose(){foreach(var window in windows)window.Dispose();windows.Clear();}

    private sealed unsafe class GuideWindow : NativeWindow
    {
        private PixelBuffer? buffer;
        private Win.RECT previous;
        private bool visible;
        public GuideWindow()=>Create("DeskSpaceAlignmentGuide",0,IntPtr.Zero,Win.WS_POPUP,
            Win.WS_EX_LAYERED|Win.WS_EX_TOOLWINDOW|Win.WS_EX_NOACTIVATE|0x20u,null,0,0,1,1);
        public void Present(Win.RECT r,IntPtr desktop)
        {
            if(visible&&r.Left==previous.Left&&r.Top==previous.Top&&r.Right==previous.Right&&r.Bottom==previous.Bottom)return;
            if(buffer==null||buffer.Width!=r.Width||buffer.Height!=r.Height)
            {
                buffer?.Dispose();buffer=new PixelBuffer(r.Width,r.Height);
                if(buffer.Bits==IntPtr.Zero)throw new InvalidOperationException("Guide bitmap unavailable");
                var pixels=new Span<uint>((void*)buffer.Bits,buffer.Width*buffer.Height);
                pixels.Fill(Colors.Accent);
                // Contrasting outline so the line remains visible on light wallpapers.
                bool vertical=r.Height>=r.Width;
                for(int y=0;y<r.Height;y++)for(int x=0;x<r.Width;x++)
                    if(vertical?(x==0||x==r.Width-1):(y==0||y==r.Height-1))
                        pixels[y*r.Width+x]=0xFF202730;
                var pos=new Win.POINT{X=r.Left,Y=r.Top};var size=new Win.SIZE{W=r.Width,H=r.Height};
                var src=new Win.POINT();var blend=new Win.BLEND{Alpha=255,Format=1};
                if(!Win.UpdateLayeredWindow(Handle,IntPtr.Zero,ref pos,ref size,buffer.Dc,ref src,0,ref blend,2))
                    throw new InvalidOperationException("Guide window could not be displayed");
            }
            else Win.SetWindowPos(Handle,IntPtr.Zero,r.Left,r.Top,0,0,0x0001|0x0004|0x0010|0x0200);
            previous=r;
            if(!visible)
            {
                Native.SendToBack(Handle,desktop);
                Win.SetWindowPos(Handle,IntPtr.Zero,0,0,0,0,0x0001|0x0002|0x0004|0x0010|0x0040);
                visible=true;
            }
        }
        protected override IntPtr OnMessage(uint m,IntPtr w,IntPtr l)
            =>m==Win.WM_MOUSEACTIVATE?(IntPtr)3:m==0x0084?(IntPtr)(-1):Default(m,w,l);
        public override void Dispose(){base.Dispose();buffer?.Dispose();buffer=null;}
    }
}
