Add-Type -TypeDefinition @'
using System; using System.Text; using System.Diagnostics; using System.Threading; using System.Runtime.InteropServices; using Microsoft.Win32;
public static class P {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowW(string c, string n);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern int GetWindowLongW(IntPtr h, int i);
  [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern int SetWindowRgn(IntPtr h, IntPtr r, bool d);
  [DllImport("gdi32.dll")] static extern IntPtr CreateRectRgn(int a, int b, int c, int d);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);
  [DllImport("user32.dll")] static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
  [DllImport("shell32.dll")] static extern void SHGetSetSettings(byte[] s, uint mask, bool set);
  const string K = @"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
  public static IntPtr View() {
    var p = FindWindowW("Progman", null); if (p == IntPtr.Zero) return p;
    var v = FindWindowExW(p, IntPtr.Zero, "SHELLDLL_DefView", null); var w = IntPtr.Zero;
    while (v == IntPtr.Zero) { w = FindWindowExW(IntPtr.Zero, w, "WorkerW", null); if (w == IntPtr.Zero) return w; v = FindWindowExW(w, IntPtr.Zero, "SHELLDLL_DefView", null); }
    return v; }
  public static IntPtr List() { var v = View(); return v == IntPtr.Zero ? v : FindWindowExW(v, IntPtr.Zero, "SysListView32", null); }
  public static object Reg() { using (var k = Registry.CurrentUser.OpenSubKey(K)) return k.GetValue("HideIcons"); }
  public static void SetReg(int v) { using (var k = Registry.CurrentUser.CreateSubKey(K)) k.SetValue("HideIcons", v, RegistryValueKind.DWord); }
  static bool Own(IntPtr l) { return (GetWindowLongW(l, -16) & 0x10000000) != 0; }
  public static int Api() { var s = new byte[64]; SHGetSetSettings(s, 0x4000, false); return (BitConverter.ToInt32(s, 0) >> 12) & 1; }
  public static void ApiSet(bool hide) { var s = new byte[64]; if (hide) s[1] = 0x10; SHGetSetSettings(s, 0x4000, true); }
  public static string State() { R r; var l = List(); return "view " + View() + " list " + l + " shown " + (l != IntPtr.Zero && Own(l)) + " region " + GetWindowRgnBox(l, out r) + " reg " + (Reg() ?? "none") + " api " + Api(); }
  public static void Cut() { SetWindowRgn(List(), CreateRectRgn(0,0,0,0), true); }
  public static void Uncut() { SetWindowRgn(List(), IntPtr.Zero, true); }
  // Posts the command of the menu, and follows every change until it is calm.
  public static void Toggle() { PostMessageW(View(), 0x111, (IntPtr)0x7402, IntPtr.Zero); Follow(1500); }
  public static void Follow(int ms) { var t = Stopwatch.StartNew(); string last = ""; while (t.ElapsedMilliseconds < ms) { R r; var l = List(); var s = "list " + l + " shown " + (l != IntPtr.Zero && Own(l)) + " region " + GetWindowRgnBox(l, out r) + " reg " + (Reg() ?? "none"); if (s != last) { Console.WriteLine("      " + t.Elapsed.TotalMilliseconds.ToString("0.0") + " ms: " + s); last = s; } } }
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  public static void Aware() { SetProcessDPIAware(); }
  public static void Move(int x, int y) { SetCursorPos(x, y); mouse_event(1, 0, 0, 0, IntPtr.Zero); }
  public static void Click(int x, int y, bool right) { Move(x, y); Thread.Sleep(150); mouse_event(right ? 8u : 2u, 0, 0, 0, IntPtr.Zero); Thread.Sleep(30); mouse_event(right ? 16u : 4u, 0, 0, 0, IntPtr.Zero); }
  public static void Key(byte k) { keybd_event(k, 0, 0, IntPtr.Zero); keybd_event(k, 0, 2, IntPtr.Zero); Thread.Sleep(150); }
  // As soon as the list is there and the saved value says hidden: cut it, and turn the setting on.
  public static void Early() { var t = Stopwatch.StartNew(); while (List() == IntPtr.Zero && t.ElapsedMilliseconds < 15000) Thread.Sleep(1); Cut(); IntPtr r; var a = t.Elapsed.TotalMilliseconds; var ok = SendMessageTimeoutW(View(), 0x111, (IntPtr)0x7402, IntPtr.Zero, 2, 2000, out r); Console.WriteLine("      list after " + a + ", answered " + ok + " in " + (t.Elapsed.TotalMilliseconds - a) + ": " + State()); SetReg(1); Console.WriteLine("      saved: " + State()); Follow(6000); }
  [DllImport("ntdll.dll")] public static extern int NtSuspendProcess(IntPtr h);
  [DllImport("ntdll.dll")] public static extern int NtResumeProcess(IntPtr h);
  public static int Ours() { using (var k = Registry.CurrentUser.OpenSubKey(@"Software\DeskSpace")) return k == null ? 0 : (int)(k.GetValue("IconsKeptOff") ?? 0); }
  public static IntPtr App() { return FindWindowW("DeskSpaceController", null); }
  public static void Close() { PostMessageW(App(), 0x10, IntPtr.Zero, IntPtr.Zero); }
  public static string End() { IntPtr r; var h = App(); SendMessageTimeoutW(h, 0x11, IntPtr.Zero, IntPtr.Zero, 2, 5000, out r); var q = r; SendMessageTimeoutW(h, 0x16, (IntPtr)1, IntPtr.Zero, 2, 5000, out r); return "query " + q; }
  public static bool Seen() { R r; var l = List(); return l != IntPtr.Zero && Own(l) && GetWindowRgnBox(l, out r) != 1; }
  public static bool Cutted() { R r; var l = List(); return l != IntPtr.Zero && Own(l) && GetWindowRgnBox(l, out r) == 1; }
  // How long the icons of Windows could be seen. A look can fail by chance, so two in a row count.
  public static string Watch(int ms) { var t = Stopwatch.StartNew(); double first = -1, sum = 0, last = 0, cut = -1; bool before = false; while (t.ElapsedMilliseconds < ms) { var now = t.Elapsed.TotalMilliseconds; var s = Seen(); if (s && before) { if (first < 0) first = now; sum += now - last; } if (cut < 0 && Cutted()) cut = now; before = s; last = now; } return "seen from " + first.ToString("0") + " for " + sum.ToString("0") + " ms, hidden by DeskSpace at " + cut.ToString("0"); }
  public static string Until(bool cut, int ms) { var t = Stopwatch.StartNew(); while (t.ElapsedMilliseconds < ms && (cut ? !Cutted() : !Seen())) Thread.Sleep(1); return (cut ? "cut" : "back") + " after " + t.ElapsedMilliseconds; }
  public static void Broadcast(string a) { IntPtr r; SendMessageTimeoutW((IntPtr)0xffff, 0x1A, IntPtr.Zero, a, 2, 2000, out r); }
  public static void Refresh() { PostMessageW(View(), 0x111, (IntPtr)0x7103, IntPtr.Zero); }
  public static void ExitExplorer() { PostMessageW(FindWindowW("Shell_TrayWnd", null), 0x5B4, IntPtr.Zero, IntPtr.Zero); }
  public static void EndSession() { IntPtr r; foreach (var n in new[]{"Progman","Shell_TrayWnd"}) { var h = FindWindowW(n, null); SendMessageTimeoutW(h, 0x11, IntPtr.Zero, IntPtr.Zero, 2, 5000, out r); Console.WriteLine("      " + n + " query " + r); SendMessageTimeoutW(h, 0x16, (IntPtr)1, IntPtr.Zero, 2, 5000, out r); } }
}
'@

