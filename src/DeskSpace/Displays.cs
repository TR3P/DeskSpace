using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Interop;
using DeskSpace.Core;
using Rect=System.Drawing.Rectangle;
namespace DeskSpace;

internal sealed record Display(string Id,string Device,Rect Bounds,Rect Work,uint Dpi,bool Primary)
{
    public double Scale=>Dpi/96.0;
    public double Width=>Work.Width/Scale;
    public double Height=>Work.Height/Scale;
    public Point Local(System.Drawing.Point p)=>new((p.X-Work.Left)/Scale,(p.Y-Work.Top)/Scale);
    public Box Physical(Box b)=>new(Work.Left+b.X*Scale,Work.Top+b.Y*Scale,b.W*Scale,b.H*Scale);
    public Box Local(Box b)=>new((b.X-Work.Left)/Scale,(b.Y-Work.Top)/Scale,b.W/Scale,b.H/Scale);
    public SpaceGrid Grid(ShellBridge.Snapshot snapshot)=>new(snapshot.CellWidth/Scale,snapshot.CellHeight/Scale,24,58);
    public LayoutMonitor Layout(ShellBridge.Snapshot snapshot)=>new(Id,Width,Height,Primary,Grid(snapshot),snapshot.CellWidth/Scale,snapshot.CellHeight/Scale);
}
internal static class Displays
{
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]
    private struct DisplayDevice
    {
        public uint Size;
        [MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)]public string Name;
        [MarshalAs(UnmanagedType.ByValTStr,SizeConst=128)]public string Description;
        public uint Flags;
        [MarshalAs(UnmanagedType.ByValTStr,SizeConst=128)]public string Id;
        [MarshalAs(UnmanagedType.ByValTStr,SizeConst=128)]public string Key;
    }
    [StructLayout(LayoutKind.Sequential)]private struct NativePoint{public int X,Y;}
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]private static extern bool EnumDisplayDevices(string device,uint index,ref DisplayDevice info,uint flags);
    [DllImport("user32.dll")]private static extern IntPtr MonitorFromPoint(NativePoint point,uint flags);
    [DllImport("shcore.dll")]private static extern int GetDpiForMonitor(IntPtr monitor,int type,out uint x,out uint y);
    [StructLayout(LayoutKind.Sequential)]private struct NativeRect{public int Left,Top,Right,Bottom;}
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]
    private struct MonitorInfo
    {
        public uint Size;public NativeRect Monitor,Work;public uint Flags;
        [MarshalAs(UnmanagedType.ByValTStr,SizeConst=32)]public string Device;
    }
    private delegate bool MonitorEnumProc(IntPtr monitor,IntPtr dc,IntPtr rect,IntPtr data);
    [DllImport("user32.dll")]private static extern bool EnumDisplayMonitors(IntPtr dc,IntPtr clip,MonitorEnumProc callback,IntPtr data);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]private static extern bool GetMonitorInfoW(IntPtr monitor,ref MonitorInfo info);
    // Same data System.Windows.Forms.Screen exposed (bounds, working area, device name, primary flag), without loading WinForms.
    private sealed record Screen(Rect Bounds,Rect Work,string DeviceName,bool Primary);
    private static List<Screen> Screens()
    {
        var found=new List<Screen>();
        EnumDisplayMonitors(IntPtr.Zero,IntPtr.Zero,(monitor,_,_,_)=>
        {
            var info=new MonitorInfo{Size=(uint)Marshal.SizeOf<MonitorInfo>()};
            if(GetMonitorInfoW(monitor,ref info))
                found.Add(new(Rect.FromLTRB(info.Monitor.Left,info.Monitor.Top,info.Monitor.Right,info.Monitor.Bottom),
                    Rect.FromLTRB(info.Work.Left,info.Work.Top,info.Work.Right,info.Work.Bottom),info.Device??"",(info.Flags&1)!=0));
            return true;
        },IntPtr.Zero);
        return found;
    }
    [DllImport("user32.dll")]private static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll")]private static extern bool SetWindowPos(IntPtr hwnd,IntPtr after,int x,int y,int w,int h,uint flags);
    private static string MonitorId(string device)
    {
        for(uint i=0;i<32;i++)
        {
            var info=new DisplayDevice{Size=(uint)Marshal.SizeOf<DisplayDevice>()};
            if(!EnumDisplayDevices(device,i,ref info,1))break;
            if((info.Flags&1)!=0&&!string.IsNullOrWhiteSpace(info.Id))return info.Id.ToUpperInvariant();
        }
        return device.ToUpperInvariant();
    }
    public static Display[] Read()
    {
        var ids=new HashSet<string>(StringComparer.Ordinal);
        var list=new List<Display>();
        foreach(var screen in Screens().OrderByDescending(s=>s.Primary).ThenBy(s=>s.DeviceName,StringComparer.Ordinal))
        {
            var bounds=screen.Bounds;var work=screen.Work;
            if(work.Width<=0||work.Height<=0)continue;
            uint dpi=96;
            var h=MonitorFromPoint(new NativePoint{X=bounds.Left+bounds.Width/2,Y=bounds.Top+bounds.Height/2},2);
            // Provisional DPI before an overlay HWND exists; confirm via GetDpiForWindow after placement.
            if(h!=IntPtr.Zero&&GetDpiForMonitor(h,0,out uint x,out _)>=0&&x is >=48 and <=768)dpi=x;
            var id=MonitorId(screen.DeviceName);
            if(!ids.Add(id)){id=screen.DeviceName.ToUpperInvariant();if(!ids.Add(id))continue;}
            list.Add(new(id,screen.DeviceName,bounds,work,dpi,screen.Primary));
        }
        return list.ToArray();
    }
    public static void Place(Window window,Rect bounds)
    {
        var hwnd=new WindowInteropHelper(window).Handle;
        if(hwnd!=IntPtr.Zero&&!SetWindowPos(hwnd,IntPtr.Zero,bounds.X,bounds.Y,bounds.Width,bounds.Height,0x0004|0x0010|0x0200))
            throw new InvalidOperationException("Could not place Desk Space on its monitor.");
    }
    public static uint WindowDpi(Window window,uint fallback)
    {
        uint dpi=GetDpiForWindow(new WindowInteropHelper(window).Handle);return dpi==0?fallback:dpi;
    }
}
