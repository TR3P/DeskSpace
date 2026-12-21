using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Text;

namespace DeskSpace;

// All calls are compiled away in ordinary builds. The experiment measures the same milestones
// in both variants and performs no profiling file I/O until after the first ready message.
internal static class StartupProfile
{
#if DESKSPACE_STARTUP_EXPERIMENT
#if DESKSPACE_NATIVE_AOT
    private const string Flavor = "aot";
#else
    private const string Flavor = "standard";
#endif
    private static long start;
    private static DateTime mainUtc;
    private static string launch = "manual";
    private static readonly List<(string Name,string? Operation,bool Begin,double Ms,int Width,int Height,int Count)> marks = new(512);
    private static bool scheduled,completed;
#endif

    [Conditional("DESKSPACE_STARTUP_EXPERIMENT")]
    internal static void Begin(string[] args)
    {
#if DESKSPACE_STARTUP_EXPERIMENT
        start = Stopwatch.GetTimestamp();
        mainUtc = DateTime.UtcNow;
        launch = Array.Exists(args, x => x == "--startup") ? "startup" : "manual";
        marks.Add(("main",null,false,0,0,0,0));
#endif
    }

    [Conditional("DESKSPACE_STARTUP_EXPERIMENT")]
    internal static void Mark(string name)
    {
#if DESKSPACE_STARTUP_EXPERIMENT
        if(completed || start == 0) return;
        var ms = Stopwatch.GetElapsedTime(start).TotalMilliseconds;
        foreach(var item in marks) if(item.Operation == null && item.Name == name) return;
        marks.Add((name,null,false,ms,0,0,0));
#endif
    }

    // Unlike the milestone markers, details intentionally repeat for every window and monitor.
    // Begin/end records can be paired in order within one launch. No HWNDs, titles, paths,
    // monitor IDs or coordinates are captured. All calls run on the UI thread.
    [Conditional("DESKSPACE_STARTUP_EXPERIMENT")]
    internal static void Detail(string scope,string operation,bool begin,int width=0,int height=0,int count=0)
    {
#if DESKSPACE_STARTUP_EXPERIMENT
        if(scheduled || completed || start == 0) return;
        var ms = Stopwatch.GetElapsedTime(start).TotalMilliseconds;
        // Store constant string references; format stage names only after startup.
        marks.Add((scope,operation,begin,ms,width,height,count));
#endif
    }

    [Conditional("DESKSPACE_STARTUP_EXPERIMENT")]
    internal static void Rendered(int spaces,int displays)
    {
#if DESKSPACE_STARTUP_EXPERIMENT
        if(scheduled || start == 0) return;
        scheduled = true;
        Ui.Post(() => Complete(spaces,displays));
#endif
    }

#if DESKSPACE_STARTUP_EXPERIMENT
    private static void Complete(int spaces,int displays)
    {
        Mark("ready-message");
        completed = true;
        try
        {
            using var process = Process.GetCurrentProcess();
            // Wall-clock process creation to managed Main is approximate; all subsequent
            // intervals use the monotonic high-resolution stopwatch.
            var beforeMain = (mainUtc - process.StartTime.ToUniversalTime()).TotalMilliseconds;
            var folder = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"DeskSpace","Native");
            Directory.CreateDirectory(folder);
            var file = Path.Combine(folder,"startup-profile-v3-"+Flavor+(NativeText.Enabled?"-gdi":"-gdiplus")+".tsv");
            var log = new StringBuilder();
            if(!File.Exists(file))
                log.AppendLine("main_utc\tpid\tbuild\tlaunch\tstage\tms_from_main\tapprox_ms_from_process_start\tsaved_spaces\tdisplays\tpixel_width\tpixel_height\titem_count");
            foreach(var (name,operation,begin,ms,width,height,count) in marks)
            {
                log.Append(mainUtc.ToString("O",CultureInfo.InvariantCulture)).Append('\t')
                   .Append(Environment.ProcessId).Append('\t').Append(Flavor).Append('\t')
                   .Append(launch).Append('\t');
                if(operation == null)log.Append(name);
                else log.Append("detail:").Append(name).Append(':').Append(operation).Append(begin?":begin":":end");
                log.Append('\t').Append(ms.ToString("F3",CultureInfo.InvariantCulture)).Append('\t')
                   .Append((ms+beforeMain).ToString("F3",CultureInfo.InvariantCulture)).Append('\t')
                   .Append(spaces).Append('\t').Append(displays).Append('\t')
                   .Append(width).Append('\t').Append(height).Append('\t').Append(count).AppendLine();
            }
            File.AppendAllText(file,log.ToString());
        }
        catch(Exception) { /* Diagnostic I/O must never break normal desktop behavior. */ }
    }
#endif
}
