using DeskSpace.Core;
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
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
                Ui.Post(c.Start);
                return Ui.Run();
            }
            catch(Exception ex){Native.Log("Startup",ex);Win.Warn(ex.Message,"Desk Space could not start");return 1;}
            finally{wait?.Unregister(null);controller?.Dispose();}
        }
        finally{mutex.ReleaseMutex();}
    }
}

internal sealed class Controller : IDisposable
{
    private readonly LayoutStore store;
    private readonly Layout layout;
    private readonly TrayIcon tray;
    // The controls window is rarely shown, so it is built on first use and released when closed.
    private ControlsWindow? window;
    private string statusText="Waiting for the Windows desktop…";
    private NativeSession? session;
    private bool exiting,disposed;
    public Controller()
    {
        store=new LayoutStore(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"DeskSpace","Native"));
        layout=store.Load();
        tray=new TrayIcon("DeskSpace.AppIcon","Desk Space 0.3.6",()=>new List<(string,Action?)>{
            ("Create Space",()=>session?.CreateSpace()),
            ("Clear Spaces",session!=null&&layout.Spaces.Count>0?()=>session?.ClearSpaces():null),
            ("-",null),("Open Layout folder",OpenFolder),
            ("-",null),("Exit Desk Space",Exit)},Show);
        tray.EnvironmentChanged+=_=>session?.EnvironmentChanged();tray.Show();
    }
    private void SetStatus(string text){statusText=text;window?.Refresh();}
    private bool? StartupEnabled()
    {
        try{return StartupRegistration.Enabled;}
        catch(Exception ex){Native.Log("Read startup setting",ex);return null;}
    }
    private void SetStartup(bool enabled)
    {
        try{StartupRegistration.Set(enabled);}
        catch(Exception ex){SetStatus("Startup: "+ex.Message);Native.Log("Set startup setting",ex);Win.Warn(ex.Message,"Desk Space startup");}
    }
    private void OpenFolder()
    {
        Directory.CreateDirectory(store.Folder);
        Process.Start(new ProcessStartInfo(store.Folder){UseShellExecute=true});
    }
    public void Start()
    {
        if(disposed||session!=null)return;
        session=new NativeSession(layout,store,SetStatus,StartupEnabled,SetStartup);
    }
    public void Show()
    {
        if(disposed)return;
        if(window==null)
        {
            window=new ControlsWindow(new(()=>statusText,()=>session?.CreateSpace(),()=>session?.ImportLegacy(),()=>session?.RestoreOriginal(),
                ()=>session?.ClearSpaces(),OpenFolder,Exit,StartupEnabled,SetStartup),
                // Closing really closes the window; the next Show builds a fresh one.
                ()=>{window=null;session?.RequestTrim();});
        }
        else window.Activate();
    }
    public void Exit(){if(exiting)return;exiting=true;Dispose();window?.Close();Ui.Quit();}
    public void Dispose(){if(disposed)return;disposed=true;session?.Dispose();session=null;tray.Dispose();}
}
