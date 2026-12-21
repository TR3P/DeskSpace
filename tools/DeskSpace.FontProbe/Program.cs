using System.Diagnostics;
using System.Globalization;
using System.Runtime.InteropServices;
using System.Text;

internal static class Program
{
    private static readonly string[] Fonts = ["Segoe UI Semibold", "Segoe UI", "Tahoma", "Arial", "Verdana"];
    private static readonly string[] Methods = ["family-name", "logical-font", "native-gdi", "directwrite"];
    private const string Header = "round\tfont\tmethod\tchild_ms\tstatus\tengine_start_ms\tsurface_ms\tfamily_lookup_ms\tfont_create_ms\tfirst_draw_ms\tfont_through_draw_ms\tresolved_family\tfont_size\tfont_unit\tnonzero_pixels\tdetail\tmeasured_setup_and_draw_ms";

    public static int Main(string[] args)
    {
        CultureInfo.CurrentCulture = CultureInfo.InvariantCulture;
        CultureInfo.CurrentUICulture = CultureInfo.InvariantCulture;
        if(args.Length == 3 && args[0] == "--child" && Methods.Contains(args[1]) && Fonts.Contains(args[2]))
        {
            Console.WriteLine(args[1] is "native-gdi" or "directwrite" ? NativeBench.Run(args[1],args[2]) : Probe(args[1],args[2]));
            return 0;
        }
        bool smoke = args.Length == 1 && args[0] == "--smoke";
        if(args.Length != 0 && !smoke)
        {
            Console.Error.WriteLine("Usage: DeskSpace.FontProbe.exe");
            return 2;
        }

        try
        {
            var folder = smoke ? Path.GetTempPath() : Path.GetDirectoryName(Environment.ProcessPath!)!;
            var path = Path.Combine(folder,"font-benchmark-v2-results-"+DateTime.UtcNow.ToString("yyyyMMdd-HHmmssfff")+"Z.tsv");
            using var writer = new StreamWriter(new FileStream(path,FileMode.CreateNew,FileAccess.Write),new UTF8Encoding(false));
            writer.AutoFlush = true;
            writer.WriteLine(Header);
            Console.WriteLine("DeskSpace font loading benchmark (fresh process per case)");
            Console.WriteLine("No DeskSpace settings or Windows font settings will be changed.");
            Console.WriteLine("Output: "+path);
            Console.WriteLine();
            var cases = (from font in Fonts from method in Methods select (font,method)).ToArray();
            // Deterministic interleaving, reversing the order in the second round to reduce
            // ordering bias. Separate processes reset process-local caches, not OS caches.
            // Rotate the font order and method order so each consecutive case uses
            // a different method and font. All 20 font/method combinations appear once.
            int[] order = (from row in Enumerable.Range(0,Fonts.Length)
                           from method in Enumerable.Range(0,Methods.Length)
                           select (((row+method)%Fonts.Length)*Methods.Length+method)).ToArray();
            int total = smoke ? Methods.Length : 2*cases.Length;
            int completed = 0, passed = 0;
            for(int round=1;round<=(smoke?1:2);round++)
            {
                var indices=smoke?Enumerable.Range(Array.IndexOf(Fonts,"Arial")*Methods.Length,Methods.Length).ToArray():(round==1?order:order.Reverse().ToArray());
                foreach(int index in indices)
                {
                    var (font,method)=cases[index];
                    var timer=Stopwatch.StartNew();
                    string result=RunChild(method,font);
                    var elapsed=timer.Elapsed.TotalMilliseconds;
                    var fields=result.Split('\t');
                    string combined="";
                    if(fields[0]=="ok" &&
                       double.TryParse(fields[1],NumberStyles.Float,CultureInfo.InvariantCulture,out var init) &&
                       double.TryParse(fields[2],NumberStyles.Float,CultureInfo.InvariantCulture,out var surface) &&
                       double.TryParse(fields[6],NumberStyles.Float,CultureInfo.InvariantCulture,out var draw))
                        combined=(init+surface+draw).ToString("F3",CultureInfo.InvariantCulture);
                    writer.WriteLine($"{round}\t{font}\t{method}\t{elapsed:F3}\t{result}\t{combined}");
                    completed++;
                    if(fields[0]=="ok")passed++;
                    Console.WriteLine($"[{completed}/{total}] {font,-18} {method,-12} {elapsed:F0} ms — {fields[0]}");
                    if(smoke)Console.WriteLine("  "+result);
                }
            }
            Console.WriteLine($"\nCompleted {completed} cases; {passed} rendered successfully.");
            Console.WriteLine("Send the TSV file to the maintainer: "+path);
            if(!smoke && !Console.IsInputRedirected)
            {
                Console.WriteLine("Press Enter to close.");
                Console.ReadLine();
            }
            return smoke && passed!=total ? 1 : 0;
        }
        catch(Exception ex)
        {
            Console.Error.WriteLine(ex.Message);
            if(!smoke && !Console.IsInputRedirected)Console.ReadLine();
            return 1;
        }
    }

