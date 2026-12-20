using DeskSpace.Core;
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Threading;
namespace DeskSpace;

internal static class Program
{
    // Shared instance name prevents the old icon-replacement branch and native branch
    // from running at the same time.
    private const string InstanceName=@"Local\DeskSpace_v01";
    private const string ShowEvent=@"Local\DeskSpaceShow_v1";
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
                catch{MessageBox.Show("Exit the running Desk Space version before launching this one.","Desk Space");}
            }
            return 0;
        }
        try
        {
            if(Array.Exists(args,x=>x=="--restore-desktop"||x=="--watchdog"))
            {
                MessageBox.Show("This native-first version never changes Windows icon visibility. If an older release left icons hidden, use Windows View > Show desktop icons or the previous release's restore script.","Desk Space");return 0;
            }
            using var show=new EventWaitHandle(false,EventResetMode.AutoReset,ShowEvent);
            // The UI is a few flat translucent shapes, so software rendering looks identical and avoids creating a
            // Direct3D device and GPU resources for the whole process.
            System.Windows.Media.RenderOptions.ProcessRenderMode=System.Windows.Interop.RenderMode.SoftwareOnly;
            var app=new Application{ShutdownMode=ShutdownMode.OnExplicitShutdown};
            Controller? controller=null;RegisteredWaitHandle? wait=null;
            try
            {
                controller=new Controller(app);
                wait=ThreadPool.RegisterWaitForSingleObject(show,(_,_)=>app.Dispatcher.BeginInvoke(new Action(controller.Show)),null,Timeout.Infinite,false);
                app.DispatcherUnhandledException+=(_,e)=>{
                    e.Handled=true;Native.Log("Unhandled UI exception",e.Exception);
                    // Exit rather than interfere with the native desktop after an error.
                    try{controller.Exit();}catch{app.Shutdown(1);}
                };
                app.SessionEnding+=(_,_)=>controller.Dispose();
                app.Dispatcher.BeginInvoke(DispatcherPriority.ApplicationIdle,new Action(controller.Start));
                return app.Run();
            }
            catch(Exception ex){Native.Log("Startup",ex);MessageBox.Show(ex.Message,"Desk Space could not start");return 1;}
            finally{wait?.Unregister(null);controller?.Dispose();}
        }
        finally{mutex.ReleaseMutex();}
    }
}

