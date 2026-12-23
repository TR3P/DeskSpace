using DeskSpace.Core;
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Threading.Tasks;
namespace DeskSpace;

internal static unsafe class Program
{
    // Shared instance name prevents the old icon-replacement branch and native branch
    // from running at the same time.
    private const string InstanceName=@"Local\DeskSpace_v01";
    private const string ShowEvent=@"Local\DeskSpaceShow_v1";
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode)] private static extern IntPtr LoadLibraryW(string name);
    [DllImport("kernel32.dll")] private static extern IntPtr GetProcAddress(IntPtr module,IntPtr ordinal);
    // Opts this process's menus into the dark theme (uxtheme ordinals 135 SetPreferredAppMode, 136 FlushMenuThemes).
    private static void DarkMenus()
    {
        try
        {
            var ux=LoadLibraryW("uxtheme.dll");if(ux==IntPtr.Zero)return;
            var set=GetProcAddress(ux,(IntPtr)135);if(set==IntPtr.Zero)return;
            ((delegate* unmanaged<int,int>)set)(2); // ForceDark
            var flush=GetProcAddress(ux,(IntPtr)136);if(flush!=IntPtr.Zero)((delegate* unmanaged<void>)flush)();
        }catch{}
    }
    [STAThread]public static int Main(string[] args)
    {
        // Diagnostic mode exercises the production renderer before touching Explorer or settings.
        if(Array.Exists(args,x=>x=="--text-renderer-smoke"))return NativeTextSmoke.Run();
        if(args is ["--desktop-decoration-probe",var report])return DesktopDecorationProbe.Run(report);
        bool atStartup=Array.Exists(args,x=>x=="--startup");
        using var mutex=new Mutex(false,InstanceName);
        bool owns;
        try{owns=mutex.WaitOne(0);}catch(AbandonedMutexException){owns=true;}
        if(!owns)
        {
            if(!atStartup)
            {
                try{using var signal=EventWaitHandle.OpenExisting(ShowEvent);signal.Set();}
                catch{Win.Warn("Exit the running Desk Space version before launching this one.");}
            }
            return 0;
        }
        try
        {
            if(Array.Exists(args,x=>x=="--restore-desktop"||x=="--watchdog"))
            {
                Win.Warn("This native-first version never changes Windows icon visibility. If an older release left icons hidden, use Windows View > Show desktop icons or the previous release's restore script.");return 0;
            }
            using var show=new EventWaitHandle(false,EventResetMode.AutoReset,ShowEvent);
            Controller? controller=null;RegisteredWaitHandle? wait=null;
            try
            {
                Ui.Init();Canvas.Startup();DarkMenus();
                controller=new Controller();
                var c=controller;
                wait=ThreadPool.RegisterWaitForSingleObject(show,(_,_)=>Ui.Post(c.Show),null,Timeout.Infinite,false);
                // Exit rather than interfere with the native desktop after an error.
                Ui.Unhandled=_=>{try{c.Exit();}catch{Ui.Quit(1);}};
                Ui.AddHook((m,w,_)=>{if(m==Win.WM_ENDSESSION&&w!=IntPtr.Zero)c.Dispose();return null;});
                Ui.Post(()=>c.Start(atStartup));
                return Ui.Run();
            }
            catch(Exception ex){Native.Log("Startup",ex);Win.Warn(ex.Message,"Desk Space could not start");return 1;}
            finally{try{wait?.Unregister(null);controller?.Dispose();}finally{NativeText.Shutdown();}}
        }
        finally{mutex.ReleaseMutex();}
    }
}

