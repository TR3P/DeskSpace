using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows;
using System.Windows.Interop;
namespace DeskSpace;

internal static class Native
{
    private delegate bool EnumProc(IntPtr hwnd, IntPtr state);
    [DllImport("user32.dll")] private static extern bool EnumWindows(EnumProc callback, IntPtr state);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] private static extern IntPtr FindWindowEx(IntPtr parent,IntPtr after,string cls,string? title);
    [DllImport("user32.dll")] internal static extern bool IsWindow(IntPtr hwnd);
    [DllImport("user32.dll")] internal static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd,out uint process);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] private static extern int GetClassName(IntPtr hwnd,StringBuilder text,int size);
    [DllImport("user32.dll")] private static extern bool SetWindowPos(IntPtr hwnd,IntPtr after,int x,int y,int w,int h,uint flags);
    [DllImport("user32.dll")] internal static extern bool DestroyIcon(IntPtr icon);
    [DllImport("user32.dll")] private static extern IntPtr GetShellWindow();
    [DllImport("user32.dll")] private static extern IntPtr GetAncestor(IntPtr hwnd,uint flags);
    [DllImport("user32.dll")] private static extern IntPtr GetWindow(IntPtr hwnd,uint cmd);
    [DllImport("user32.dll",EntryPoint="GetWindowLongW")] private static extern int GetWindowLong(IntPtr hwnd,int index);
    [DllImport("user32.dll",EntryPoint="SetWindowLongW")] private static extern int SetWindowLong(IntPtr hwnd,int index,int value);
    [DllImport("user32.dll")] private static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] private static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] private static extern int GetWindowTextLength(IntPtr hwnd);
    [DllImport("dwmapi.dll")] private static extern int DwmGetWindowAttribute(IntPtr hwnd,int attribute,out int value,int size);
    private static bool IsOrdinaryWindow(IntPtr hwnd,IntPtr desktopRoot,IntPtr front)
    {
        if(hwnd==desktopRoot||!IsWindowVisible(hwnd)||IsIconic(hwnd))return false;
        int style=GetWindowLong(hwnd,-20);
        if((style&8)!=0)return false; // topmost windows are in a different z-order band
        if(DwmGetWindowAttribute(hwnd,14,out int cloaked,4)==0&&cloaked!=0)return false;
        var cls=new StringBuilder(128);GetClassName(hwnd,cls,cls.Capacity);
        if(cls.ToString() is "Progman" or "WorkerW" or "Shell_TrayWnd" or "Shell_SecondaryTrayWnd")return false;
        // In particular do not cover an unfocused Explorer/application window just because
        // it is not the foreground HWND. Include foreground dialogs even if they are tool windows.
        return hwnd==front||((style&(0x80|0x08000000))==0&&GetWindowTextLength(hwnd)>0);
    }
    private delegate void WinEventProc(IntPtr hook,uint ev,IntPtr hwnd,int objectId,int childId,uint thread,uint time);
    [DllImport("user32.dll")] private static extern IntPtr SetWinEventHook(uint first,uint last,IntPtr module,WinEventProc callback,uint process,uint thread,uint flags);
    [DllImport("user32.dll")] private static extern bool UnhookWinEvent(IntPtr hook);
    [DllImport("user32.dll")] private static extern bool ShowWindow(IntPtr hwnd,int command);
    internal static void PlaceMenuHost(IntPtr hwnd,int x,int y)
    {SetWindowPos(hwnd,IntPtr.Zero,x,y,1,1,0x0010|0x0004);ShowWindow(hwnd,8);}
    internal static void HideMenuHost(IntPtr hwnd)=>ShowWindow(hwnd,0);
    public static void MakeNonActivating(IntPtr handle,bool clickThrough=false)
    {
        // WS_EX_NOACTIVATE: a desktop mouse interaction must not steal foreground focus.
        SetWindowLong(handle,-20,GetWindowLong(handle,-20)|0x08000000|0x80|(clickThrough?0x20:0));
    }
    internal sealed class ForegroundMonitor : IDisposable
    {
        private readonly WinEventProc callback;
        private IntPtr hook;
        public ForegroundMonitor(Action onForeground)
        {
            callback=(_,_,_,_,_,_,_)=>{try{onForeground();}catch{}};
            hook=SetWinEventHook(3,3,IntPtr.Zero,callback,0,0,0);
        }
        public void Dispose(){if(hook!=IntPtr.Zero){UnhookWinEvent(hook);hook=IntPtr.Zero;}GC.KeepAlive(callback);}
    }
    // The desktop list view keeps its HWND until Explorer restarts, so remember it instead of
    // enumerating every top-level window on each Shell read. Revalidated on every call.
    private static IntPtr cachedView;
    public static IntPtr DesktopView()
    {
        var shell=GetShellWindow();
        if (shell==IntPtr.Zero) {cachedView=IntPtr.Zero;return IntPtr.Zero;}
        uint explorer=Owner(shell);
        if(cachedView!=IntPtr.Zero)
        {
            if(IsWindow(cachedView)&&Owner(cachedView)==explorer)
            {
                var cls=new StringBuilder(32);GetClassName(cachedView,cls,cls.Capacity);
                if(cls.ToString()=="SysListView32")return cachedView;
            }
            cachedView=IntPtr.Zero;
        }
        IntPtr result=IntPtr.Zero;
        EnumWindows((hwnd,_)=>{
            if(Owner(hwnd)!=explorer) return true;
            var def=FindWindowEx(hwnd,IntPtr.Zero,"SHELLDLL_DefView",null);
            if(def==IntPtr.Zero) return true;
            var list=FindWindowEx(def,IntPtr.Zero,"SysListView32",null);
            if(list==IntPtr.Zero) return true;
            result=list; return false;
        },IntPtr.Zero);
        cachedView=result;
        return result;
    }
    public static uint Owner(IntPtr hwnd) { GetWindowThreadProcessId(hwnd,out uint p); return p; }
    public static uint ThreadOf(IntPtr hwnd)=>GetWindowThreadProcessId(hwnd,out _);
    public static bool IsSameDesktop(IntPtr hwnd,uint owner)
    {
        if(hwnd==IntPtr.Zero || !IsWindow(hwnd) || Owner(hwnd)!=owner) return false;
        var cls=new StringBuilder(128); GetClassName(hwnd,cls,cls.Capacity);
        return cls.ToString()=="SysListView32" && DesktopView()==hwnd;
    }
    public static void SendToBack(Window w,IntPtr desktopView)
    {
        var handle=new WindowInteropHelper(w).Handle;
        if(handle==IntPtr.Zero)return;
        // Keep the surface below normal windows. Reposition without changing foreground focus.
        // Explorer root placement is not a stable public extension contract, so a separate
        // foreground guard also explicitly prevents covering the foreground application.
        IntPtr view=desktopView;
        IntPtr root=view==IntPtr.Zero?IntPtr.Zero:GetAncestor(view,2);
        IntPtr above=root==IntPtr.Zero?IntPtr.Zero:GetWindow(root,3);
        const uint NoActivate=0x0001|0x0002|0x0010|0x0200;
        if(root!=IntPtr.Zero && above!=handle)
        {
            if(above==IntPtr.Zero || (GetWindowLong(above,-20)&8)!=0)
                above=new IntPtr(-2);
            SetWindowPos(handle,above,0,0,0,0,NoActivate);
        }
        else if(root==IntPtr.Zero)SetWindowPos(handle,new IntPtr(1),0,0,0,0,NoActivate);
        IntPtr front=GetForegroundWindow();
        // Look below this desktop surface for ordinary app windows (foreground or not).
        // Anchor below the lowest such window. Bound traversal in case windows change mid-scan.
        IntPtr lowest=IntPtr.Zero;
        var visited=new System.Collections.Generic.HashSet<IntPtr>();
        for(IntPtr cursor=GetWindow(handle,2);cursor!=IntPtr.Zero&&visited.Count<2048&&visited.Add(cursor);cursor=GetWindow(cursor,2))
            if(IsOrdinaryWindow(cursor,root,front))lowest=cursor;
        if(lowest!=IntPtr.Zero)SetWindowPos(handle,lowest,0,0,0,0,NoActivate);
    }

    [StructLayout(LayoutKind.Sequential)] private struct CursorPoint{public int X,Y;}
    [DllImport("user32.dll")] private static extern bool GetCursorPos(out CursorPoint p);
    [DllImport("user32.dll")] private static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] internal static extern uint RegisterWindowMessage(string name);
    [DllImport("user32.dll")] private static extern short GetAsyncKeyState(int key);
    [StructLayout(LayoutKind.Sequential)]private struct LastInput{public uint Size,Time;}
    [DllImport("user32.dll")]private static extern bool GetLastInputInfo(ref LastInput info);
    internal static uint InputStamp(){var info=new LastInput{Size=(uint)Marshal.SizeOf<LastInput>()};return GetLastInputInfo(ref info)?info.Time:0;}
    internal sealed class DesktopEvents : IDisposable
    {
        private readonly WinEventProc callback;
        private IntPtr hook;
        public DesktopEvents(IntPtr view,Action changed)
        {
            callback=(_,_,hwnd,_,_,_,_)=>{if(hwnd==view){try{changed();}catch{}}};
            // Restrict to the thread that owns the desktop list view. Filtering by process alone delivered every
            // create/show/hide/location event from the taskbar, tray and flyouts to this process just to discard it.
            hook=SetWinEventHook(0x8000,0x800B,IntPtr.Zero,callback,Owner(view),ThreadOf(view),0);
        }
        public void Dispose(){if(hook!=IntPtr.Zero)UnhookWinEvent(hook);hook=IntPtr.Zero;GC.KeepAlive(callback);}
    }
    // Only installed for the lifespan of an open Space menu. Observe button-down
    // messages, never capture, suppress, log, or replay the user's input.
    [UnmanagedFunctionPointer(CallingConvention.Winapi)]
    private delegate IntPtr MouseHookProc(int code,IntPtr message,IntPtr data);
    [DllImport("user32.dll",SetLastError=true)]
    private static extern IntPtr SetWindowsHookExW(int id,MouseHookProc callback,IntPtr module,uint thread);
    [DllImport("user32.dll")] private static extern IntPtr CallNextHookEx(IntPtr hook,int code,IntPtr message,IntPtr data);
    [DllImport("user32.dll")] private static extern bool UnhookWindowsHookEx(IntPtr hook);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] private static extern IntPtr GetModuleHandle(string? name);
    internal sealed class MenuMouseMonitor : IDisposable
    {
        private readonly MouseHookProc callback;
        private IntPtr hook;
        public bool Installed=>hook!=IntPtr.Zero;
        public MenuMouseMonitor(Action<System.Drawing.Point> pressed)
        {
            callback=(code,message,data)=>{
                if(code>=0&&DeskSpace.Core.MenuDismissal.IsButtonDown(message.ToInt64()))
                {
                    try{var p=Marshal.PtrToStructure<CursorPoint>(data);pressed(new(p.X,p.Y));}
                    catch(Exception ex){Log("Menu dismissal",ex);}
                }
                return CallNextHookEx(IntPtr.Zero,code,message,data);
            };
            hook=SetWindowsHookExW(14,callback,GetModuleHandle(null),0);
            if(!Installed)Log("Menu mouse monitor unavailable");
        }
        public void Dispose(){if(hook!=IntPtr.Zero){UnhookWindowsHookEx(hook);hook=IntPtr.Zero;}GC.KeepAlive(callback);}
    }
    // Event-driven replacement for polling modifier keys: Windows posts one WM_INPUT per keyboard event
    // (key data is not read or stored; callers only re-check the current modifier state).
    [StructLayout(LayoutKind.Sequential)] private struct RawInputDevice{public ushort UsagePage,Usage;public uint Flags;public IntPtr Target;}
    [DllImport("user32.dll")] private static extern bool RegisterRawInputDevices(RawInputDevice[] devices,uint count,uint size);
    internal sealed class KeyboardSink : IDisposable
    {
        private readonly System.Windows.Interop.HwndSource source;
        private readonly Action changed;
        public bool Installed{get;}
        public KeyboardSink(Action changed)
        {
            this.changed=changed;
            // Hidden, never-shown top-level window that only receives WM_INPUT.
            source=new System.Windows.Interop.HwndSource(new System.Windows.Interop.HwndSourceParameters("DeskSpaceKeys"){WindowStyle=0,Width=0,Height=0});
            source.AddHook(WndProc);
            var device=new[]{new RawInputDevice{UsagePage=1,Usage=6,Flags=0x100,Target=source.Handle}}; // keyboard, RIDEV_INPUTSINK
            Installed=RegisterRawInputDevices(device,1,(uint)Marshal.SizeOf<RawInputDevice>());
            if(!Installed)Log("Keyboard event sink unavailable");
        }
        private IntPtr WndProc(IntPtr hwnd,int message,IntPtr wParam,IntPtr lParam,ref bool handled)
        {
            if(message==0x00FF){try{changed();}catch{}} // WM_INPUT; left unhandled so DefWindowProc releases the input record
            return IntPtr.Zero;
        }
        public void Dispose()
        {
            if(Installed)RegisterRawInputDevices(new[]{new RawInputDevice{UsagePage=1,Usage=6,Flags=0x1}},1,(uint)Marshal.SizeOf<RawInputDevice>()); // RIDEV_REMOVE
            source.RemoveHook(WndProc);source.Dispose();
        }
    }
    internal static bool EditModifierDown=>(GetAsyncKeyState(0x11)&0x8000)!=0&&(GetAsyncKeyState(0x12)&0x8000)!=0;
    internal static bool AnyMouseDown=>LeftDown||RightDown||(GetAsyncKeyState(4)&0x8000)!=0||(GetAsyncKeyState(5)&0x8000)!=0||(GetAsyncKeyState(6)&0x8000)!=0;
    internal static bool LeftDown=>(GetAsyncKeyState(1)&0x8000)!=0;
    internal static bool RightDown=>(GetAsyncKeyState(2)&0x8000)!=0;
    internal static bool DesktopForeground(IntPtr view)
    {
        if(view==IntPtr.Zero)return false;
        var fg=GetForegroundWindow();return fg==view||fg==GetAncestor(view,2)||fg==GetShellWindow();
    }
    internal static System.Drawing.Point CursorPosition(){GetCursorPos(out var p);return new(p.X,p.Y);}
    internal static int SmallIconSize()=>Math.Max(16,GetSystemMetrics(49));
    [DllImport("kernel32.dll",EntryPoint="K32EmptyWorkingSet")] private static extern bool EmptyWorkingSet(IntPtr process);
    // Called once the app has been idle for a while: compact the managed heap and release cold pages.
    // Pages that are touched again simply fault back in, so this only lowers the idle footprint.
    internal static void TrimMemory()
    {
        try
        {
            System.Runtime.GCSettings.LargeObjectHeapCompactionMode=System.Runtime.GCLargeObjectHeapCompactionMode.CompactOnce;
            GC.Collect(2,GCCollectionMode.Forced,true,true);
            EmptyWorkingSet(System.Diagnostics.Process.GetCurrentProcess().Handle);
        }catch{}
    }
    internal static void Log(string operation,Exception? ex=null)
    {
        try
        {
            var folder=System.IO.Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"DeskSpace","Native");
            System.IO.Directory.CreateDirectory(folder);
            var path=System.IO.Path.Combine(folder,"diagnostics.log");
            if(System.IO.File.Exists(path)&&new System.IO.FileInfo(path).Length>128*1024)System.IO.File.Delete(path);
            System.IO.File.AppendAllText(path,$"{DateTime.Now:O} {operation} {ex?.GetType().Name} {ex?.HResult:X8}"+Environment.NewLine);
        }catch{}
    }
}
