using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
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
    // enumerating every top-level window on each desktop check. Revalidated on every call.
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
    internal readonly record struct DecorationLayer(IntPtr Parent,IntPtr After);
    [DllImport("user32.dll")] private static extern IntPtr GetWindowDpiAwarenessContext(IntPtr window);
    [DllImport("user32.dll")] private static extern IntPtr GetThreadDpiAwarenessContext();
    [DllImport("user32.dll")] private static extern bool AreDpiAwarenessContextsEqual(IntPtr first,IntPtr second);

    internal static DecorationLayer FindDecorationLayer(IntPtr desktopView)
    {
        if(desktopView==IntPtr.Zero||!IsWindow(desktopView))return default;
        var icons=GetAncestor(desktopView,1); // GA_PARENT: SHELLDLL_DefView
        var root=GetAncestor(desktopView,2); // GA_ROOT
        if(icons==IntPtr.Zero||root==IntPtr.Zero||GetAncestor(icons,1)!=root)return default;

        const int Layered=0x80000,NoRedirectionBitmap=0x200000,Topmost=8;
        int rootStyle=GetWindowLong(root,-20);
        if((rootStyle&NoRedirectionBitmap)!=0&&(GetWindowLong(icons,-20)&Layered)!=0)
        {
            // Raised desktop: the wallpaper WorkerW and the layered icon view are siblings.
            // Create our child in the matching DPI context. Do not reparent a running HWND.
            var wallpaper=FindWindowEx(root,icons,"WorkerW",null);
            if(wallpaper!=IntPtr.Zero&&IsWindowVisible(wallpaper)&&Owner(wallpaper)==Owner(root)
                &&AreDpiAwarenessContextsEqual(GetWindowDpiAwarenessContext(root),GetThreadDpiAwarenessContext()))
                return new(root,icons);
        }
        else if((rootStyle&Topmost)==0)
        {
            // Classic desktop: only use the gap if Explorer already exposes a visible
            // wallpaper window below the icon root. Never ask Explorer to spawn one.
            var wallpaper=FindWindowEx(IntPtr.Zero,root,"WorkerW",null);
            if(wallpaper!=IntPtr.Zero&&IsWindowVisible(wallpaper)&&Owner(wallpaper)==Owner(root)
                &&FindWindowEx(wallpaper,IntPtr.Zero,"SHELLDLL_DefView",null)==IntPtr.Zero)
                return new(IntPtr.Zero,root);
        }
        return default;
    }

    public static void SendToBack(IntPtr handle,IntPtr desktopView)
    {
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
    internal sealed class DesktopEvents : IDisposable
    {
        private readonly WinEventProc callback;
        private IntPtr hook;
        public DesktopEvents(IntPtr view,Action changed)
        {
            callback=(_,_,hwnd,objectId,childId,_,_)=>{if(hwnd==view&&objectId==0&&childId==0){try{changed();}catch{}}};
            // Only observe the desktop window's own lifetime/visibility, not its icon children.
            hook=SetWinEventHook(0x8001,0x8003,IntPtr.Zero,callback,Owner(view),ThreadOf(view),0);
        }
        public void Dispose(){if(hook!=IntPtr.Zero)UnhookWinEvent(hook);hook=IntPtr.Zero;GC.KeepAlive(callback);}
    }
    internal static bool AnyMouseDown=>LeftDown||RightDown||(GetAsyncKeyState(4)&0x8000)!=0||(GetAsyncKeyState(5)&0x8000)!=0||(GetAsyncKeyState(6)&0x8000)!=0;
    internal static bool LeftDown=>(GetAsyncKeyState(1)&0x8000)!=0;
    internal static bool RightDown=>(GetAsyncKeyState(2)&0x8000)!=0;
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