    private static string Clean(string s)=>s.Replace('\t',' ').Replace('\r',' ').Replace('\n',' ');
    private static string Failure(string status,string detail)=>string.Join('\t',new[]{status,"","","","","","","","","","",Clean(detail)});

    private static string RunChild(string method,string font)
    {
        try
        {
            var info=new ProcessStartInfo(Environment.ProcessPath!)
            {
                UseShellExecute=false,RedirectStandardOutput=true,RedirectStandardError=true,CreateNoWindow=true
            };
            info.ArgumentList.Add("--child");info.ArgumentList.Add(method);info.ArgumentList.Add(font);
            using var child=Process.Start(info)??throw new InvalidOperationException("Could not start child.");
            var output=child.StandardOutput.ReadToEndAsync();
            var error=child.StandardError.ReadToEndAsync();
            if(!child.WaitForExit(30000))
            {
                try{child.Kill(entireProcessTree:true);}catch{}
                return Failure("timeout","Child exceeded 30 seconds.");
            }
            string line=output.GetAwaiter().GetResult().TrimEnd('\r','\n');
            string stderr=error.GetAwaiter().GetResult();
            if(child.ExitCode!=0||line.Contains('\n')||line.Split('\t').Length!=12)
                return Failure("child-error",$"Exit {child.ExitCode}: {stderr}");
            return line;
        }
        catch(Exception ex){return Failure("child-error",ex.Message);}
    }

