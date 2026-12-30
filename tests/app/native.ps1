# Does what a person would do outside the page: presses the shortcut, looks at windows, takes a
# picture of one. Reads one JSON command per line and answers with one JSON line.
$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Collections.Generic; using System.Drawing; using System.Drawing.Imaging;
using System.Runtime.InteropServices; using System.Text;
public static class N {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  delegate bool E(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(E e, IntPtr l);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern void keybd_event(byte k, byte s, uint f, UIntPtr x);
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h, int i, uint m, uint v);
  public static bool TakeShortcut() { return RegisterHotKey(IntPtr.Zero, 1, 5, 0x20); }
  [DllImport("user32.dll")] static extern uint GetWindowDisplayAffinity(IntPtr h, out uint a);
  static N() { SetProcessDPIAware(); }
  public class W { public long hwnd; public uint pid; public bool visible; public string title, cls; public int x, y, width, height; }
  public static W Describe(IntPtr h) {
    var w = new W { hwnd = h.ToInt64(), visible = IsWindowVisible(h) };
    GetWindowThreadProcessId(h, out w.pid);
    var s = new StringBuilder(300); GetWindowText(h, s, 300); w.title = s.ToString();
    GetClassName(h, s, 300); w.cls = s.ToString();
    R r; GetWindowRect(h, out r); w.x = r.L; w.y = r.T; w.width = r.Rt - r.L; w.height = r.B - r.T;
    return w;
  }
  public static W[] All(uint pid) {
    var l = new List<W>();
    EnumWindows((h, _) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid) l.Add(Describe(h)); return true; }, IntPtr.Zero);
    return l.ToArray();
  }
  public static W Front() { return Describe(GetForegroundWindow()); }
  public static void Keys(byte[] ks) {
    foreach (var k in ks) keybd_event(k, 0, 0, UIntPtr.Zero);
    Array.Reverse(ks);
    foreach (var k in ks) keybd_event(k, 0, 2, UIntPtr.Zero);
  }
  // Windows lets a process take the foreground only right after input, so press an unused key first.
  public static bool Activate(long h) { keybd_event(0x87, 0, 0, UIntPtr.Zero); keybd_event(0x87, 0, 2, UIntPtr.Zero); ShowWindow((IntPtr)h, 9); return SetForegroundWindow((IntPtr)h); }
  public static void Size(long h, int w, int t) { SetWindowPos((IntPtr)h, IntPtr.Zero, 0, 0, w, t, 0x16); }
  public static void Close(long h) { PostMessage((IntPtr)h, 0x10, IntPtr.Zero, IntPtr.Zero); }
  public static void Shot(long h, string path) {
    var w = Describe((IntPtr)h);
    using (var b = new Bitmap(w.width, w.height)) {
      using (var g = Graphics.FromImage(b)) { var dc = g.GetHdc(); PrintWindow((IntPtr)h, dc, 2); g.ReleaseHdc(dc); }
      b.Save(path, ImageFormat.Png);
    }
  }
}
'@
$codes = @{ ctrl = 0x11; alt = 0x12; shift = 0x10; space = 0x20; esc = 0x1B; enter = 0x0D; f13 = 0x7C }
while ($null -ne ($line = [Console]::In.ReadLine())) {
  try {
    $c = $line | ConvertFrom-Json
    $r = switch ($c.do) {
      'keys' { [N]::Keys([byte[]]($c.keys | ForEach-Object { $codes[$_] })); $true }
      'windows' { , [N]::All($c.pid) }
      'usage' {
        $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name
        $ids = @([uint32]$c.pid)
        do { $n = $ids.Count; $ids = @($all | Where-Object { $_.ProcessId -in $ids -or $_.ParentProcessId -in $ids } | ForEach-Object ProcessId) } while ($ids.Count -gt $n)
        $p = Get-Process -Id $ids -ErrorAction SilentlyContinue
        $m = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate | Where-Object { $_.IDProcess -in $ids }
        @{ processes = $p.Count; cpuMs = ($p | ForEach-Object { $_.TotalProcessorTime.TotalMilliseconds } | Measure-Object -Sum).Sum; privateMb = [math]::Round(($m | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB) }
      }
      'takeShortcut' { [N]::TakeShortcut() }
      'front' { [N]::Front() }
      'activate' { [N]::Activate($c.hwnd) }
      'size' { [N]::Size($c.hwnd, $c.width, $c.height); $true }
      'close' { [N]::Close($c.hwnd); $true }
      'shot' { [N]::Shot($c.hwnd, $c.path); $true }
      'clipboard' { "$(Get-Clipboard -Raw)" }
      'setClipboard' { Set-Clipboard $c.text; $true }
    }
    [Console]::Out.WriteLine((ConvertTo-Json @{ ok = $r } -Compress -Depth 4))
  } catch { [Console]::Out.WriteLine((ConvertTo-Json @{ error = "$_" } -Compress)) }
}
