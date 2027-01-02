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
"build $([Environment]::OSVersion.Version)"
$d=[Environment]::GetFolderPath('Desktop'); 1..8 | % { Set-Content "$d\probe$_.txt" x }
Start-Shell; Start-Sleep 5; Shown; Calm
Say 'K. saved off, icons on: menus'; [P]::SetReg(1); State
[P]::Click(40, 40, $true); Start-Sleep 2; Shot 'item'; [P]::Key(27); [P]::Key(27)
[P]::Click(700, 500, $true); Start-Sleep 2; Shot 'desk'; [P]::Key(0x56); Start-Sleep 1; Shot 'view'; [P]::Key(27); [P]::Key(27); [P]::Key(27)
Say 'L. saved off, icons on, then the command twice'; State; [P]::Toggle(); [P]::SetReg(1); [P]::Toggle(); State
Say 'M. early: 3 starts'; 1..3 | % { [P]::SetReg(1); Stop-Process -Name explorer -Force; Start-Shell; [P]::Early(); State }
Shot 'early'
Say 'N. saved on again and the cut gone, like an exit'; [P]::SetReg(0); [P]::Uncut(); State; Stop-Process -Name explorer -Force; Start-Shell; [P]::Follow(5000); State
