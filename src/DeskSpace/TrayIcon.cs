using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Windows.Interop;
namespace DeskSpace;

// Minimal notification-area icon with a native popup menu. This replaces System.Windows.Forms.NotifyIcon,
// so the app no longer loads (or ships) WinForms and GDI+ just to show a tray icon.
internal sealed class TrayIcon : IDisposable
{
    private const int CallbackMessage=0x0401; // WM_USER+1
    private const int WmContextMenu=0x007B,WmLButtonDblClk=0x0203,NinKeySelect=0x0401;
    private const uint NimAdd=0,NimDelete=2,NimSetVersion=4;
    private const uint NifMessage=1,NifIcon=2,NifTip=4;
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]
    private struct NotifyIconData
    {
        public uint Size;public IntPtr Window;public uint Id;public uint Flags;public uint CallbackMessage;public IntPtr Icon;
        [MarshalAs(UnmanagedType.ByValTStr,SizeConst=128)] public string Tip;
        public uint State,StateMask;
        [MarshalAs(UnmanagedType.ByValTStr,SizeConst=256)] public string Info;
        public uint Version;
        [MarshalAs(UnmanagedType.ByValTStr,SizeConst=64)] public string InfoTitle;
        public uint InfoFlags;public Guid Item;public IntPtr BalloonIcon;
    }
    [DllImport("shell32.dll",CharSet=CharSet.Unicode)] private static extern bool Shell_NotifyIconW(uint message,ref NotifyIconData data);
    [DllImport("user32.dll")] private static extern IntPtr CreatePopupMenu();
    [DllImport("user32.dll")] private static extern bool DestroyMenu(IntPtr menu);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] private static extern bool AppendMenuW(IntPtr menu,uint flags,UIntPtr id,string? text);
    [DllImport("user32.dll")] private static extern uint TrackPopupMenuEx(IntPtr menu,uint flags,int x,int y,IntPtr window,IntPtr parameters);
    [DllImport("user32.dll")] private static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] private static extern bool PostMessage(IntPtr window,uint message,IntPtr wParam,IntPtr lParam);
    [DllImport("user32.dll")] private static extern IntPtr CreateIconFromResourceEx(byte[] bits,uint size,bool icon,uint version,int width,int height,uint flags);

    private readonly HwndSource source;
    private readonly Func<IReadOnlyList<(string Text,Action? Action)>> menu;
    private readonly Action activate;
    private readonly string tip;
    private readonly uint taskbarCreated=Native.RegisterWindowMessage("TaskbarCreated");
    private IntPtr icon;
    private bool visible,disposed;
    // Raised (on the UI thread) for system changes that can affect the desktop: display/work-area changes (false)
    // and an Explorer restart (true). This lets the app react to events instead of polling on a timer.
    public event Action<bool>? EnvironmentChanged;

    public TrayIcon(string iconResource,string tip,Func<IReadOnlyList<(string Text,Action? Action)>> menu,Action activate)
    {
        this.tip=tip.Length>127?tip[..127]:tip;this.menu=menu;this.activate=activate;
        icon=LoadIcon(iconResource,Native.SmallIconSize());
        // A hidden, never-shown top-level window. It must not be message-only (HWND_MESSAGE): those windows
        // do not receive the broadcast "TaskbarCreated" message needed to restore the icon after Explorer restarts.
        source=new HwndSource(new HwndSourceParameters("DeskSpaceTray"){WindowStyle=0,Width=0,Height=0});
        source.AddHook(WndProc);
    }
    public void Show(){if(disposed)return;visible=true;Add();}
    public void Hide()
    {
        if(!visible)return;visible=false;
        var data=Data();Shell_NotifyIconW(NimDelete,ref data);
    }
    private NotifyIconData Data()=>new(){Size=(uint)Marshal.SizeOf<NotifyIconData>(),Window=source.Handle,Id=1,Flags=NifMessage|NifIcon|NifTip,
        CallbackMessage=CallbackMessage,Icon=icon,Tip=tip,Info="",InfoTitle="",Version=4};
    private void Add()
    {
        var data=Data();
        if(Shell_NotifyIconW(NimAdd,ref data)){data.Version=4;Shell_NotifyIconW(NimSetVersion,ref data);}
    }
    private IntPtr WndProc(IntPtr hwnd,int message,IntPtr wParam,IntPtr lParam,ref bool handled)
    {
        if(message==CallbackMessage)
        {
            handled=true;
            int ev=(int)((long)lParam&0xFFFF);
            if(ev==WmLButtonDblClk||ev==NinKeySelect)activate();
            else if(ev==WmContextMenu)ShowMenu((short)((long)wParam&0xFFFF),(short)(((long)wParam>>16)&0xFFFF));
        }
        else if(taskbarCreated!=0&&message==(int)taskbarCreated)
        {
            if(visible)Add(); // Explorer restarted: the shell forgot our icon
            EnvironmentChanged?.Invoke(true);
        }
        else if(message==0x007E)EnvironmentChanged?.Invoke(false); // WM_DISPLAYCHANGE
        else if(message==0x001A&&wParam!=IntPtr.Zero)EnvironmentChanged?.Invoke(false); // WM_SETTINGCHANGE for a system-parameter change (work area, metrics, DPI), not theme/environment broadcasts
        return IntPtr.Zero;
    }
    private void ShowMenu(int x,int y)
    {
        var items=menu();var handle=CreatePopupMenu();
        if(handle==IntPtr.Zero)return;
        Action? chosen=null;
        try
        {
            for(int i=0;i<items.Count;i++)
            {
                if(items[i].Text=="-")AppendMenuW(handle,0x800,UIntPtr.Zero,null); // MF_SEPARATOR
                else AppendMenuW(handle,items[i].Action==null?0x3u:0x0u,(UIntPtr)(uint)(i+1),items[i].Text); // MF_STRING (| disabled/grayed)
            }
            // Required so the menu closes when the user clicks elsewhere.
            SetForegroundWindow(source.Handle);
            uint command=TrackPopupMenuEx(handle,0x0100|0x0002|0x0020,x,y,source.Handle,IntPtr.Zero); // RETURNCMD|RIGHTBUTTON|BOTTOMALIGN
            PostMessage(source.Handle,0,IntPtr.Zero,IntPtr.Zero);
            if(command>0&&command<=items.Count)chosen=items[(int)command-1].Action;
        }
        finally{DestroyMenu(handle);}
        chosen?.Invoke();
    }
    // Build an HICON from the embedded .ico without System.Drawing: pick the best-fitting image and let Windows decode it.
    private static IntPtr LoadIcon(string resource,int size)
    {
        using var stream=typeof(TrayIcon).Assembly.GetManifestResourceStream(resource);
        if(stream==null)return IntPtr.Zero;
        var data=new byte[stream.Length];stream.ReadExactly(data);
        if(data.Length<6||BitConverter.ToUInt16(data,2)!=1)return IntPtr.Zero;
        int count=BitConverter.ToUInt16(data,4),best=-1,bestWidth=0,bestOffset=0,bestBytes=0;
        for(int i=0;i<count;i++)
        {
            int entry=6+i*16;if(entry+16>data.Length)break;
            int width=data[entry]==0?256:data[entry],bytes=BitConverter.ToInt32(data,entry+8),offset=BitConverter.ToInt32(data,entry+12);
            if(bytes<=0||offset<0||(long)offset+bytes>data.Length)continue;
            // Prefer the smallest image at least as large as requested; otherwise the largest available.
            bool better=best<0||(bestWidth<size?width>bestWidth:width>=size&&width<bestWidth);
            if(better){best=i;bestWidth=width;bestOffset=offset;bestBytes=bytes;}
        }
        if(best<0)return IntPtr.Zero;
        return CreateIconFromResourceEx(data.AsSpan(bestOffset,bestBytes).ToArray(),(uint)bestBytes,true,0x00030000,size,size,0);
    }
    public void Dispose()
    {
        if(disposed)return;
        Hide();disposed=true;
        source.RemoveHook(WndProc);source.Dispose();
        if(icon!=IntPtr.Zero){Native.DestroyIcon(icon);icon=IntPtr.Zero;}
    }
}
