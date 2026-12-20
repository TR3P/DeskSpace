using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
namespace DeskSpace;

// The "Desk Space controls" window, painted directly (title, status, buttons, checkbox) on a plain top-level window.
internal sealed class ControlsWindow : NativeWindow
{
    internal sealed record Host(Func<string> Status,Action Create,Action Import,Action Restore,Action Clear,Action OpenFolder,Action Exit,Func<bool?> Startup,Action<bool> SetStartup);
    private enum Kind{Button,Primary,Check}
    private sealed class Item{public Kind Kind;public string Text="";public Action Run=()=>{};public double X,Y,W,H;}
    private const double Margin=24,ClientW=484,ClientH=411;
    private const string Subtitle="Version 0.3.5 · Native desktop preview";
    private const string Hint="Drag actual Windows icons into a Space. Drag its header to move it, double-click to rename, or right-click the header for Space actions. Hold Ctrl+Alt to interact with a Space control covered by a desktop icon.";
    private readonly Host host;
    private readonly Action closed;
    private readonly List<Item> items=new();
    private double scale=1,titleY,subtitleY,statusY,statusH,hintY,hintH;
    private IntPtr logo,bigIcon,smallIcon;
    private int hot=-1,pressed=-1,focus=-1;
    private bool tracking;
    private bool? startup;
    private string status="";

    public ControlsWindow(Host host,Action closed)
    {
        this.host=host;this.closed=closed;
        Win.GetCursorPos(out var cursor);
        uint dpi=Win.DpiAt(cursor);scale=dpi/96.0;
        const uint style=0x00C00000|0x00080000|0x00020000; // CAPTION | SYSMENU | MINIMIZEBOX (fixed size, like CanMinimize)
        var frame=new Win.RECT{Right=(int)Math.Round(ClientW*scale),Bottom=(int)Math.Round(ClientH*scale)};
        Win.AdjustWindowRectExForDpi(ref frame,style,false,0,dpi);
        Win.SystemParametersInfoW(0x30,0,out var work,0); // SPI_GETWORKAREA
        int w=frame.Width,h=frame.Height,x=work.Left+(work.Width-w)/2,y=work.Top+(work.Height-h)/2;
        Create("DeskSpaceControls",0,IntPtr.Zero,style,0,"Desk Space",x,y,w,h);
        bigIcon=TrayIcon.LoadIcon("DeskSpace.AppIcon",32);smallIcon=TrayIcon.LoadIcon("DeskSpace.AppIcon",Native.SmallIconSize());
        if(bigIcon!=IntPtr.Zero)Win.SendMessageW(Handle,Win.WM_SETICON,(IntPtr)1,bigIcon);
        if(smallIcon!=IntPtr.Zero)Win.SendMessageW(Handle,Win.WM_SETICON,IntPtr.Zero,smallIcon);
        using(var s=typeof(ControlsWindow).Assembly.GetManifestResourceStream("DeskSpace.Logo"))
            if(s!=null){var data=new byte[s.Length];s.ReadExactly(data);logo=Canvas.LoadImage(data);}
        Refresh();
        Win.ShowWindow(Handle,5);
        Activate();
    }
    public void Activate()
    {
        if(Handle==IntPtr.Zero)return;
        Win.ShowWindow(Handle,9); // SW_RESTORE
        Win.SetForegroundWindow(Handle);
    }
    public void Close(){if(Handle!=IntPtr.Zero)Win.DestroyWindow(Handle);}
    // Re-reads status and the startup setting, then repaints.
    public void Refresh()
    {
        if(Handle==IntPtr.Zero)return;
        status=host.Status();
        try{startup=host.Startup();}catch{startup=null;}
        Relayout();Redraw();
    }
    private void Redraw(){if(Handle!=IntPtr.Zero)Win.InvalidateRect(Handle,IntPtr.Zero,false);}

