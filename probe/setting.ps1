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
  public static void Broadcast(string a) { IntPtr r; SendMessageTimeoutW((IntPtr)0xffff, 0x1A, IntPtr.Zero, a, 2, 2000, out r); }
  public static void Refresh() { PostMessageW(View(), 0x111, (IntPtr)0x7103, IntPtr.Zero); }
  public static void ExitExplorer() { PostMessageW(FindWindowW("Shell_TrayWnd", null), 0x5B4, IntPtr.Zero, IntPtr.Zero); }
  public static void EndSession() { IntPtr r; foreach (var n in new[]{"Progman","Shell_TrayWnd"}) { var h = FindWindowW(n, null); SendMessageTimeoutW(h, 0x11, IntPtr.Zero, IntPtr.Zero, 2, 5000, out r); Console.WriteLine("      " + n + " query " + r); SendMessageTimeoutW(h, 0x16, (IntPtr)1, IntPtr.Zero, 2, 5000, out r); } }
}
'@
function Say($t) { "`n## $t" }
function State { "   $([P]::State())" }
function Start-Shell { for ($i=0; $i -lt 30 -and !(Get-Process explorer -ea 0); $i++) { Start-Sleep -Milliseconds 100 }; if (!(Get-Process explorer -ea 0)) { Start-Process explorer } }
function Reset { [P]::SetReg(0); Stop-Process -Name explorer -Force -ea 0; Start-Sleep -Milliseconds 300; Start-Shell; [P]::Follow(9000) }
"build $([Environment]::OSVersion.Version) session $((Get-Process -Id $PID).SessionId)"
$d=[Environment]::GetFolderPath('Desktop'); 1..8 | % { Set-Content "$d\probe$_.txt" x }
Say 'start'; Reset; State
Say 'A. menu command off, then on: is it saved, and is the window the same'; [P]::Toggle(); State; [P]::Toggle(); State
Say 'B. cut, off, on: does the cut stay'; [P]::Cut(); State; [P]::Toggle(); State; [P]::Toggle(); State; [P]::Uncut()
Say 'C. off, Explorer killed right after the value changed, started again: are icons ever shown'
[P]::Toggle(); State; Stop-Process -Name explorer -Force; Start-Shell; [P]::Follow(9000); State
Say 'D. that start: cut while hidden, then on'; [P]::Cut(); [P]::Toggle(); State; [P]::Uncut()
Say 'E. only the saved value is off, icons stay on'; Reset; [P]::SetReg(1); [P]::Follow(3000); State
'   refresh'; [P]::Refresh(); [P]::Follow(2000); State
'   broadcast'; [P]::Broadcast($null); [P]::Broadcast('ShellState'); [P]::Broadcast('Environment'); [P]::Follow(3000); State
'   new file'; Set-Content "$d\later.txt" x; [P]::Follow(2000); State
'   a folder window opened and closed'; Start-Process explorer "$env:WINDIR"; Start-Sleep 5; (New-Object -ComObject Shell.Application).Windows() | % { $_.Quit() }; [P]::Follow(2000); State
'   another shell setting changed'; Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced' HideFileExt 0; [P]::Broadcast('ShellState'); [P]::Follow(2000); State
Say 'F. then Explorer killed (power cut, crash)'; [P]::SetReg(1); Stop-Process -Name explorer -Force; Start-Shell; [P]::Follow(9000); State
Say 'G. only the saved value is off, Explorer exits by itself'; Reset; [P]::SetReg(1); [P]::ExitExplorer(); for ($i=0;$i -lt 80 -and (Get-Process explorer -ea 0);$i++) { Start-Sleep -Milliseconds 100 }; "   gone: $(!(Get-Process explorer -ea 0)), reg $([P]::Reg())"; Start-Shell; [P]::Follow(9000); State
Say 'H. only the saved value is off, session end messages'; Reset; [P]::SetReg(1); [P]::EndSession(); [P]::Follow(3000); State
Say 'I. only the saved value is off, then the menu command'; Reset; [P]::SetReg(1); [P]::Toggle(); State; [P]::Toggle(); State
Say 'J. the shell function'; Reset; [P]::ApiSet($true); [P]::Follow(2000); State; [P]::ApiSet($false); [P]::Follow(2000); State
