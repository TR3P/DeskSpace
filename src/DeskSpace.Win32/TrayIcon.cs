using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Threading.Tasks;
namespace DeskSpace;

// Minimal notification-area icon with a native popup menu. This replaces System.Windows.Forms.NotifyIcon,
// so the app no longer loads (or ships) WinForms and GDI+ just to show a tray icon.
internal sealed class TrayIcon : IDisposable
{
    private const int CallbackMessage=0x0401; // WM_USER+1
    private const int WmContextMenu=0x007B,WmLButtonDblClk=0x0203,NinKeySelect=0x0401;
    private const uint NimAdd=0,NimModify=1,NimDelete=2,NimSetVersion=4;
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

    private readonly Func<uint,IntPtr,IntPtr,IntPtr?> hook;
    internal sealed record Item(string Text,Action? Action=null,bool Checked=false);
    private readonly Func<IReadOnlyList<Item>> menu;
    public bool MenuOpen{get;private set;}
    private readonly string tip;
    private readonly uint taskbarCreated=Native.RegisterWindowMessage("TaskbarCreated");
    private IntPtr icon;
    private bool visible,disposed,registrationPending,workerActive;
    private readonly object registrationGate=new();
    private readonly UiTimer retry=new();
    private int generation,failures;
    // Raised (on the UI thread) for system changes that can affect the desktop: display/work-area changes (false)
    // and an Explorer restart (true). This lets the app react to events instead of polling on a timer.
    public event Action<bool>? EnvironmentChanged;

    public TrayIcon(string iconResource,string tip,Func<IReadOnlyList<Item>> menu)
    {
        this.tip=tip.Length>127?tip[..127]:tip;this.menu=menu;
        icon=LoadIcon(iconResource,Native.SmallIconSize());
        // The shared hidden top-level window (not message-only, so it receives the broadcast "TaskbarCreated"
        // message needed to restore the icon after Explorer restarts).
        hook=WndProc;Ui.AddHook(hook);
        retry.Tick+=(_,_)=>{retry.Stop();BeginAdd();};
    }
    public void Show()
    {
        if(disposed||visible)return;
        visible=true;BeginAdd();
    }
    private NotifyIconData Data()=>new(){Size=(uint)Marshal.SizeOf<NotifyIconData>(),Window=Ui.Hwnd,Id=1,Flags=NifMessage|NifIcon|NifTip,
        CallbackMessage=CallbackMessage,Icon=icon,Tip=tip,Info="",InfoTitle="",Version=4};
    private void BeginAdd()
    {
        if(disposed||!visible||registrationPending)return;
        retry.Stop();registrationPending=true;
        int attempt=generation;
        var data=Data();
        lock(registrationGate)workerActive=true;
        // Explorer can be busy at logon. Only shell registration runs on the worker;
        // the notification callback HWND, menu and retry timer stay on the UI thread.
        _=Task.Run(()=>Register(data,attempt));
    }
    private void Register(NotifyIconData data,int attempt)
    {
        bool success=false;
        try
        {
            // MODIFY also covers an icon already present after a partial registration
            // or TaskbarCreated broadcast that did not actually remove it.
            if(Shell_NotifyIconW(NimAdd,ref data)||Shell_NotifyIconW(NimModify,ref data))
            {
                data.Version=4;
                success=Shell_NotifyIconW(NimSetVersion,ref data);
            }
        }
        catch(Exception ex){Native.Log("Tray registration",ex);}
        bool cleanup;
        lock(registrationGate)
        {
            workerActive=false;
            cleanup=disposed;
        }
        if(cleanup){RemoveIcon(data);return;}
        Ui.Post(()=>RegistrationComplete(attempt,success));
    }
    private void RegistrationComplete(int attempt,bool success)
    {
        if(disposed)return;
        registrationPending=false;
        if(attempt!=generation){BeginAdd();return;}
        if(success){failures=0;return;}
        // Back off while Explorer is busy; stop retrying once registration succeeds.
        int delay=failures switch{0=>250,1=>500,2=>1000,3=>2000,_=>5000};
        if(failures<4)failures++;
        retry.Interval=TimeSpan.FromMilliseconds(delay);retry.Start();
    }
    private static void RemoveIcon(NotifyIconData data)
    {
        try{Shell_NotifyIconW(NimDelete,ref data);}
        finally{if(data.Icon!=IntPtr.Zero)Native.DestroyIcon(data.Icon);}
    }
    private IntPtr? WndProc(uint msg,IntPtr wParam,IntPtr lParam)
    {
        int message=(int)msg;
        if(message==CallbackMessage)
        {
            int ev=(int)((long)lParam&0xFFFF);
            if(ev==WmLButtonDblClk||ev==NinKeySelect||ev==WmContextMenu)ShowMenu((short)((long)wParam&0xFFFF),(short)(((long)wParam>>16)&0xFFFF));
            return IntPtr.Zero;
        }
        else if(taskbarCreated!=0&&message==(int)taskbarCreated)
        {
            EnvironmentChanged?.Invoke(true);
            // Invalidate any in-flight result; do not overlap registration calls.
            generation++;failures=0;retry.Stop();
            if(visible)BeginAdd();
        }
        else if(message==0x007E)EnvironmentChanged?.Invoke(false); // WM_DISPLAYCHANGE
        else if(message==0x001A&&wParam!=IntPtr.Zero)EnvironmentChanged?.Invoke(false); // WM_SETTINGCHANGE for a system-parameter change (work area, metrics, DPI), not theme/environment broadcasts
        return null;
    }
    public void OpenMenu()
    {
        var p=Native.CursorPosition();ShowMenu(p.X,p.Y);
    }
    private void ShowMenu(int x,int y)
    {
        if(disposed||MenuOpen)return;
        var items=menu();var handle=CreatePopupMenu();
        if(handle==IntPtr.Zero)return;
        var commands=new Dictionary<uint,Action>();
        uint next=1;
        void AddItems()
        {
            foreach(var item in items)
            {
                if(item.Text=="-"){AppendMenuW(handle,0x800,UIntPtr.Zero,null);continue;}
                uint id=next++;
                if(item.Action!=null)commands[id]=item.Action;
                AppendMenuW(handle,(item.Action==null?0x3u:0u)|(item.Checked?0x8u:0u),(UIntPtr)id,item.Text);
            }
        }
        Action? chosen=null;
        MenuOpen=true;
        try
        {
            AddItems();
            SetForegroundWindow(Ui.Hwnd);
            uint command=TrackPopupMenuEx(handle,0x0100|0x0002|0x0020,x,y,Ui.Hwnd,IntPtr.Zero);
            PostMessage(Ui.Hwnd,0,IntPtr.Zero,IntPtr.Zero);
            commands.TryGetValue(command,out chosen);
        }
        finally{MenuOpen=false;DestroyMenu(handle);}
        if(!disposed&&chosen!=null)Ui.Post(()=>{if(!disposed)chosen();});
    }
    // Build an HICON from the embedded .ico without System.Drawing: pick the best-fitting image and let Windows decode it.
    internal static IntPtr LoadIcon(string resource,int size)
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
        var data=Data();
        bool cleanup;
        lock(registrationGate)
        {
            disposed=true;
            // A worker already using the HICON must finish before it is destroyed.
            cleanup=!workerActive;
        }
        visible=false;retry.Stop();Ui.RemoveHook(hook);
        if(cleanup)RemoveIcon(data);
        icon=IntPtr.Zero;
    }
}
