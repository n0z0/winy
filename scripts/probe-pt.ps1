$ErrorActionPreference = 'Stop'
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices; using System.Threading;
public static class P {
  [StructLayout(LayoutKind.Sequential)] public struct PT { public int x, y; }
  [StructLayout(LayoutKind.Sequential)] public struct MSG { public IntPtr h; public uint m; public IntPtr w, l; public uint time; public PT pt; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateWindowExW(uint ex, string c, string t, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern bool PeekMessageW(out MSG m, IntPtr h, uint a, uint b, uint r);
  [DllImport("user32.dll", SetLastError = true)] static extern bool GetCursorPos(out PT p);
  [DllImport("user32.dll", SetLastError = true)] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool DestroyWindow(IntPtr h);
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
  static string Once(string what) {
    var h = CreateWindowExW(0, "STATIC", null, 0x80000000, 0, 0, 9, 9, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
    PostMessageW(h, 0x204, IntPtr.Zero, IntPtr.Zero); PostMessageW(h, 0x205, IntPtr.Zero, IntPtr.Zero);
    PT p; bool ok = GetCursorPos(out p); int e = Marshal.GetLastWin32Error(); MSG m; var s = new StringBuilder(what + ": GetCursorPos " + ok + " error " + (ok ? 0 : e) + " " + p.x + "," + p.y);
    bool got = PeekMessageW(out m, IntPtr.Zero, 0x204, 0x204, 0); s.Append(" | down " + got + " pt " + m.pt.x + "," + m.pt.y + " time " + m.time + " now " + (uint)Environment.TickCount);
    got = PeekMessageW(out m, IntPtr.Zero, 0x205, 0x205, 0); s.Append(" | up " + got + " pt " + m.pt.x + "," + m.pt.y);
    Thread.Sleep(60); PeekMessageW(out m, IntPtr.Zero, 0x204, 0x204, 0); s.Append(" | after 60 ms pt " + m.pt.x + "," + m.pt.y);
    PeekMessageW(out m, IntPtr.Zero, 0x204, 0x204, 1); got = PeekMessageW(out m, IntPtr.Zero, 0x204, 0x204, 0); s.Append(" | once more " + got);
    while (PeekMessageW(out m, IntPtr.Zero, 0x205, 0x205, 1)) { }
    DestroyWindow(h); return s.ToString();
  }
  public static string Run() { string r = "";
    var t = new Thread(() => { r = "screen " + GetSystemMetrics(0) + "x" + GetSystemMetrics(1) + ", in front " + GetForegroundWindow() + "%0A" + Once("as it is") + "%0A" + Once("again");
      bool set = SetCursorPos(300, 200); r += "%0Aset " + set + "%0A" + Once("after a move") + "%0A" + Once("again"); }); t.Start(); t.Join(); return r; }
}
'@
Write-Host "::notice title=where a posted click is::$([P]::Run())"
