# The hands and eyes of the tests of the real panel (windows.mjs): one action for each call.
param([Parameter(Mandatory)][string]$What, [long]$A = 0, [long]$B = 0, [long]$C = 0, [long]$D = 0)
$ErrorActionPreference = 'Stop'

Add-Type @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

public static class Desk {
  [StructLayout(LayoutKind.Sequential)] struct Point { public int X, Y; }
  [StructLayout(LayoutKind.Sequential)] struct Rect { public int Left, Top, Right, Bottom; }

  // INPUT with its MOUSEINPUT, the largest of its union: apart, so it starts where a pointer can.
  [StructLayout(LayoutKind.Sequential)] struct Mouse {
    public int X, Y; public uint Data, Flags, Time; public IntPtr Extra;
  }
  [StructLayout(LayoutKind.Sequential)] struct Input { public uint Type; public Mouse Mouse; }
  // POINTER_INFO and POINTER_TOUCH_INFO.
  [StructLayout(LayoutKind.Sequential)] struct Pointer {
    public uint Type, Id, Frame, Flags; public IntPtr Device, Target;
    public Point Pixel, Himetric, PixelRaw, HimetricRaw;
    public uint Time, History; public int Data; public uint Keys; public ulong Performance; public int Change;
  }
  [StructLayout(LayoutKind.Sequential)] struct Contact {
    public Pointer Pointer; public uint Flags, Mask; public Rect Area, AreaRaw; public uint Orientation, Pressure;
  }

  [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr context);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll", SetLastError = true)] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll", SetLastError = true)] static extern bool GetCursorPos(out Point at);
  [DllImport("user32.dll", SetLastError = true)] static extern uint SendInput(uint count, Input[] inputs, int size);
  [DllImport("user32.dll", SetLastError = true)] static extern bool InitializeTouchInjection(uint count, uint mode);
  [DllImport("user32.dll", SetLastError = true)] static extern bool InjectTouchInput(uint count, [In] Contact[] contacts);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string kind, string title);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr size, StringBuilder text);

  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SendMessageTimeout(IntPtr window, uint message, IntPtr size, IntPtr value, uint flags, uint limit, out IntPtr answer);

  static void Check(bool done) { if (!done) throw new Win32Exception(Marshal.GetLastWin32Error()); }

  // Per monitor, version 2: points are physical pixels at any scale.
  public static void UsePixels() { SetProcessDpiAwarenessContext(new IntPtr(-4)); }

  public static string Cursor() { Point at; Check(GetCursorPos(out at)); return at.X + "," + at.Y; }

  public static long Foreground() { return GetForegroundWindow().ToInt64(); }

  public static bool Front(long window) {
    SetForegroundWindow(new IntPtr(window));
    return Foreground() == window;
  }

  public static string Text(long window) {
    IntPtr edit = FindWindowEx(new IntPtr(window), IntPtr.Zero, "Edit", null);
    if (edit == IntPtr.Zero) throw new Exception("this Notepad has no Edit control");
    var text = new StringBuilder(4096);
    SendMessage(edit, 0x000D, new IntPtr(text.Capacity), text); // WM_GETTEXT
    return text.ToString();
  }

  static void Button(uint flags) {
    var input = new[] { new Input { Mouse = new Mouse { Flags = flags } } };
    Check(SendInput(1, input, Marshal.SizeOf(typeof(Input))) == 1);
  }

  public static void Click(int x, int y) {
    Check(SetCursorPos(x, y));
    Thread.Sleep(50);
    Button(0x0002); // MOUSEEVENTF_LEFTDOWN
    Thread.Sleep(50);
    Button(0x0004); // MOUSEEVENTF_LEFTUP
  }

  static void Send(int x, int y, uint flags) {
    var contact = new Contact { Mask = 1 };
    contact.Pointer.Type = 2; // PT_TOUCH
    contact.Pointer.Flags = flags;
    contact.Pointer.Pixel = new Point { X = x, Y = y };
    contact.Area = new Rect { Left = x - 2, Top = y - 2, Right = x + 2, Bottom = y + 2 };
    Check(InjectTouchInput(1, new[] { contact }));
  }

  // Down at `from`, at `to` after `ms`, and up there. A finger that rests is told again and again:
  // Windows lifts one it does not hear of.
  public static void Finger(int from, int y, int to, int ms) {
    Check(InitializeTouchInjection(1, 3)); // TOUCH_FEEDBACK_NONE
    Send(from, y, 0x10006); // DOWN | INRANGE | INCONTACT
    int steps = Math.Max(1, ms / 16);
    for (int i = 1; i <= steps; i++) {
      Thread.Sleep(16);
      Send(from + (to - from) * i / steps, y, 0x20006); // UPDATE | INRANGE | INCONTACT
    }
    Send(to, y, 0x40000); // UP
  }

  // WM_SYSCOMMAND with SC_MONITORPOWER, to every window: 2 is off and -1 on. What it answers says
  // nothing of the displays, and a window that hangs is left out.
  static void Displays(int power) {
    IntPtr answer;
    SendMessageTimeout(new IntPtr(0xFFFF), 0x0112, new IntPtr(0xF170), new IntPtr(power), 0x0002, 200, out answer);
  }

  public static void ScreensOff() { Displays(2); }

  // Only something pressed wakes them for sure: the key 0xE8, which is nobody's. KEYBDINPUT lies
  // over MOUSEINPUT with its key in X and its flags in Y.
  public static void ScreensOn() {
    Displays(-1);
    var key = new[] {
      new Input { Type = 1, Mouse = new Mouse { X = 0xE8 } },
      new Input { Type = 1, Mouse = new Mouse { X = 0xE8, Y = 0x0002 } }, // KEYEVENTF_KEYUP
    };
    Check(SendInput(2, key, Marshal.SizeOf(typeof(Input))) == 2);
  }

  // A finger down for `ms`, with the displays switched off `after` ms from when it went down.
  public static void FingerScreensOff(int x, int y, int ms, int after) {
    var off = new Thread(() => { Thread.Sleep(after); ScreensOff(); });
    off.IsBackground = true;
    off.Start();
    Finger(x, y, x, ms);
    off.Join();
  }
}
'@
[Desk]::UsePixels()