internal sealed class Controller : IDisposable
{
    private readonly Application app;
    private readonly LayoutStore store;
    private readonly Layout layout;
    private readonly TrayIcon tray;
    // The controls window is rarely shown, so it is built on first use and released when closed.
    private Window? window;
    private TextBlock? status;
    private CheckBox? startup;
    private string statusText="Waiting for the Windows desktop…";
    private NativeSession? session;
    private bool exiting,disposed,settingStartup;
    public Controller(Application app)
    {
        this.app=app;
        store=new LayoutStore(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"DeskSpace","Native"));
        layout=store.Load();
        tray=new TrayIcon("DeskSpace.AppIcon","Desk Space 0.3.5",()=>new List<(string,Action?)>{
            ("Create Space",()=>session?.CreateSpace()),("Desk Space controls",Show),("-",null),("Exit Desk Space",Exit)},Show);
        tray.EnvironmentChanged+=_=>session?.EnvironmentChanged();tray.Show();
    }
    private void SetStatus(string text){statusText=text;if(status!=null)status.Text=text;}
    private Window BuildWindow()
    {
        var w=new Window{Title="Desk Space",Width=500,Height=450,MinWidth=460,MinHeight=400,ResizeMode=ResizeMode.CanMinimize,
            WindowStartupLocation=WindowStartupLocation.CenterScreen,Background=Theme.Base,Foreground=Theme.Text,FontFamily=new FontFamily("Segoe UI")};
        // Decode the 256 px artwork at the size it is shown instead of keeping the full bitmap.
        var logo=new System.Windows.Media.Imaging.BitmapImage();
        logo.BeginInit();logo.UriSource=new Uri("pack://application:,,,/Assets/DeskSpace.png");logo.DecodePixelWidth=104;logo.CacheOption=System.Windows.Media.Imaging.BitmapCacheOption.OnLoad;logo.EndInit();logo.Freeze();
        w.Icon=logo;
        var panel=new StackPanel{Margin=new Thickness(24)};
        var brand=new StackPanel{Orientation=Orientation.Horizontal,Margin=new Thickness(0,0,0,18)};
        brand.Children.Add(new Image{Source=logo,Width=52,Height=52,Margin=new Thickness(0,0,13,0)});
        var titles=new StackPanel{VerticalAlignment=VerticalAlignment.Center};
        var heading=Theme.Label("Desk Space",27);heading.FontWeight=FontWeights.SemiBold;titles.Children.Add(heading);
        titles.Children.Add(Theme.Label("Version 0.3.5 · Native desktop preview",12,Theme.Muted));brand.Children.Add(titles);panel.Children.Add(brand);
        status=Theme.Label(statusText,13,Theme.Muted);status.TextWrapping=TextWrapping.Wrap;status.Margin=new Thickness(0,0,0,16);panel.Children.Add(status);
        var actions=new WrapPanel{Margin=new Thickness(0,0,0,12)};
        actions.Children.Add(Theme.Button("Create Space",()=>session?.CreateSpace(),true));
        actions.Children.Add(Theme.Button("Import 0.2 layout",()=>session?.ImportLegacy()));
        actions.Children.Add(Theme.Button("Restore positions",()=>session?.RestoreOriginal()));
        actions.Children.Add(Theme.Button("Clear Spaces",()=>session?.ClearSpaces()));
        panel.Children.Add(actions);
        var hint=Theme.Label("Drag actual Windows icons into a Space. Drag its header to move it, double-click to rename, or right-click the header for Space actions. Hold Ctrl+Alt to interact with a Space control covered by a desktop icon.",13,Theme.Muted);
        hint.TextWrapping=TextWrapping.Wrap;hint.Margin=new Thickness(0,0,0,18);panel.Children.Add(hint);
        startup=new CheckBox{Content="Start this version with Windows",FontSize=14,Foreground=Theme.Text,Margin=new Thickness(0,0,0,16)};
        RefreshStartup();
        startup.Checked+=(_,_)=>SetStartup(true);startup.Unchecked+=(_,_)=>SetStartup(false);panel.Children.Add(startup);
        w.Activated+=(_,_)=>RefreshStartup();
        var links=new WrapPanel();
        links.Children.Add(Theme.Button("Open layout folder",()=>{Directory.CreateDirectory(store.Folder);Process.Start(new ProcessStartInfo(store.Folder){UseShellExecute=true});}));
        links.Children.Add(Theme.Button("Exit Desk Space",Exit));panel.Children.Add(links);
        w.Content=panel;
        // Closing really closes the window; the next Show builds a fresh one.
        w.Closed+=(_,_)=>{if(ReferenceEquals(window,w)){window=null;status=null;startup=null;session?.RequestTrim();}};
        return w;
    }
    private bool? StartupEnabled()
    {
        try{return StartupRegistration.Enabled;}
        catch(Exception ex){Native.Log("Read startup setting",ex);return null;}
    }
    private void RefreshStartup()
    {
        if(startup==null)return;
        settingStartup=true;
        try{var enabled=StartupEnabled();startup.IsEnabled=enabled.HasValue;startup.IsChecked=enabled==true;}
        finally{settingStartup=false;}
    }
    private void SetStartup(bool enabled)
    {
        if(settingStartup)return;
        try{StartupRegistration.Set(enabled);}
        catch(Exception ex){SetStatus("Startup: "+ex.Message);Native.Log("Set startup setting",ex);MessageBox.Show(ex.Message,"Desk Space startup",MessageBoxButton.OK,MessageBoxImage.Warning);}
        finally{RefreshStartup();}
    }
    public void Start()
    {
        if(disposed||session!=null)return;
        session=new NativeSession(layout,store,SetStatus,StartupEnabled,SetStartup);
    }
    public void Show(){if(disposed)return;window??=BuildWindow();window.Show();window.WindowState=WindowState.Normal;window.Activate();}
    public void Exit(){if(exiting)return;exiting=true;Dispose();window?.Close();app.Shutdown();}
    public void Dispose(){if(disposed)return;disposed=true;session?.Dispose();session=null;tray.Dispose();}
}