internal sealed class Controller : IDisposable
{
    private readonly LayoutStore store;
    private readonly Layout layout;
    private readonly TrayIcon tray;
    private readonly Func<uint,IntPtr,IntPtr,IntPtr?> hotkeyHook;
    private readonly bool createHotkey,toggleHotkey;
    private const int CreateKey=1,ToggleKey=2;
    private string statusText="";
    private NativeSession? session;
    private bool exiting,disposed,commandRunning;
    private (bool Enabled,bool HasLegacyEntry)? startupSettings;
    private bool startupBusy,startupChanging;
    public Controller()
    {
        store=new LayoutStore(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"DeskSpace","Native"));
        layout=store.Load();
        hotkeyHook=HotkeyMessage;
        Ui.AddHook(hotkeyHook);
        const uint modifiers=0x4000|0x2|0x1; // MOD_NOREPEAT | MOD_CONTROL | MOD_ALT
        createHotkey=Win.RegisterHotKey(Ui.Hwnd,CreateKey,modifiers,'N');
        if(!createHotkey)Native.Log("Ctrl+Alt+N registration failed: "+Marshal.GetLastWin32Error());
        toggleHotkey=Win.RegisterHotKey(Ui.Hwnd,ToggleKey,modifiers,'H');
        if(!toggleHotkey)Native.Log("Ctrl+Alt+H registration failed: "+Marshal.GetLastWin32Error());
        tray=new TrayIcon("DeskSpace.AppIcon","Desk Space "+typeof(Controller).Assembly.GetName().Version?.ToString(3),TrayItems);
        tray.EnvironmentChanged+=_=>session?.EnvironmentChanged();
    }
    private IReadOnlyList<TrayIcon.Item> TrayItems()
    {
        var startup=StartupEnabled();
        var active=!commandRunning&&session!=null&&!session.Busy;
        var items=new List<TrayIcon.Item>{
            new(createHotkey?"Create Space (Ctrl+Alt+N)":"Create Space (hotkey unavailable)",active?()=>RunCommand(()=>session?.CreateSpace()):null),
            new((session?.SpacesVisible==false?"Show Spaces":"Hide Spaces")+(toggleHotkey?" (Ctrl+Alt+H)":" (hotkey unavailable)"),active?()=>RunCommand(()=>session?.ToggleSpaces()):null),
            new("Clear Spaces",active&&layout.Spaces.Count>0?()=>RunCommand(()=>session?.ClearSpaces()):null),
            new("-"),
            new(startupBusy?"Start with Windows (checking…)":"Start with Windows",
                startup.HasValue?()=>SetStartup(startup!=true):null,startup==true)
        };
        // Keep the original toggle working for legacy startup registration while offering
        // a one-click migration which creates the replacement before deleting the old entry.
        if(startup.HasValue&&startupSettings?.HasLegacyEntry==true)
            items.Add(new("Migrate startup to Task Scheduler",()=>SetStartup(true)));
        items.Add(new("Open Layout folder",OpenFolder));
        items.Add(new("-"));items.Add(new("Exit Desk Space",Exit));
        return items;
    }
    private IntPtr? HotkeyMessage(uint m,IntPtr w,IntPtr l)
    {
        if(m!=0x0312)return null; // WM_HOTKEY
        if(disposed||commandRunning||tray?.MenuOpen==true)return IntPtr.Zero;
        if((int)w==CreateKey&&createHotkey)RunCommand(()=>session?.CreateSpace());
        else if((int)w==ToggleKey&&toggleHotkey)RunCommand(()=>session?.ToggleSpaces());
        return IntPtr.Zero;
    }
    private void RunCommand(Action action)
    {
        if(disposed||commandRunning)return;commandRunning=true;
        try{action();}finally{commandRunning=false;}
    }
    private void SetStatus(string text)
    {
        if(statusText==text)return;statusText=text;Native.Log(text);
    }
    private bool? StartupEnabled()
    {
        if(startupSettings==null)UpdateStartup();
        return startupBusy?null:startupSettings?.Enabled;
    }
    private void SetStartup(bool enabled)=>UpdateStartup(enabled);
    private void UpdateStartup(bool? enabled=null)
    {
        if(disposed||startupBusy)return;
        startupBusy=true;
        startupChanging=enabled.HasValue;
        _=Task.Run(()=>
        {
            Exception? changeError=null;
            if(enabled is bool value)
            {
                try{StartupRegistration.Set(value);}
                catch(Exception ex){changeError=ex;Native.Log("Set startup setting",ex);}
            }
            (bool Enabled,bool HasLegacyEntry)? settings=null;
            try{settings=StartupRegistration.Read();}
            catch(Exception ex){Native.Log("Read startup setting",ex);}
            Ui.Post(()=>
            {
                if(disposed)return;
                startupSettings=settings;
                startupBusy=startupChanging=false;
                if(changeError!=null)
                {
                    SetStatus("Startup: "+changeError.Message);
                    Win.Warn(changeError.Message,"Desk Space startup");
                }
                if(exiting)Exit();
            });
        });
    }
    private void OpenFolder()
    {
        Directory.CreateDirectory(store.Folder);
        Process.Start(new ProcessStartInfo(store.Folder){UseShellExecute=true});
    }
    public void Start(bool atStartup)
    {
        if(disposed||session!=null)return;
        session=new NativeSession(layout,store,SetStatus,StartupEnabled,SetStartup);
        // Initial overlays have been presented if Explorer is ready; tray registration
        // runs independently even when the desktop is still unavailable or hidden.
        tray.Show();
        if(!atStartup)UpdateStartup();
    }
    // Launching a second instance opens the existing tray menu, not a controls window.
    public void Show(){if(!disposed&&!commandRunning&&session?.Busy!=true)tray.OpenMenu();}
    public void Exit()
    {
        if(disposed)return;
        exiting=true;
        if(startupChanging)return;
        Dispose();Ui.Quit();
    }
    public void Dispose()
    {
        if(disposed)return;disposed=true;
        if(createHotkey)Win.UnregisterHotKey(Ui.Hwnd,CreateKey);
        if(toggleHotkey)Win.UnregisterHotKey(Ui.Hwnd,ToggleKey);
        Ui.RemoveHook(hotkeyHook);
        session?.Dispose();session=null;tray.Dispose();
    }
}