switch ($What) {
  # Puts the window of the process $A in front, and says which one it is.
  'front' {
    $limit = (Get-Date).AddSeconds(20)
    while ((Get-Date) -lt $limit) {
      $window = (Get-Process -Id $A).MainWindowHandle.ToInt64()
      if ($window -ne 0 -and [Desk]::Front($window)) { return "$window" }
      Start-Sleep -Milliseconds 200
    }
    throw "the window of process $A did not come to the front"
  }
  'foreground' { "$([Desk]::Foreground())" }
  'text' { [Desk]::Text($A) }
  'cursor' { [Desk]::Cursor() }
  'click' { [Desk]::Click($A, $B) }
  'finger' { [Desk]::Finger($A, $B, $C, $D) }
  'finger-screens-off' { [Desk]::FingerScreensOff($A, $B, $C, $D) }
  'screens-off' { [Desk]::ScreensOff() }
  'screens-on' { [Desk]::ScreensOn() }
  'processes' {
    ConvertTo-Json -Compress @(Get-CimInstance Win32_Process | ForEach-Object {
      # The idle process has no date.
      $started = if ($_.CreationDate) { $_.CreationDate.ToUniversalTime().ToString('o') } else { '' }
      @{ pid = [int]$_.ProcessId; parent = [int]$_.ParentProcessId; name = $_.Name; started = $started } })
  }
  'ports' {
    ConvertTo-Json -Compress @(Get-NetTCPConnection -State Listen | ForEach-Object {
      @{ pid = [int]$_.OwningProcess; port = [int]$_.LocalPort } })
  }
  default { throw "unknown action: $What" }
}
