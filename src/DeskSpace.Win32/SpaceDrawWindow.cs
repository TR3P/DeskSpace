using System;
using System.Drawing;
using System.Linq;
using DeskSpace.Core;
namespace DeskSpace;

// A temporary, explicitly activated drawing mode. Outside this window's lifetime,
// the desktop receives its normal mouse input; no global mouse hook is installed.
internal sealed class SpaceDrawWindow(Display display,Func<Box,int,int,(Box Bounds,bool Valid,AlignmentGuide[] Guides)> preview,Action<Box?> finished) : NativeWindow
{
    private PixelBuffer? buffer;
    private Point? start;
    private (Box Bounds,bool Valid,AlignmentGuide[] Guides)? selection;
    private bool done,armed;
    private readonly Box work=new(display.Work.X,display.Work.Y,display.Work.Width,display.Work.Height);

    public void Open()
    {
        try
        {
            Create("DeskSpaceDraw",0,IntPtr.Zero,Win.WS_POPUP,Win.WS_EX_LAYERED|Win.WS_EX_TOOLWINDOW|0x8,null,
                display.Work.X,display.Work.Y,display.Work.Width,display.Work.Height);
            buffer=new PixelBuffer(display.Work.Width,display.Work.Height);
            if(buffer.Bits==IntPtr.Zero||!Render()){Native.Log("Drawing overlay could not be displayed");Cancel();return;}
            Win.ShowWindow(Handle,5);
            Win.SetForegroundWindow(Handle);
            if(Win.GetForegroundWindow()!=Handle){Native.Log("Drawing overlay could not take focus");Cancel();return;}
            armed=true;Win.SetFocus(Handle);Win.SetCursor(Win.Cursor(32515)); // IDC_CROSS
        }
        catch(Exception ex){Native.Log("Start drawing Space",ex);Cancel();}
    }
    private (Box Bounds,bool Valid,AlignmentGuide[] Guides)? Placement()
    {
        if(start is not Point p)return null;
        var end=Native.CursorPosition();
        var raw=OverlayGeometry.Selection(work,display.Scale,p.X,p.Y,end.X,end.Y);
        return raw is Box b?preview(b,end.X<p.X?-1:1,end.Y<p.Y?-1:1):null;
    }
    private void Update()
    {
        var next=Placement();
        if(next is null&&selection is null)return;
        if(next is {} n&&selection is {} old&&n.Bounds==old.Bounds&&n.Valid==old.Valid&&n.Guides.SequenceEqual(old.Guides))return;
        selection=next;
        if(!Render())Cancel();
    }
    private bool Render()
    {
        if(buffer==null)return false;
        using(var c=Canvas.ForBits(buffer.Bits,buffer.Width,buffer.Height,display.Scale))
        {
            // Nonzero alpha intentionally captures clicks only while drawing.
            c.Clear(0x22000000);
            if(selection is {} p)
            {
                var b=p.Bounds;
                c.FillRound(p.Valid?0x55478EDCu:0x55F87171u,b.X,b.Y,b.W,b.H,10);
                c.BorderRound(p.Valid?Colors.Accent:0xFFF87171,b.X,b.Y,b.W,b.H,10,2);
                if(p.Valid)foreach(var guide in p.Guides)
                {
                    c.Line(0xFF202730,3,guide.X1,guide.Y1,guide.X2,guide.Y2);
                    c.Line(Colors.Accent,1.5,guide.X1,guide.Y1,guide.X2,guide.Y2);
                }
            }
            string hint=selection is {Valid:false}?"Spaces cannot overlap · Esc to cancel":"Click and drag to create a Space · Esc to cancel";
            double width=Math.Min(display.Width-8,Math.Max(200,c.Measure(hint,14).W+28));
            double x=(display.Width-width)/2;
            c.FillRound(0xF0202730,x,8,width,34,8);
            c.Text(hint,x+4,8,width-8,34,Colors.Text,14,ellipsis:true,vcenter:true,hAlign:1);
        }
        var pos=new Win.POINT{X=display.Work.X,Y=display.Work.Y};
        var size=new Win.SIZE{W=buffer.Width,H=buffer.Height};var src=new Win.POINT();
        var blend=new Win.BLEND{Alpha=255,Format=1};
        return Win.UpdateLayeredWindow(Handle,IntPtr.Zero,ref pos,ref size,buffer.Dc,ref src,0,ref blend,2);
    }
    public void Cancel()=>Finish(null);
    private void Finish(Box? raw)
    {
        if(done)return;done=true;armed=false;
        if(Handle!=IntPtr.Zero&&Win.GetCapture()==Handle)Win.ReleaseCapture();
        Dispose();buffer?.Dispose();buffer=null;
        finished(raw);
    }
    protected override IntPtr OnMessage(uint m,IntPtr w,IntPtr l)
    {
        if(done)return Default(m,w,l);
        switch(m)
        {
            case Win.WM_SETCURSOR:Win.SetCursor(Win.Cursor(32515));return (IntPtr)1;
            case Win.WM_LBUTTONDOWN:
                if(armed&&start==null){start=Native.CursorPosition();Win.SetCapture(Handle);if(Win.GetCapture()!=Handle)Cancel();}
                return IntPtr.Zero;
            case Win.WM_MOUSEMOVE:
                if(start!=null)Update();return IntPtr.Zero;
            case Win.WM_LBUTTONUP:
                var placement=Placement();
                Finish(placement is {Valid:true} p?p.Bounds:null);return IntPtr.Zero;
            case Win.WM_KEYDOWN:
            case 0x104: // WM_SYSKEYDOWN (including Escape while Alt is held)
                if((int)w==27){Cancel();return IntPtr.Zero;}break;
            case Win.WM_ACTIVATE:
                if(armed&&Win.Lo(w)==0){Cancel();return IntPtr.Zero;}break;
            case Win.WM_CAPTURECHANGED:
                if(start!=null&&l!=Handle){Cancel();return IntPtr.Zero;}break;
            case 0x1F: // WM_CANCELMODE
            case Win.WM_CLOSE:
            case Win.WM_RBUTTONUP:
                Cancel();return IntPtr.Zero;
        }
        return Default(m,w,l);
    }
}
