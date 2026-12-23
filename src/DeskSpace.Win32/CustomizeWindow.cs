using System;
using System.Runtime.InteropServices;
using DeskSpace.Core;

namespace DeskSpace;

internal enum BackdropPreview { Basic, Frosted, Glass }

internal sealed class CustomizeWindow : NativeWindow
{
    private const uint CaptionedPopup = Win.WS_POPUP | 0x00C80000; // WS_CAPTION | WS_SYSMENU
    private const uint TabStop = 0x10000;
    private const int ScaleUnits = 100;
    private const int BodyId = 101, HeaderId = 102, BorderId = 103, BackdropId = 104, ResetId = 105;
    private const uint GetPosition = 0x400, SetPosition = 0x405, SetRange = 0x406;
    private const uint GetCheck = 0xF0, SetCheck = 0xF1;

    [StructLayout(LayoutKind.Sequential)]
    private struct CommonControls { public uint Size,Classes; }
    [DllImport("comctl32.dll")] private static extern bool InitCommonControlsEx(ref CommonControls controls);
    [DllImport("user32.dll")] private static extern IntPtr GetSysColorBrush(int index);
    [DllImport("user32.dll")] private static extern bool AdjustWindowRectExForDpi(ref Win.RECT rect,uint style,bool menu,uint ex,uint dpi);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] private static extern bool SetWindowTextW(IntPtr window,string text);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageW")]
    private static extern IntPtr SendText(IntPtr window,uint message,IntPtr wParam,string value);
    [DllImport("user32.dll")] private static extern bool IsChild(IntPtr parent,IntPtr child);
    [DllImport("user32.dll",ExactSpelling=true)] private static extern bool IsDialogMessageW(IntPtr window,ref Win.MSG message);

    private readonly double scale;
    private readonly Func<SpaceAppearance,BackdropPreview,bool> preview;
    private readonly Action<SpaceAppearance?> finished;
    private readonly Func<Win.MSG,bool> filter;
    private readonly IntPtr body,header,border,backdrop,bodyLabel,headerLabel,status;
    private IntPtr font;
    private SpaceAppearance candidate;
    private bool ready,done;

    public CustomizeWindow(Display display,Win.RECT space,SpaceAppearance original,
        Func<SpaceAppearance,BackdropPreview,bool> preview,Action<SpaceAppearance?> finished)
    {
        scale=display.Scale;
        this.preview=preview;
        this.finished=finished;
        candidate=original;
        filter=Filter;
        var controls=new CommonControls{Size=8,Classes=4}; // ICC_BAR_CLASSES
        if(!InitCommonControlsEx(ref controls))throw new InvalidOperationException("Unable to initialize the opacity sliders.");
        var size=new Win.RECT{Right=Px(350),Bottom=Px(261)};
        AdjustWindowRectExForDpi(ref size,CaptionedPopup,false,Win.WS_EX_TOOLWINDOW,display.Dpi);
        var work=display.Work;
        int gap=Px(12);
        int x=space.Right+gap+size.Width<=work.Right?space.Right+gap:space.Left-gap-size.Width;
        int y=space.Top;
        if(x<work.Left&&space.Bottom+gap+size.Height<=work.Bottom){x=space.Left;y=space.Bottom+gap;}
        x=Math.Clamp(x,work.Left,Math.Max(work.Left,work.Right-size.Width));
        y=Math.Clamp(y,work.Top,Math.Max(work.Top,work.Bottom-size.Height));

        try
        {
            Create("DeskSpaceCustomize",0,GetSysColorBrush(15),CaptionedPopup,Win.WS_EX_TOOLWINDOW,
                "Customize Space",x,y,size.Width,size.Height,Ui.Hwnd);
            font=Win.CreateFontW(-Px(13),0,0,0,400,0,0,0,1,0,0,5,0,"Segoe UI");
            bodyLabel=Control("STATIC","",0,0,16,14,318,20);
            body=Slider(BodyId,36);
            headerLabel=Control("STATIC","",0,0,16,69,318,20);
            header=Slider(HeaderId,91);
            border=Control("BUTTON","Show border",TabStop|3,BorderId,16,124,318,23);
            Control("STATIC","Background preview",0,0,16,156,144,20);
            backdrop=Control("COMBOBOX","",TabStop|3,BackdropId,159,151,175,115);
            foreach(var label in new[]{"Basic","Frosted (preview)","Glass blur (preview)"})
                SendText(backdrop,0x143,IntPtr.Zero,label); // CB_ADDSTRING
            status=Control("STATIC","",0,0,16,182,318,34);
            Control("BUTTON","Reset",TabStop,ResetId,16,223,76,28);
            Control("BUTTON","Apply",TabStop|1,1,174,223,76,28);
            Control("BUTTON","Cancel",TabStop,2,258,223,76,28);
            LoadControls();
            ready=true;
            Ui.KeyFilter=filter;
            Win.ShowWindow(Handle,5);
            Win.SetForegroundWindow(Handle);
            Win.SetFocus(body);
        }
        catch
        {
            Dispose();
            throw;
        }
    }

    private int Px(int value)=>Math.Max(1,(int)Math.Round(value*scale));
    private IntPtr Control(string cls,string text,uint style,int id,int x,int y,int width,int height)
    {
        var window=Win.CreateWindowExW(0,cls,text,Win.WS_CHILD|Win.WS_VISIBLE|style,
            Px(x),Px(y),Px(width),Px(height),Handle,(IntPtr)id,Win.GetModuleHandleW(null),IntPtr.Zero);
        if(window==IntPtr.Zero)throw new InvalidOperationException("Unable to create the appearance control.");
        Win.SendMessageW(window,Win.WM_SETFONT,font,IntPtr.Zero);
        return window;
    }
    private IntPtr Slider(int id,int y)
    {
        var slider=Control("msctls_trackbar32","",TabStop|0x10,id,12,y,324,27); // TBS_NOTICKS
        Win.SendMessageW(slider,SetRange,IntPtr.Zero,(IntPtr)(ScaleUnits<<16));
        return slider;
    }
    private static int Read(IntPtr control,uint message)=>(int)Win.SendMessageW(control,message,IntPtr.Zero,IntPtr.Zero);

    private void LoadControls()
    {
        Win.SendMessageW(body,SetPosition,(IntPtr)1,(IntPtr)candidate.BodyOpacity);
        Win.SendMessageW(header,SetPosition,(IntPtr)1,(IntPtr)AppearanceColors.HeaderPercent(candidate));
        Win.SendMessageW(border,SetCheck,candidate.ShowBorder?(IntPtr)1:IntPtr.Zero,IntPtr.Zero);
        Win.SendMessageW(backdrop,0x14E,IntPtr.Zero,IntPtr.Zero); // CB_SETCURSEL
        Preview();
    }
    private void Preview()
    {
        SetWindowTextW(bodyLabel,$"Body opacity  {candidate.BodyOpacity}%");
        SetWindowTextW(headerLabel,$"Header opacity  {AppearanceColors.HeaderPercent(candidate)}%");
        var mode=(BackdropPreview)Read(backdrop,0x147); // CB_GETCURSEL
        bool blurAccepted=preview(candidate,mode);
        SetWindowTextW(status,mode switch
        {
            BackdropPreview.Glass when !blurAccepted=>"Glass blur is unavailable on this window.",
            BackdropPreview.Glass or BackdropPreview.Frosted=>"Background effects are previewed until you close this window.",
            _=>""
        });
    }

    private bool Filter(Win.MSG message)
    {
        if(message.hwnd!=Handle&&!IsChild(Handle,message.hwnd))return false;
        if((int)message.wParam==27){Cancel();return true;}
        return IsDialogMessageW(Handle,ref message);
    }
    public void Cancel()=>Finish(null);
    private void Finish(SpaceAppearance? appearance)
    {
        if(done)return;
        done=true;
        Dispose();
        finished(appearance);
    }
    public override void Dispose()
    {
        if(ReferenceEquals(Ui.KeyFilter,filter))Ui.KeyFilter=null;
        base.Dispose();
        if(font!=IntPtr.Zero){Win.DeleteObject(font);font=IntPtr.Zero;}
    }
    protected override IntPtr OnMessage(uint message,IntPtr w,IntPtr l)
    {
        if(!ready||done)return Default(message,w,l);
        switch(message)
        {
            case Win.WM_CLOSE:
                Cancel();
                return IntPtr.Zero;
            case 0x114 when l==body||l==header: // WM_HSCROLL
                candidate=l==body?candidate with {BodyOpacity=Read(body,GetPosition)}
                    :candidate with {HeaderOpacity=Read(header,GetPosition)};
                Preview();
                return IntPtr.Zero;
            case Win.WM_COMMAND:
                switch((int)w&0xFFFF)
                {
                    case 1: Finish(candidate);break;
                    case 2: Cancel();break;
                    case BorderId:
                        candidate=candidate with {ShowBorder=Read(border,GetCheck)==1};
                        Preview();
                        break;
                    case BackdropId when ((long)w>>16)==1: // CBN_SELCHANGE
                        Preview();
                        break;
                    case ResetId:
                        candidate=candidate with {BodyOpacity=SpaceAppearance.DefaultBodyOpacity,HeaderOpacity=null,ShowBorder=true};
                        LoadControls();
                        break;
                }
                return IntPtr.Zero;
        }
        return Default(message,w,l);
    }
}