function Say($t) { "`n## $t" }
function State { "   $([P]::State())" }
function Start-Shell { for ($i=0; $i -lt 30 -and !(Get-Process explorer -ea 0); $i++) { Start-Sleep -Milliseconds 100 }; if (!(Get-Process explorer -ea 0)) { Start-Process explorer } }
function Calm { (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1 }
function Shown { if ([P]::State() -match 'shown False') { [P]::Toggle() } }
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
function Shot($n) {
  $b=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $bmp=New-Object Drawing.Bitmap $b.Width,$b.Height
  [Drawing.Graphics]::FromImage($bmp).CopyFromScreen(0,0,0,0,$bmp.Size); $m=New-Object IO.MemoryStream; $bmp.Save($m,[Drawing.Imaging.ImageFormat]::Jpeg)
  $t=[Convert]::ToBase64String($m.ToArray()); for($i=0;$i -lt $t.Length;$i+=8000){ "IMG $n " + $t.Substring($i,[Math]::Min(8000,$t.Length-$i)) } }

[P]::Aware()
$exe=(Resolve-Path target/release/DeskSpace.exe).Path; $log="$env:LOCALAPPDATA\DeskSpace\Native\diagnostics.log"; $cache="$env:LOCALAPPDATA\DeskSpace\Native\pictures.cache"
$script:bad=0
function Check($t,$ok,$d) { if (!$ok) { $script:bad++ }; "$(if ($ok) {'PASS'} else {'FAIL'}) ${t}: $d" }
function Log { Get-Content $log -ea 0 | Select-Object -Skip $script:lines | ? { $_ -notmatch 'style=|ex=|Desktop \{' } | % { "   log $_" }; $script:lines=@(Get-Content $log -ea 0).Count }
function All { "reg $([P]::Reg()) ours $([P]::Ours()) seen $([P]::Seen()) cut $([P]::Cutted())" }
function Apps { @(Get-Process DeskSpace -ea 0).Count }
function PowerCut { Stop-Process -Name DeskSpace,explorer -Force -ea 0; Start-Sleep -Milliseconds 300 }

function Registered { $h=0; $r=(New-Object -ComObject Shell.Application).Windows().FindWindowSW(0,$null,8,[ref]$h,1); "   registered desktop: $([bool]$r) window $h, explorers $(@(Get-Process explorer -ea 0).Count)" }
if ($env:RUNNER_ARCH -eq 'ARM64') {
  Say 'before anything'; State; Registered
  Get-Process | ? { $_.MainWindowHandle -ne 0 -or $_.Name -match 'oobe|UserOOBE|CloudExperience|WWAHost' } | % { "   $($_.Name) $($_.Id) $($_.MainWindowTitle)" }
  if (Test-Path base/target/release/DeskSpace.exe) { Say 'main'; $p=Start-Process (Resolve-Path base/target/release/DeskSpace.exe) -PassThru; Start-Sleep 8; State; Get-Content "$env:LOCALAPPDATA\DeskSpace\Native\diagnostics.log" -ea 0 | Select-Object -Last 15; [P]::Close(); Start-Sleep 2 }
  Say 'without the privacy screen'; $k='HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE'; New-Item $k -Force | Out-Null; Set-ItemProperty $k DisablePrivacyExperience 1 -Type DWord
  Stop-Process -Name explorer -Force; Start-Shell; Start-Sleep 8; State; Registered; Shot 'z-policy'
}
"build $([Environment]::OSVersion.Version)"
$d=[Environment]::GetFolderPath('Desktop'); 1..60 | % { Set-Content "$d\probe$_.txt" x }; New-Item C:\live -ItemType Directory -Force | Out-Null; 1..5 | % { Set-Content "C:\live\l$_.txt" x }
& ./target/release/examples/seed.exe
Start-Shell; Start-Sleep 4; Shown; Calm; $script:lines=0
Say '1 first start, without saved pictures'; Start-Process $exe '--startup'; [P]::Until($true,15000); Start-Sleep 8; Log
Check 'kept off for the next start' ([P]::Reg() -eq 1 -and [P]::Ours() -eq 1 -and [P]::Cutted()) (All); Check 'pictures saved' (Test-Path $cache) "$((Get-Item $cache -ea 0).Length) bytes"; Shot 'a-first'
Say '2 Explorer restarts'; Stop-Process -Name explorer -Force; Start-Shell; $w=[P]::Watch(5000); Check 'not seen' ($w -match 'from -1') $w; Check 'again' ([P]::Reg() -eq 1 -and [P]::Cutted()) (All); Shot 'b-restart'
Say '3 power cut, then sign-in'; PowerCut; Check 'stays' ([P]::Reg() -eq 1 -and [P]::Ours() -eq 1) (All)
Remove-Item "$d\probe3.txt"; Set-Content "$d\added.txt" x
Start-Process $exe '--startup'; Start-Sleep -Milliseconds 400; Start-Shell; $w=[P]::Watch(6000); Check 'not seen' ($w -match 'from -1') $w; Log; Shot 'c-signin'
Say '4 sign-in, Explorer first'; PowerCut; Start-Shell; Start-Sleep 2; Shot 'd-before'; Start-Process $exe '--startup'; $w=[P]::Watch(5000); Check 'not seen' ($w -match 'from -1') $w; Log
Say '5 the user turns the setting off and on'; [P]::Toggle(); Start-Sleep 3; Check 'off is the choice of the user' ([P]::Reg() -eq 1 -and [P]::Ours() -eq 0) (All); Shot 'e-off'; [P]::Toggle(); Start-Sleep 2; Check 'on again' ([P]::Reg() -eq 1 -and [P]::Ours() -eq 1 -and [P]::Cutted()) (All)
Say '6 crash'; $g=Get-Process DeskSpace | Sort-Object StartTime; "   $($g.Count) processes"; Stop-Process -Id $g[0].Id -Force; Start-Sleep 2; Check 'icons back' ([P]::Seen() -and [P]::Reg() -eq 0 -and [P]::Ours() -eq 0 -and (Apps) -eq 0) "$(All), $(Apps) processes"; Shot 'f-crash'
Say '7 normal exit'; Start-Process $exe '--startup'; [P]::Until($true,15000); Start-Sleep 2; [P]::Close(); Start-Sleep 2; Check 'icons back' ([P]::Seen() -and [P]::Reg() -eq 0 -and [P]::Ours() -eq 0 -and (Apps) -eq 0) "$(All), $(Apps) processes"
Say '8 the session ends'; Start-Process $exe '--startup'; [P]::Until($true,15000); Start-Sleep 2; [P]::End(); Start-Sleep 1; "   $(Apps) processes"; Stop-Process -Name DeskSpace -Force; Start-Sleep 1; Check 'kept for the next start' ([P]::Reg() -eq 1 -and [P]::Ours() -eq 1) (All)
Say '9 frozen while loading'; PowerCut; Remove-Item $cache; $p=Start-Process $exe '--startup' -PassThru; Start-Shell; [P]::Until($true,15000); [void][P]::NtSuspendProcess($p.Handle); [P]::Until($false,9000); Check 'icons shown meanwhile' ([P]::Seen()) (All); [void][P]::NtResumeProcess($p.Handle); Start-Sleep 4; Check 'then ours' ([P]::Cutted()) (All); Log
Say '10 crash before its items'; PowerCut; Remove-Item $cache -ea 0; $p=Start-Process $exe '--startup' -PassThru; Start-Shell; [P]::Until($true,15000); Stop-Process -Id $p.Id -Force; Start-Sleep 3; Check 'icons back' ([P]::Seen() -and [P]::Reg() -eq 0 -and [P]::Ours() -eq 0) (All)
Say '11 without Start with Windows'; $p=Start-Process $exe -PassThru; [P]::Until($true,15000); Start-Sleep 3; Check 'setting left alone' ([P]::Reg() -eq 0 -and [P]::Ours() -eq 0) (All)
Say '12 the files'; Check 'nothing lost' ((Get-ChildItem $d -Filter *.txt).Count -ge 60) "$((Get-ChildItem $d -Filter *.txt).Count) files"; & ./target/release/examples/seed.exe show
[P]::Close(); Start-Sleep 2; Log; "$script:bad failed"