    private void Relayout()
    {
        items.Clear();
        double cw=ClientW-2*Margin,y=Margin;
        double th=Canvas.MeasureText("Desk Space",27,0,"Segoe UI Semibold").H,sh=Canvas.MeasureText(Subtitle,12).H;
        titleY=y+(52-th-sh)/2;subtitleY=titleY+th;
        y+=52+18;
        statusY=y;statusH=Canvas.MeasureText(status,13,cw).H;y+=statusH+16;
        double line=Canvas.MeasureText("Ag",13).H;
        y=Row(y,cw,line,[(Kind.Primary,"Create Space",host.Create),(Kind.Button,"Import 0.2 layout",host.Import),(Kind.Button,"Restore positions",host.Restore),(Kind.Button,"Clear Spaces",host.Clear)])+12;
        hintY=y;hintH=Canvas.MeasureText(Hint,13,cw).H;y+=hintH+18;
        double lh=Canvas.MeasureText("Ag",14).H,tw=Canvas.MeasureText("Start this version with Windows",14).W;
        items.Add(new(){Kind=Kind.Check,Text="Start this version with Windows",X=Margin,Y=y,W=13+8+tw,H=Math.Max(lh,18),Run=()=>host.SetStartup(startup!=true)});
        y+=Math.Max(lh,18)+16;
        Row(y,cw,line,[(Kind.Button,"Open layout folder",host.OpenFolder),(Kind.Button,"Exit Desk Space",host.Exit)]);
    }
    // Wrapping row of buttons (13/8 padding, 8 gap), returning the bottom of the row.
    private double Row(double y,double width,double line,(Kind K,string Text,Action Run)[] buttons)
    {
        double x=Margin,rowH=0,top=y;
        foreach(var b in buttons)
        {
            double w=Canvas.MeasureText(b.Text,13).W+26+2,h=line+16+2;
            if(x>Margin&&x+w>Margin+width){x=Margin;top+=rowH;rowH=0;}
            items.Add(new(){Kind=b.K,Text=b.Text,X=x,Y=top,W=w,H=h,Run=b.Run});
            x+=w+8;rowH=Math.Max(rowH,h);
        }
        return top+rowH;
    }
    private int HitTest(int px,int py)
    {
        double x=px/scale,y=py/scale;
        for(int i=0;i<items.Count;i++){var it=items[i];if(x>=it.X&&x<it.X+it.W&&y>=it.Y&&y<it.Y+it.H&&(it.Kind!=Kind.Check||startup.HasValue))return i;}
        return -1;
    }
    private void Paint()
    {
        var ps=new Win.PAINTSTRUCT();Win.BeginPaint(Handle,out ps);
        try
        {
            Win.GetClientRect(Handle,out var rc);
            int cw=Math.Max(1,rc.Width),ch=Math.Max(1,rc.Height);
            var mem=Win.CreateCompatibleDC(ps.hdc);var bmp=Win.CreateCompatibleBitmap(ps.hdc,cw,ch);var old=Win.SelectObject(mem,bmp);
            using(var c=Canvas.ForDc(mem,scale))
            {
                c.Clear(Colors.Base);
                c.Image(logo,Margin,Margin,52,52);
                c.Text("Desk Space",Margin+52+13,titleY,400,40,Colors.Text,27,family:"Segoe UI Semibold");
                c.Text(Subtitle,Margin+52+13,subtitleY,400,20,Colors.Muted,12);
                c.Text(status,Margin,statusY,ClientW-2*Margin,statusH+2,Colors.Muted,13,wrap:true);
                c.Text(Hint,Margin,hintY,ClientW-2*Margin,hintH+2,Colors.Muted,13,wrap:true);
                for(int i=0;i<items.Count;i++)Draw(c,items[i],i);
            }
            Win.BitBlt(ps.hdc,0,0,cw,ch,mem,0,0,0x00CC0020);
            Win.SelectObject(mem,old);Win.DeleteObject(bmp);Win.DeleteDC(mem);
        }
        finally{Win.EndPaint(Handle,ref ps);}
    }
    private void Draw(Canvas c,Item it,int index)
    {
        bool isHot=index==hot,isDown=index==pressed&&isHot;
        if(it.Kind==Kind.Check)
        {
            bool on=startup==true,enabled=startup.HasValue;
            double by=it.Y+(it.H-13)/2;
            uint fill=enabled?0xFFFFFFFF:0xFFBFC3C8,edge=isHot&&enabled?0xFF5593FF:0xFF8E8F8F;
            c.FillRound(fill,it.X,by,13,13,0);c.BorderRound(edge,it.X,by,13,13,0,1);
            if(on){c.Line(0xFF212121,1.75,it.X+3,by+6.5,it.X+5.5,by+9,0);c.Line(0xFF212121,1.75,it.X+5.5,by+9,it.X+10,by+4);}
            c.Text(it.Text,it.X+13+8,it.Y,it.W,it.H,enabled?Colors.Text:Colors.Muted,14,vcenter:true);
        }
        else
        {
            bool primary=it.Kind==Kind.Primary;
            uint bg=primary?(isDown?0xFF1F5282:isHot?Colors.ButtonPrimaryHover:Colors.ButtonPrimary):(isDown?0xFF263039:isHot?Colors.ButtonHover:Colors.Button);
            c.FillRound(bg,it.X,it.Y,it.W,it.H,2);c.BorderRound(Colors.ButtonEdge,it.X,it.Y,it.W,it.H,2,1);
            c.Text(it.Text,it.X,it.Y,it.W,it.H,Colors.Text,13,vcenter:true,hAlign:1);
        }
        if(index==focus)c.BorderRound(Colors.Accent,it.X-2,it.Y-2,it.W+4,it.H+4,3,1);
    }
    private void Activate(int index)
    {
        if(index<0||index>=items.Count)return;
        var item=items[index];
        item.Run();
        if(Handle!=IntPtr.Zero)Refresh();
    }
    protected override IntPtr OnMessage(uint m,IntPtr w,IntPtr l)
    {
        switch(m)
        {
            case Win.WM_ERASEBKGND:return (IntPtr)1;
            case Win.WM_PAINT:Paint();return IntPtr.Zero;
            case Win.WM_ACTIVATE:
                if((int)((long)w&0xFFFF)!=0)Refresh();
                break;
            case Win.WM_SETCURSOR:
                if(Win.Lo(l)==1&&hot>=0&&items[hot].Kind!=Kind.Check){Win.SetCursor(Win.Cursor(32649));return (IntPtr)1;}
                break;
            case Win.WM_MOUSEMOVE:
            {
                if(!tracking){var t=new Win.TRACKMOUSE{Size=(uint)Marshal.SizeOf<Win.TRACKMOUSE>(),Flags=2,Window=Handle};Win.TrackMouseEvent(ref t);tracking=true;}
                int h=HitTest(Win.Lo(l),Win.Hi(l));
                if(h!=hot){hot=h;Redraw();}
                return IntPtr.Zero;
            }
            case Win.WM_MOUSELEAVE:tracking=false;if(hot!=-1){hot=-1;Redraw();}return IntPtr.Zero;
            case Win.WM_LBUTTONDOWN:
                pressed=HitTest(Win.Lo(l),Win.Hi(l));focus=-1;
                if(pressed>=0)Win.SetCapture(Handle);
                Redraw();return IntPtr.Zero;
            case Win.WM_LBUTTONUP:
            {
                int was=pressed;pressed=-1;Win.ReleaseCapture();
                int h=HitTest(Win.Lo(l),Win.Hi(l));
                Redraw();
                if(was>=0&&h==was)Activate(was);
                return IntPtr.Zero;
            }
            case Win.WM_KEYDOWN:
            {
                int key=(int)(long)w;
                if(key==9) // Tab / Shift+Tab move the focus ring through the controls
                {
                    int dir=(Win.GetKeyState(0x10)&0x8000)!=0?-1:1,count=items.Count;
                    for(int n=0;n<count;n++)
                    {
                        focus=((focus<0?(dir>0?-1:0):focus)+dir+count)%count;
                        if(items[focus].Kind!=Kind.Check||startup.HasValue)break;
                    }
                    Redraw();return IntPtr.Zero;
                }
                if((key==32||key==13)&&focus>=0){Activate(focus);return IntPtr.Zero;}
                break;
            }
            case 0x02E0: // WM_DPICHANGED
            {
                scale=(((long)w>>16)&0xFFFF)/96.0;
                var r=Marshal.PtrToStructure<Win.RECT>(l);
                Win.SetWindowPos(Handle,IntPtr.Zero,r.Left,r.Top,r.Width,r.Height,0x0004|0x0010);
                Relayout();Redraw();return IntPtr.Zero;
            }
            case Win.WM_NCDESTROY:
                Canvas.DisposeImage(logo);logo=IntPtr.Zero;
                if(bigIcon!=IntPtr.Zero){Native.DestroyIcon(bigIcon);bigIcon=IntPtr.Zero;}
                if(smallIcon!=IntPtr.Zero){Native.DestroyIcon(smallIcon);smallIcon=IntPtr.Zero;}
                var result=Default(m,w,l);
                closed();
                return result;
        }
        return Default(m,w,l);
    }
}