    private static string Probe(string method,string requested)
    {
        double? startup=null,surface=null,lookup=null,create=null,draw=null,total=null;
        string resolved="",detail="",status="error";float fontSize=0;int fontUnit=-1,pixels=0;
        IntPtr token=IntPtr.Zero, bitmap=IntPtr.Zero,graphics=IntPtr.Zero,dc=IntPtr.Zero,
            family=IntPtr.Zero,font=IntPtr.Zero,brush=IntPtr.Zero,format=IntPtr.Zero,resolvedFamily=IntPtr.Zero;
        var pixelBuffer=new byte[320*48*4];
        static string F(double? x)=>x?.ToString("F3",CultureInfo.InvariantCulture)??"";
        static void Check(int s,string operation){if(s!=0)throw new InvalidOperationException($"{operation}: GDI+ status {s}");}
        unsafe
        {
            fixed(byte* bits=pixelBuffer)
            {
                try
                {
                    var timer=Stopwatch.StartNew();
                    var input=new Native.StartupInput{Version=1};
                    int result=Native.GdiplusStartup(out token,ref input,IntPtr.Zero);
                    startup=timer.Elapsed.TotalMilliseconds;Check(result,"GdiplusStartup");
                    timer.Restart();
                    dc=Native.CreateCompatibleDC(IntPtr.Zero);
                    if(dc==IntPtr.Zero)throw new InvalidOperationException("CreateCompatibleDC failed");
                    Check(Native.GdipCreateBitmapFromScan0(320,48,320*4,0x000E200B,(IntPtr)bits,out bitmap),"CreateBitmap");
                    Check(Native.GdipGetImageGraphicsContext(bitmap,out graphics),"GetImageGraphicsContext");
                    Check(Native.GdipSetSmoothingMode(graphics,4),"SetSmoothingMode");
                    Check(Native.GdipSetTextRenderingHint(graphics,4),"SetTextRenderingHint");
                    surface=timer.Elapsed.TotalMilliseconds;
                    var fontTimer=Stopwatch.StartNew();
                    if(method=="family-name")
                    {
                        timer.Restart();
                        result=Native.GdipCreateFontFamilyFromName(requested,IntPtr.Zero,out family);
                        lookup=timer.Elapsed.TotalMilliseconds;Check(result,"GdipCreateFontFamilyFromName");
                        timer.Restart();
                        result=Native.GdipCreateFont(family,13,0,2,out font); // 13 device-independent pixels at 100% scale
                        create=timer.Elapsed.TotalMilliseconds;Check(result,"GdipCreateFont");
                    }
                    else
                    {
                        // The specific Segoe UI Semibold face matches the existing named-family request.
                        // The font mapper may substitute another face; record the resolved family below.
                        var logical=new Native.LogFont{Height=-13,Weight=400,CharacterSet=1,Quality=4};
                        for(int i=0;i<requested.Length && i<31;i++)logical.FaceName[i]=requested[i];
                        timer.Restart();
                        result=Native.GdipCreateFontFromLogfontW(dc,ref logical,out font);
                        create=timer.Elapsed.TotalMilliseconds;Check(result,"GdipCreateFontFromLogfontW");
                    }
                    timer.Restart();
                    Check(Native.GdipCreateSolidFill(0xFFF1F5F9,out brush),"CreateSolidFill");
                    Check(Native.GdipStringFormatGetGenericTypographic(out format),"GetStringFormat");
                    var rect=new Native.RectF{X=4,Y=4,W=312,H=40};
                    const string sample="DeskSpace — Abc 123";
                    result=Native.GdipDrawString(graphics,sample,sample.Length,font,ref rect,format,brush);
                    Check(result,"GdipDrawString");
                    Check(Native.GdipFlush(graphics,1),"Flush");
                    draw=timer.Elapsed.TotalMilliseconds;
                    total=fontTimer.Elapsed.TotalMilliseconds;
                    // Resolve identity only after timing; this must not hide a delay in the draw.
                    if(Native.GdipGetFamily(font,out resolvedFamily)==0)
                    {
                        char* name=stackalloc char[32];
                        new Span<char>(name,32).Clear();
                        if(Native.GdipGetFamilyName(resolvedFamily,name,0)==0)resolved=new string(name);
                    }
                    Native.GdipGetFontSize(font,out fontSize);
                    Native.GdipGetFontUnit(font,out fontUnit);
                    for(int i=3;i<pixelBuffer.Length;i+=4)if(pixelBuffer[i]!=0)pixels++;
                    if(pixels==0)throw new InvalidOperationException("Text draw produced no visible pixels.");
                    status="ok";
                }
                catch(Exception ex){detail=ex.Message;}
                finally
                {
                    if(format!=IntPtr.Zero)Native.GdipDeleteStringFormat(format);
                    if(brush!=IntPtr.Zero)Native.GdipDeleteBrush(brush);
                    if(resolvedFamily!=IntPtr.Zero)Native.GdipDeleteFontFamily(resolvedFamily);
                    if(font!=IntPtr.Zero)Native.GdipDeleteFont(font);
                    if(family!=IntPtr.Zero)Native.GdipDeleteFontFamily(family);
                    if(graphics!=IntPtr.Zero)Native.GdipDeleteGraphics(graphics);
                    if(bitmap!=IntPtr.Zero)Native.GdipDisposeImage(bitmap);
                    if(dc!=IntPtr.Zero)Native.DeleteDC(dc);
                    if(token!=IntPtr.Zero)Native.GdiplusShutdown(token);
                }
            }
        }
        return string.Join('\t',new[]{status,F(startup),F(surface),F(lookup),F(create),F(draw),F(total),Clean(resolved),fontSize.ToString("F3"),fontUnit.ToString(),pixels.ToString(),Clean(detail)});
    }
}
internal static unsafe class Native
{
    private const string Gdi="gdi32.dll",Plus="gdiplus.dll";
    [StructLayout(LayoutKind.Sequential)] internal struct StartupInput{public uint Version;public IntPtr Callback;public int NoThread,NoCodecs;}
    [StructLayout(LayoutKind.Sequential)] internal struct RectF{public float X,Y,W,H;}
    [StructLayout(LayoutKind.Sequential,CharSet=System.Runtime.InteropServices.CharSet.Unicode)]
    internal struct LogFont
    {
        public int Height,Width,Escapement,Orientation,Weight;
        public byte Italic,Underline,StrikeOut,CharacterSet,OutPrecision,ClipPrecision,Quality,PitchAndFamily;
        public fixed char FaceName[32];
    }
    [DllImport(Gdi)] internal static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport(Gdi)] internal static extern bool DeleteDC(IntPtr dc);
    [DllImport(Plus)] internal static extern int GdiplusStartup(out IntPtr token,ref StartupInput input,IntPtr output);
    [DllImport(Plus)] internal static extern void GdiplusShutdown(IntPtr token);
    [DllImport(Plus)] internal static extern int GdipCreateBitmapFromScan0(int w,int h,int stride,int format,IntPtr scan0,out IntPtr bitmap);
    [DllImport(Plus)] internal static extern int GdipGetImageGraphicsContext(IntPtr image,out IntPtr g);
    [DllImport(Plus)] internal static extern int GdipSetSmoothingMode(IntPtr g,int mode);
    [DllImport(Plus)] internal static extern int GdipSetTextRenderingHint(IntPtr g,int hint);
    [DllImport(Plus)] internal static extern int GdipCreateFontFamilyFromName([MarshalAs(UnmanagedType.LPWStr)]string name,IntPtr collection,out IntPtr family);
    [DllImport(Plus)] internal static extern int GdipCreateFont(IntPtr family,float size,int style,int unit,out IntPtr font);
    [DllImport(Plus,ExactSpelling=true)] internal static extern int GdipCreateFontFromLogfontW(IntPtr hdc,ref LogFont logfont,out IntPtr font);
    [DllImport(Plus)] internal static extern int GdipGetFamily(IntPtr font,out IntPtr family);
    [DllImport(Plus)] internal static extern int GdipGetFamilyName(IntPtr family,char* name,ushort language);
    [DllImport(Plus)] internal static extern int GdipGetFontSize(IntPtr font,out float size);
    [DllImport(Plus)] internal static extern int GdipGetFontUnit(IntPtr font,out int unit);
    [DllImport(Plus)] internal static extern int GdipCreateSolidFill(uint color,out IntPtr brush);
    [DllImport(Plus)] internal static extern int GdipStringFormatGetGenericTypographic(out IntPtr format);
    [DllImport(Plus)] internal static extern int GdipDrawString(IntPtr g,[MarshalAs(UnmanagedType.LPWStr)]string s,int length,IntPtr font,ref RectF rect,IntPtr format,IntPtr brush);
    [DllImport(Plus)] internal static extern int GdipFlush(IntPtr graphics,int intention);
    [DllImport(Plus)] internal static extern int GdipDeleteStringFormat(IntPtr format);
    [DllImport(Plus)] internal static extern int GdipDeleteBrush(IntPtr brush);
    [DllImport(Plus)] internal static extern int GdipDeleteFont(IntPtr font);
    [DllImport(Plus)] internal static extern int GdipDeleteFontFamily(IntPtr family);
    [DllImport(Plus)] internal static extern int GdipDeleteGraphics(IntPtr g);
    [DllImport(Plus)] internal static extern int GdipDisposeImage(IntPtr image);
}
