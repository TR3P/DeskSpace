using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
namespace DeskSpace;

internal readonly record struct PointD(double X,double Y);

// Thin Win32 surface used by the whole UI layer. Everything here is a direct system call; there is no UI framework.
internal static unsafe class Win
{
    public const uint WS_POPUP=0x80000000,WS_CHILD=0x40000000,WS_VISIBLE=0x10000000,WS_CAPTION=0x00C00000,WS_SYSMENU=0x00080000,WS_MINIMIZEBOX=0x00020000,WS_CLIPCHILDREN=0x02000000;
    public const uint WS_EX_TOOLWINDOW=0x80,WS_EX_LAYERED=0x80000,WS_EX_NOACTIVATE=0x08000000;
    public const uint WM_DESTROY=0x2,WM_SIZE=0x5,WM_ACTIVATE=0x6,WM_SETFOCUS=0x7,WM_KILLFOCUS=0x8,WM_PAINT=0xF,WM_CLOSE=0x10,WM_ERASEBKGND=0x14,WM_ENDSESSION=0x16,WM_SETTINGCHANGE=0x1A,
        WM_DRAWITEM=0x2B,WM_MEASUREITEM=0x2C,WM_NCDESTROY=0x82,WM_SETCURSOR=0x20,WM_MOUSEACTIVATE=0x21,WM_DISPLAYCHANGE=0x7E,WM_COMMAND=0x111,WM_TIMER=0x113,WM_CTLCOLOREDIT=0x133,
        WM_KEYDOWN=0x100,WM_MOUSEMOVE=0x200,WM_LBUTTONDOWN=0x201,WM_LBUTTONUP=0x202,WM_LBUTTONDBLCLK=0x203,WM_RBUTTONUP=0x205,WM_MOUSELEAVE=0x2A3,WM_CAPTURECHANGED=0x215,
        WM_INPUT=0xFF,WM_DPICHANGED=0x2E0,WM_APP=0x8000,WM_SETICON=0x80,WM_SETFONT=0x30,WM_GETTEXTLENGTH=0xE,WM_GETTEXT=0xD,WM_NULL=0;
    [StructLayout(LayoutKind.Sequential)] public struct POINT{public int X,Y;}
    [StructLayout(LayoutKind.Sequential)] public struct RECT{public int Left,Top,Right,Bottom;public int Width=>Right-Left;public int Height=>Bottom-Top;}
    [StructLayout(LayoutKind.Sequential)] public struct SIZE{public int W,H;}
    [StructLayout(LayoutKind.Sequential)] public struct MSG{public IntPtr hwnd;public uint message;public IntPtr wParam,lParam;public uint time;public POINT pt;}
    [StructLayout(LayoutKind.Sequential)] public struct WNDCLASSEX{public uint cbSize,style;public IntPtr lpfnWndProc;public int cbClsExtra,cbWndExtra;public IntPtr hInstance,hIcon,hCursor,hbrBackground,lpszMenuName,lpszClassName,hIconSm;}
    [StructLayout(LayoutKind.Sequential)] public struct BLEND{public byte Op,Flags,Alpha,Format;}
    [StructLayout(LayoutKind.Sequential)] public struct BITMAPINFOHEADER{public uint Size;public int Width,Height;public ushort Planes,BitCount;public uint Compression,SizeImage;public int XPels,YPels;public uint ClrUsed,ClrImportant;}
    [StructLayout(LayoutKind.Sequential)] public struct PAINTSTRUCT{public IntPtr hdc;public int fErase;public RECT rcPaint;public int fRestore,fIncUpdate;public fixed byte rgbReserved[32];}
    [StructLayout(LayoutKind.Sequential)] public struct TRACKMOUSE{public uint Size,Flags;public IntPtr Window;public uint HoverTime;}
    [StructLayout(LayoutKind.Sequential)] public struct DRAWITEM{public uint CtlType,CtlID,ItemID,ItemAction,ItemState;public IntPtr Window,Dc;public RECT Rect;public UIntPtr ItemData;}
    [StructLayout(LayoutKind.Sequential)] public struct MEASUREITEM{public uint CtlType,CtlID,ItemID,Width,Height;public UIntPtr ItemData;}
    [StructLayout(LayoutKind.Sequential)] public struct TPMPARAMS{public uint Size;public RECT Exclude;}
    [StructLayout(LayoutKind.Sequential)] public struct MENUINFO{public uint Size,Mask,Style,MaxHeight;public IntPtr Back;public uint ContextHelpID;public UIntPtr MenuData;}

    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern ushort RegisterClassExW(ref WNDCLASSEX c);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr CreateWindowExW(uint ex,string cls,string? title,uint style,int x,int y,int w,int h,IntPtr parent,IntPtr menu,IntPtr inst,IntPtr param);
    [DllImport("user32.dll")] public static extern IntPtr DefWindowProcW(IntPtr h,uint m,IntPtr w,IntPtr l);
    [DllImport("user32.dll",SetLastError=true)] public static extern bool RegisterHotKey(IntPtr h,int id,uint modifiers,uint key);
    [DllImport("user32.dll")] public static extern bool UnregisterHotKey(IntPtr h,int id);
    [DllImport("user32.dll")] public static extern bool DestroyWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int cmd);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int w,int cx,uint flags);
    [DllImport("user32.dll")] public static extern int GetMessageW(out MSG m,IntPtr h,uint min,uint max);
    [DllImport("user32.dll")] public static extern bool TranslateMessage(ref MSG m);
    [DllImport("user32.dll")] public static extern IntPtr DispatchMessageW(ref MSG m);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);
    [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h,uint m,IntPtr w,IntPtr l);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,EntryPoint="SendMessageW")] public static extern IntPtr SendText(IntPtr h,uint m,IntPtr w,string l);
    [DllImport("user32.dll")] public static extern void PostQuitMessage(int code);
    [DllImport("user32.dll")] public static extern nuint SetTimer(IntPtr h,nuint id,uint ms,IntPtr proc);
    [DllImport("user32.dll")] public static extern bool KillTimer(IntPtr h,nuint id);
    [DllImport("user32.dll")] public static extern IntPtr SetCapture(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ReleaseCapture();
    [DllImport("user32.dll")] public static extern IntPtr GetCapture();
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr h,ref POINT p);
    [DllImport("user32.dll")] public static extern IntPtr LoadCursorW(IntPtr inst,IntPtr name);
    [DllImport("user32.dll")] public static extern IntPtr SetCursor(IntPtr c);
    [DllImport("user32.dll")] public static extern bool TrackMouseEvent(ref TRACKMOUSE t);
    [DllImport("user32.dll")] public static extern IntPtr BeginPaint(IntPtr h,out PAINTSTRUCT ps);
    [DllImport("user32.dll")] public static extern bool EndPaint(IntPtr h,ref PAINTSTRUCT ps);
    [DllImport("user32.dll")] public static extern bool InvalidateRect(IntPtr h,IntPtr r,bool erase);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out RECT r);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out RECT r);
    [DllImport("user32.dll")] public static extern int FrameRect(IntPtr dc,ref RECT r,IntPtr brush);
    [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr h,IntPtr dc);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int MessageBoxW(IntPtr h,string text,string title,uint flags);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern uint GetDpiForSystem();
    [DllImport("user32.dll")] public static extern bool AdjustWindowRectExForDpi(ref RECT r,uint style,bool menu,uint ex,uint dpi);
    [DllImport("user32.dll")] public static extern bool SystemParametersInfoW(uint action,uint param,out RECT value,uint flags);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr SetFocus(IntPtr h);
    [DllImport("user32.dll")] public static extern short GetKeyState(int key);
    [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h,int x,int y,int w,int ht,bool repaint);
    [DllImport("user32.dll")] public static extern IntPtr CreatePopupMenu();
    [DllImport("user32.dll")] public static extern bool DestroyMenu(IntPtr m);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern bool AppendMenuW(IntPtr m,uint flags,UIntPtr id,UIntPtr data);
    [DllImport("user32.dll")] public static extern bool SetMenuInfo(IntPtr m,ref MENUINFO i);
    [DllImport("user32.dll")] public static extern uint TrackPopupMenuEx(IntPtr m,uint flags,int x,int y,IntPtr owner,IntPtr p);
    [DllImport("user32.dll")] public static extern bool UpdateLayeredWindow(IntPtr h,IntPtr dst,ref POINT pos,ref SIZE size,IntPtr src,ref POINT srcPos,uint key,ref BLEND blend,uint flags);
    [DllImport("user32.dll")] public static extern IntPtr MonitorFromPoint(POINT p,uint flags);
    [DllImport("shcore.dll")] public static extern int GetDpiForMonitor(IntPtr m,int type,out uint x,out uint y);
    [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")] public static extern bool DeleteDC(IntPtr dc);
    [DllImport("gdi32.dll")] public static extern IntPtr SelectObject(IntPtr dc,IntPtr o);
    [DllImport("gdi32.dll")] public static extern bool DeleteObject(IntPtr o);
    [DllImport("gdi32.dll")] public static extern IntPtr CreateSolidBrush(uint rgb);
    [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleBitmap(IntPtr dc,int w,int h);
    [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr dst,int x,int y,int w,int h,IntPtr src,int sx,int sy,uint rop);
    [DllImport("gdi32.dll")] public static extern uint SetTextColor(IntPtr dc,uint c);
    [DllImport("gdi32.dll")] public static extern uint SetBkColor(IntPtr dc,uint c);
    [DllImport("gdi32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr CreateFontW(int h,int w,int esc,int ori,int weight,uint italic,uint underline,uint strike,uint charset,uint outPrec,uint clipPrec,uint quality,uint pitch,string face);
    [DllImport("gdi32.dll")] public static extern IntPtr CreateDIBSection(IntPtr dc,ref BITMAPINFOHEADER info,uint usage,out IntPtr bits,IntPtr section,uint offset);
    [DllImport("ole32.dll")] public static extern int CreateStreamOnHGlobal(IntPtr global,bool release,out IntPtr stream);
    [DllImport("kernel32.dll")] public static extern IntPtr GlobalAlloc(uint flags,UIntPtr size);
    [DllImport("kernel32.dll")] public static extern IntPtr GlobalLock(IntPtr h);
    [DllImport("kernel32.dll")] public static extern bool GlobalUnlock(IntPtr h);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] public static extern IntPtr GetModuleHandleW(string? name);
    public static uint Rgb(uint argb)=>((argb&0xFF)<<16)|(argb&0xFF00)|((argb>>16)&0xFF); // 0xAARRGGBB -> COLORREF
    public static IntPtr Cursor(int id)=>LoadCursorW(IntPtr.Zero,(IntPtr)id);
    public static int Lo(IntPtr v)=>(short)((long)v&0xFFFF);
    public static int Hi(IntPtr v)=>(short)(((long)v>>16)&0xFFFF);
    public static bool Ask(string text)=>MessageBoxW(Ui.Hwnd,text,"Desk Space",0x10024)==6;   // YESNO | ICONQUESTION
    public static void Info(string text)=>MessageBoxW(Ui.Hwnd,text,"Desk Space",0x10040);       // OK | ICONINFORMATION
    public static void Warn(string text,string title="Desk Space")=>MessageBoxW(IntPtr.Zero,text,title,0x30);
    public static uint DpiAt(POINT p)
    {
        var m=MonitorFromPoint(p,2);
        return m!=IntPtr.Zero&&GetDpiForMonitor(m,0,out uint x,out _)>=0&&x is >=48 and <=768?x:96;
    }
}

// Base class for every window. One static window procedure routes messages to the owning instance.
internal abstract unsafe class NativeWindow : IDisposable
{
    private static readonly Dictionary<IntPtr,NativeWindow> Map=new();
    private static readonly HashSet<string> Classes=new();
    private static NativeWindow? pending;
    public IntPtr Handle{get;private set;}
    protected abstract IntPtr OnMessage(uint message,IntPtr wParam,IntPtr lParam);
    protected IntPtr Default(uint m,IntPtr w,IntPtr l)=>Win.DefWindowProcW(Handle,m,w,l);
    protected void Create(string cls,uint classStyle,IntPtr bg,uint style,uint ex,string? title,int x,int y,int w,int h,IntPtr parent=default)
    {
        var inst=Win.GetModuleHandleW(null);
        if(Classes.Add(cls))
        {
            var c=new Win.WNDCLASSEX{cbSize=(uint)sizeof(Win.WNDCLASSEX),style=classStyle,lpfnWndProc=(IntPtr)(delegate* unmanaged<IntPtr,uint,IntPtr,IntPtr,IntPtr>)&Thunk,
                hInstance=inst,hCursor=Win.Cursor(32512),hbrBackground=bg,lpszClassName=Marshal.StringToHGlobalUni(cls)};
            StartupProfile.Detail(cls,"RegisterClassExW",true);
            if(Win.RegisterClassExW(ref c)==0)throw new InvalidOperationException("RegisterClass "+cls);
            StartupProfile.Detail(cls,"RegisterClassExW",false);
        }
        pending=this;
        try
        {
            StartupProfile.Detail(cls,"CreateWindowExW",true,w,h);
            Handle=Win.CreateWindowExW(ex,cls,title,style,x,y,w,h,parent,IntPtr.Zero,inst,IntPtr.Zero);
            StartupProfile.Detail(cls,"CreateWindowExW",false,w,h);
        }
        finally{pending=null;}
        if(Handle==IntPtr.Zero)throw new InvalidOperationException("CreateWindow "+cls);
        Map[Handle]=this;
    }
    [UnmanagedCallersOnly]
    private static IntPtr Thunk(IntPtr h,uint m,IntPtr w,IntPtr l)
    {
        try
        {
            if(!Map.TryGetValue(h,out var win))
            {
                if(pending==null)return Win.DefWindowProcW(h,m,w,l);
                win=pending;win.Handle=h;Map[h]=win;
            }
            var result=win.OnMessage(m,w,l);
            if(m==Win.WM_NCDESTROY){Map.Remove(h);win.Handle=IntPtr.Zero;}
            return result;
        }
        catch(Exception ex){try{Ui.Fault(ex);}catch{}return Win.DefWindowProcW(h,m,w,l);}
    }
    public virtual void Dispose(){var h=Handle;if(h!=IntPtr.Zero&&Map.ContainsKey(h))Win.DestroyWindow(h);}
}

// The message pump, one hidden top-level window (timers, posted work, broadcasts, raw input, tray, menu owner)
// and the small services built on it.
internal sealed class Ui : NativeWindow
{
    private static Ui? instance;
    private static readonly object Gate=new();
    private static readonly Queue<Action> Queue=new();
    private static readonly List<Func<uint,IntPtr,IntPtr,IntPtr?>> Hooks=new();
    internal static readonly Dictionary<nuint,UiTimer> Timers=new();
    public static IntPtr Hwnd=>instance!=null?instance.Handle:IntPtr.Zero;
    public static Action<Exception>? Unhandled;
    // Lets one window see keystrokes before they are dispatched (used by the rename box for Enter/Esc).
    public static Func<Win.MSG,bool>? KeyFilter;
    public static void Init(){if(instance!=null)return;instance=new Ui();instance.Create("DeskSpaceMessage",0,IntPtr.Zero,Win.WS_POPUP,Win.WS_EX_TOOLWINDOW,"Desk Space",0,0,0,0);}
    public static void AddHook(Func<uint,IntPtr,IntPtr,IntPtr?> hook)=>Hooks.Add(hook);
    public static void RemoveHook(Func<uint,IntPtr,IntPtr,IntPtr?> hook)=>Hooks.Remove(hook);
    // Safe from any thread.
    public static void Post(Action action){lock(Gate)Queue.Enqueue(action);if(Hwnd!=IntPtr.Zero)Win.PostMessageW(Hwnd,Win.WM_APP,IntPtr.Zero,IntPtr.Zero);}
    public static void Quit(int code=0)=>Win.PostQuitMessage(code);
    public static void Fault(Exception ex){Native.Log("Unhandled UI exception",ex);if(Unhandled!=null)Unhandled(ex);else Quit(1);}
    public static int Run()
    {
        while(Win.GetMessageW(out var m,IntPtr.Zero,0,0)>0)
        {
            if(KeyFilter!=null&&(m.message==Win.WM_KEYDOWN)&&KeyFilter(m))continue;
            Win.TranslateMessage(ref m);Win.DispatchMessageW(ref m);
        }
        return 0;
    }
    protected override IntPtr OnMessage(uint m,IntPtr w,IntPtr l)
    {
        for(int i=0;i<Hooks.Count;i++){var r=Hooks[i](m,w,l);if(r.HasValue)return r.Value;}
        switch(m)
        {
            case Win.WM_TIMER:
                if(Timers.TryGetValue((nuint)(long)w,out var t))t.Fire();
                return IntPtr.Zero;
            case Win.WM_APP:
                for(;;)
                {
                    Action? a;lock(Gate){a=Queue.Count>0?Queue.Dequeue():null;}
                    if(a==null)break;
                    try{a();}catch(Exception ex){Fault(ex);}
                }
                return IntPtr.Zero;
        }
        return Default(m,w,l);
    }
}

// Same shape as the WPF DispatcherTimer it replaces.
internal sealed class UiTimer
{
    private static nuint next=1;
    private readonly nuint id=next++;
    public TimeSpan Interval{get;set;}
    public bool IsEnabled{get;private set;}
    public event EventHandler? Tick;
    public void Start()
    {
        Ui.Timers[id]=this;IsEnabled=true;
        Win.SetTimer(Ui.Hwnd,id,(uint)Math.Max(10,(int)Interval.TotalMilliseconds),IntPtr.Zero);
    }
    public void Stop(){if(!IsEnabled)return;IsEnabled=false;Win.KillTimer(Ui.Hwnd,id);Ui.Timers.Remove(id);}
    internal void Fire(){if(IsEnabled)Tick?.Invoke(this,EventArgs.Empty);}
}
