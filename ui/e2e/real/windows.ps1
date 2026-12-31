# The hands and eyes of the tests of the real panel (windows.mjs): one action for each call.
param([Parameter(Mandatory)][string]$What, [long]$A = 0, [long]$B = 0, [long]$C = 0, [long]$D = 0, [long]$E = 0, [long]$F = 0, [string]$Text = '')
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

  // DEVMODEW as a display uses it.
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Mode {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Device;
    public ushort Spec, Driver, Size, Extra; public uint Fields;
    public int X, Y; public uint Orientation, FixedOutput;
    public short Color, Duplex, YResolution, TrueType, Collate;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form;
    public ushort LogPixels; public uint Bits, Width, Height, Flags, Frequency;
    public uint IcmMethod, IcmIntent, Media, Dither, Reserved1, Reserved2, PanningWidth, PanningHeight;
  }

  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsW(string device, int mode, ref Mode found);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsW(ref Mode mode, uint flags);
  [DllImport("user32.dll", SetLastError = true)] static extern bool GetWindowRect(IntPtr window, out Rect area);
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

  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll", SetLastError = true)] static extern bool LockWorkStation();
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] static extern bool IsWindow(IntPtr window);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr window);
  [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr window);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr window, int how);
  [DllImport("user32.dll", SetLastError = true)] static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint how);

  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr window, uint which);
  [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr dialog, int id);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr window, StringBuilder title, int size);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr window, StringBuilder kind, int size);
  [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
  [DllImport("user32.dll", SetLastError = true)] static extern bool PostMessageW(IntPtr window, uint message, IntPtr size, IntPtr value);

  static void Check(bool done) { if (!done) throw new Win32Exception(Marshal.GetLastWin32Error()); }

  // Per monitor, version 2: points are physical pixels at any scale.
  public static void UsePixels() { SetProcessDpiAwarenessContext(new IntPtr(-4)); }

  static bool ModeOf(int which, out Mode mode) {
    mode = new Mode { Size = (ushort)Marshal.SizeOf(typeof(Mode)) };
    return EnumDisplaySettingsW(null, which, ref mode);
  }

  public static string Resolution() {
    Mode now;
    if (!ModeOf(-1, out now)) throw new Exception("the main display has no mode"); // ENUM_CURRENT_SETTINGS
    return "{\"width\":" + now.Width + ",\"height\":" + now.Height + "}";
  }

  // Only to a mode the display says it has, and for this session: nothing is written down.
  public static void SetResolution(int width, int height) {
    Mode mode;
    for (int i = 0; ModeOf(i, out mode); i++) {
      if (mode.Width != width || mode.Height != height) continue;
      int answer = ChangeDisplaySettingsW(ref mode, 0);
      if (answer != 0) throw new Exception("the display did not change: " + answer);
      return;
    }
    throw new Exception("the display has no mode of " + width + "x" + height);
  }

  public static string WindowSize(long window) {
    Rect area;
    Check(GetWindowRect(new IntPtr(window), out area));
    return "{\"x\":" + area.Left + ",\"y\":" + area.Top + ",\"width\":" + (area.Right - area.Left) + ",\"height\":" + (area.Bottom - area.Top) + "}";
  }

  public static string Cursor() { Point at; Check(GetCursorPos(out at)); return at.X + "," + at.Y; }

  public static long Foreground() { return GetForegroundWindow().ToInt64(); }

  public static bool Front(long window) {
    SetForegroundWindow(new IntPtr(window));
    return Foreground() == window;
  }

  public static string Text(long window) {
    IntPtr edit = FindWindowEx(new IntPtr(window), IntPtr.Zero, "Edit", null);
    if (edit == IntPtr.Zero) throw new Exception("this Notepad has no Edit control");
    return TextOf(edit);
  }

  static string TextOf(IntPtr edit) {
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

  // KEYBDINPUT lies over MOUSEINPUT with its key in X and its flags in Y.
  static void Key(int key, bool up) {
    var input = new[] { new Input { Type = 1, Mouse = new Mouse { X = key, Y = up ? 0x0002 : 0 } } }; // KEYEVENTF_KEYUP
    Check(SendInput(1, input, Marshal.SizeOf(typeof(Input))) == 1);
  }

  static void Tap(int key) { Key(key, false); Key(key, true); }

  // The keys of `codes`, scan codes, as a keyboard sends them: down in their order, and up from the last.
  // One over 0xFF is of those that go after 0xE0.
  public static void Chord(string codes) {
    int[] keys = Array.ConvertAll(codes.Split(','), int.Parse);
    foreach (int key in keys) Scan(key, 0);
    Array.Reverse(keys);
    foreach (int key in keys) Scan(key, 0x0002); // KEYEVENTF_KEYUP
  }

  static void Scan(int key, uint up) {
    uint flags = 0x0008 | up | (key > 0xFF ? 0x0001u : 0); // KEYEVENTF_SCANCODE, KEYEVENTF_EXTENDEDKEY
    var input = new[] { new Input { Type = 1, Mouse = new Mouse { X = (key & 0xFF) << 16, Y = (int)flags } } };
    Check(SendInput(1, input, Marshal.SizeOf(typeof(Input))) == 1);
    Thread.Sleep(30);
  }

  [DllImport("user32.dll", SetLastError = true)] static extern int GetKeyboardLayoutList(int size, IntPtr[] all);
  [DllImport("user32.dll")] static extern IntPtr GetKeyboardLayout(uint thread);
  [StructLayout(LayoutKind.Sequential)] struct Gui {
    public int Size, Flags; public IntPtr Active, Focus, Capture, Menu, Move, Caret; public Rect Area;
  }
  [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref Gui info);

  // The window that has the keys: that of WebView2, inside the one in front and of a thread of its own.
  static IntPtr Focused() {
    var info = new Gui(); info.Size = Marshal.SizeOf(typeof(Gui));
    return GetGUIThreadInfo(0, ref info) && info.Focus != IntPtr.Zero ? info.Focus : GetForegroundWindow();
  }

  static IntPtr LayoutOf(IntPtr window) { uint process; return GetKeyboardLayout(GetWindowThreadProcessId(window, out process)); }

  // The keyboards of the user, each with its language in the low half and its layout in the high one: that of Spain
  // is 040A0C0A, and Windows takes no other pair.
  static IntPtr[] Layouts() {
    var all = new IntPtr[GetKeyboardLayoutList(0, null)];
    Check(GetKeyboardLayoutList(all.Length, all) > 0);
    return all;
  }

  static string Named(IntPtr[] all) { return String.Join(", ", Array.ConvertAll(all, each => ((uint)each.ToInt64()).ToString("X8"))); }

  static IntPtr Loaded(string pair) {
    IntPtr found = IntPtr.Zero;
    Wait(() => (found = Array.Find(Layouts(), each => ((uint)each.ToInt64()).ToString("X8") == pair)) != IntPtr.Zero, 5000);
    if (found == IntPtr.Zero) throw new Exception("there is no keyboard " + pair + " among " + Named(Layouts()));
    return found;
  }

  // Puts the keyboard `pair` on what has the keys in `window`, which has to be in front, as the bar of
  // languages does: WM_INPUTLANGCHANGEREQUEST, which only takes one of the languages of the user.
  public static void Layout(long window, string pair) {
    ToFront(window);
    IntPtr layout = Loaded(pair), inner = Focused(), outer = new IntPtr(window);
    PostMessageW(inner, 0x0050, IntPtr.Zero, layout);
    if (!Wait(() => LayoutOf(inner) == layout, 5000)) {
      throw new Exception("the keyboard of " + Kind(inner.ToInt64()) + " is " + Named(new[] { LayoutOf(inner) }) + ", that of " + Kind(window) + ", " + Named(new[] { LayoutOf(outer) }) + ", and not " + pair + ", of " + Named(Layouts()));
    }
  }

  // Only something pressed wakes them for sure: the key 0xE8, which is nobody's.
  public static void ScreensOn() {
    Displays(-1);
    Tap(0xE8);
  }

  static bool Wait(Func<bool> done, int ms) {
    var clock = System.Diagnostics.Stopwatch.StartNew();
    while (!done()) {
      if (clock.ElapsedMilliseconds > ms) return false;
      Thread.Sleep(10);
    }
    return true;
  }

  // As Date.now() of JavaScript.
  static long Now() { return (DateTime.UtcNow - new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc)).Ticks / 10000; }

  static string Kind(long window) {
    var kind = new StringBuilder(256);
    GetClassNameW(new IntPtr(window), kind, kind.Capacity);
    return kind.ToString();
  }

  static void WaitForFront(string what, Func<bool> done, int ms) {
    if (!Wait(done, ms)) throw new Exception(what + "; in front there is a window " + Kind(Foreground()));
  }

  // Windows only lets whoever pressed something last choose the window in front: the key is nobody's.
  public static void ToFront(long window) {
    IntPtr handle = new IntPtr(window);
    if (!IsWindow(handle)) throw new Exception("there is no window " + window);
    if (IsIconic(handle)) ShowWindow(handle, 9); // SW_RESTORE
    WaitForFront("the window " + window + " did not come to the front", () => {
      if (Foreground() == window) return true;
      Tap(0xE8);
      SetForegroundWindow(handle);
      return Wait(() => Foreground() == window, 100);
    }, 10000);
  }

  public static void Glance(long other, long back, int ms) {
    ToFront(other);
    Thread.Sleep(ms);
    ToFront(back);
  }

  // At three quarters of its width: after the icons of the programs, and before those of the tray.
  public static void ClickTaskbar() {
    IntPtr bar = FindWindowEx(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null);
    if (bar == IntPtr.Zero) throw new Exception("there is no taskbar");
    Rect area;
    Check(GetWindowRect(bar, out area));
    Click(area.Left + (area.Right - area.Left) * 3 / 4, (area.Top + area.Bottom) / 2);
    WaitForFront("the taskbar did not come to the front", () => Foreground() == bar.ToInt64(), 5000);
  }

  public static void ShowDesktop() {
    Key(0x5B, false); // VK_LWIN
    try { Tap(0x44); } finally { Key(0x5B, true); }
    WaitForFront("the desktop did not come to the front", () => {
      string kind = Kind(Foreground());
      return kind == "Progman" || kind == "WorkerW";
    }, 10000);
  }

  static bool StartIsOpen() { return Kind(Foreground()) == "Windows.UI.Core.CoreWindow"; }

  public static void OpenStart() {
    Tap(0x5B); // VK_LWIN
    WaitForFront("the Start menu did not open", StartIsOpen, 10000);
  }

  public static void CloseStart() {
    Tap(0x1B); // VK_ESCAPE
    WaitForFront("the Start menu did not close", () => !StartIsOpen(), 5000);
  }

  public static string AltTab(int ms) {
    long down = Now(), up;
    Key(0x12, false); // VK_MENU
    try {
      Tap(0x09); // VK_TAB
      Thread.Sleep(ms);
      up = Now();
    } finally { Key(0x12, true); }
    return "{\"from\":" + down + ",\"to\":" + up + "}";
  }

  public static bool KeyDown(int key) { return (GetAsyncKeyState(key) & 0x8000) != 0; }

  // One that has just ended has no name.
  static string ProgramOf(uint process) {
    try { if (process != 0) return System.Diagnostics.Process.GetProcessById((int)process).ProcessName.ToLowerInvariant() + ".exe"; } catch (Exception) { }
    return "";
  }

  // Every window in view, the one on top first, a line each.
  public static string AllWindows() {
    var all = new StringBuilder();
    IntPtr window = IntPtr.Zero;
    while ((window = FindWindowEx(IntPtr.Zero, window, null, null)) != IntPtr.Zero) {
      if (!IsWindowVisible(window)) continue;
      uint process;
      GetWindowThreadProcessId(window, out process);
      Rect area;
      GetWindowRect(window, out area);
      all.AppendLine(window.ToInt64() + (window == GetForegroundWindow() ? " (in front)" : "") + ": " + Kind(window.ToInt64()) + ", of " + ProgramOf(process) + " " + process
        + ", at " + area.Left + "," + area.Top + " to " + area.Right + "," + area.Bottom);
    }
    return all.ToString();
  }

  // What there is inside a window, a line each, with its number.
  static void Inside(IntPtr window, string margin, StringBuilder all) {
    IntPtr child = IntPtr.Zero;
    while ((child = FindWindowEx(window, child, null, null)) != IntPtr.Zero) {
      all.AppendLine(margin + Kind(child.ToInt64()) + " " + GetWindowLongW(child, -12)); // GWL_ID
      Inside(child, margin + "  ", all);
    }
  }

  // One line for each window that comes to the front, for `seconds` at most.
  public static void WatchFront(int seconds) {
    var clock = System.Diagnostics.Stopwatch.StartNew();
    long last = -1;
    while (clock.Elapsed.TotalSeconds < seconds) {
      long window = Foreground();
      if (window != last) {
        last = window;
        long at = Now();
        uint process;
        GetWindowThreadProcessId(new IntPtr(window), out process);
        string program = ProgramOf(process);
        Console.WriteLine("{\"at\":" + at + ",\"hwnd\":\"" + window + "\",\"pid\":" + process + ",\"program\":\"" + program + "\",\"kind\":\"" + Kind(window).Replace("\\", "\\\\").Replace("\"", "\\\"") + "\"}");
      }
      Thread.Sleep(10);
    }
  }

  static System.Collections.Generic.List<long> Folders() {
    var found = new System.Collections.Generic.List<long>();
    IntPtr window = IntPtr.Zero;
    while ((window = FindWindowEx(IntPtr.Zero, window, "CabinetWClass", null)) != IntPtr.Zero) {
      if (IsWindowVisible(window)) found.Add(window.ToInt64());
    }
    return found;
  }

  // The window that was not there before: those of whoever uses this computer are left alone.
  public static long OpenFolder() {
    var before = Folders();
    System.Diagnostics.Process.Start("explorer.exe", Environment.GetFolderPath(Environment.SpecialFolder.Windows));
    long opened = 0;
    if (!Wait(() => (opened = Folders().Find(one => !before.Contains(one))) != 0, 15000)) throw new Exception("no folder opened");
    try { ToFront(opened); } catch (Exception) { CloseWindow(opened); throw; }
    return opened;
  }

  public static void CloseWindow(long window) {
    IntPtr handle = new IntPtr(window);
    if (!IsWindow(handle)) return;
    Check(PostMessageW(handle, 0x0010, IntPtr.Zero, IntPtr.Zero)); // WM_CLOSE
    if (!Wait(() => !IsWindow(handle), 5000)) throw new Exception("the window " + window + " did not close");
  }

  // The dialogs `process` shows, the one on top first.
  static System.Collections.Generic.List<IntPtr> Dialogs(long process) {
    var found = new System.Collections.Generic.List<IntPtr>();
    IntPtr window = IntPtr.Zero;
    while ((window = FindWindowEx(IntPtr.Zero, window, "#32770", null)) != IntPtr.Zero) {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      if (owner == process && IsWindowVisible(window)) found.Add(window);
    }
    return found;
  }

  // Where a file dialog takes a path, found by number, the same in every language: cmb13, a list with
  // its box inside, or edt1, a box alone. One to save has neither: SavedBox. Zero if this is not a file
  // dialog, or not yet.
  static IntPtr PathBox(IntPtr dialog) {
    IntPtr list = GetDlgItem(dialog, 0x047C);
    if (list == IntPtr.Zero) {
      IntPtr alone = GetDlgItem(dialog, 0x0480);
      return alone != IntPtr.Zero ? alone : SavedBox(dialog);
    }
    IntPtr inner = FindWindowEx(list, IntPtr.Zero, "ComboBox", null);
    return FindWindowEx(inner == IntPtr.Zero ? list : inner, IntPtr.Zero, "Edit", null);
  }

  // A dialog to save draws its own things, and its name goes in a list with a box inside, in one of the
  // frames of that drawing. The list of kinds of file, in another, has no box.
  static IntPtr SavedBox(IntPtr dialog) {
    // Inside no window, FindWindowEx would look at the whole desktop.
    IntPtr view = FindWindowEx(dialog, IntPtr.Zero, "DUIViewWndClassName", null);
    if (view == IntPtr.Zero) return view;
    IntPtr drawing = FindWindowEx(view, IntPtr.Zero, "DirectUIHWND", null);
    if (drawing == IntPtr.Zero) return drawing;
    IntPtr frame = IntPtr.Zero;
    while ((frame = FindWindowEx(drawing, frame, "FloatNotifySink", null)) != IntPtr.Zero) {
      IntPtr list = FindWindowEx(frame, IntPtr.Zero, "ComboBox", null);
      IntPtr box = list == IntPtr.Zero ? list : FindWindowEx(list, IntPtr.Zero, "Edit", null);
      if (box != IntPtr.Zero) return box;
    }
    return IntPtr.Zero;
  }

  public static string FileDialog(long process) {
    IntPtr dialog = IntPtr.Zero;
    if (!Wait(() => {
      dialog = Dialogs(process).Find(one => PathBox(one) != IntPtr.Zero);
      return dialog != IntPtr.Zero;
    }, 15000)) {
      var said = new StringBuilder("process " + process + " opened no file dialog. The windows there are:\n" + AllWindows());
      foreach (IntPtr one in Dialogs(process)) {
        said.AppendLine("Inside " + one.ToInt64() + ":");
        Inside(one, "  ", said);
      }
      throw new Exception(said.ToString());
    }
    IntPtr owner = GetWindow(dialog, 4); // GW_OWNER
    return "{\"hwnd\":\"" + dialog.ToInt64() + "\",\"owner\":\"" + owner.ToInt64() + "\"}";
  }

  // What a dialog says of itself, a line each: its title, and its button that accepts.
  public static string DialogTexts(long window) {
    IntPtr dialog = new IntPtr(window);
    return TextOf(dialog) + "\n" + TextOf(GetDlgItem(dialog, 1)); // IDOK
  }

  // As its button that accepts does, whatever it says. One that is still getting ready may not hear
  // the first, so it is told again.
  public static void PickFile(long window, string path) {
    IntPtr dialog = new IntPtr(window);
    IntPtr box = PathBox(dialog);
    if (box == IntPtr.Zero) throw new Exception("the window " + window + " is not a file dialog");
    string written = "";
    for (int i = 0; i < 10; i++) {
      SendMessage(box, 0x000C, IntPtr.Zero, new StringBuilder(path)); // WM_SETTEXT
      written = TextOf(box);
      if (written == path) PostMessageW(dialog, 0x0111, new IntPtr(1), GetDlgItem(dialog, 1)); // WM_COMMAND, IDOK
      if (Wait(() => !IsWindow(dialog), 1000)) return;
    }
    throw new Exception("the file dialog did not take " + path + "; its box says " + written);
  }

  // One may be over another, and that one goes first.
  public static void CloseDialogs(long process) {
    bool closed = Wait(() => {
      var open = Dialogs(process);
      if (open.Count == 0) return true;
      PostMessageW(open[0], 0x0010, IntPtr.Zero, IntPtr.Zero); // WM_CLOSE
      Wait(() => !IsWindow(open[0]), 1000);
      return false;
    }, 10000);
    if (!closed) throw new Exception("a dialog of process " + process + " did not close");
  }

  // Windows gives them from the top down.
  public static bool Above(long window, long other) {
    IntPtr next = new IntPtr(window);
    while ((next = GetWindow(next, 2)) != IntPtr.Zero) { // GW_HWNDNEXT
      if (next.ToInt64() == other) return true;
    }
    return false;
  }

  public static void LockSession() { Check(LockWorkStation()); }

  // The first window of `process` with this class, or the visible one with this title. A minimized one is visible.
  static IntPtr WindowOf(long process, string kind, string title) {
    IntPtr window = IntPtr.Zero;
    while ((window = FindWindowEx(IntPtr.Zero, window, kind, title)) != IntPtr.Zero) {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      if (owner == process && (title == null || IsWindowVisible(window))) return window;
    }
    throw new Exception("process " + process + " has no window " + (kind ?? title));
  }

  public static long Panel(long process) { return WindowOf(process, null, "Plinth").ToInt64(); }

  // `Panel` only finds it in view. Hidden, it is told from any other window of the process by its class, the one Tauri gives.
  public static bool PanelIsVisible(long process) {
    IntPtr window = IntPtr.Zero;
    while ((window = FindWindowEx(IntPtr.Zero, window, "Tauri Window", "Plinth")) != IntPtr.Zero) {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      if (owner == process) return IsWindowVisible(window);
    }
    throw new Exception("process " + process + " has no panel, in view or hidden");
  }

  static string TitleOf(IntPtr window) {
    var title = new StringBuilder(256);
    GetWindowTextW(window, title, title.Capacity);
    return title.ToString();
  }

  // The window of the settings, whose title is of the language Plinth speaks: the one in view of the class Tauri gives that is not
  // the panel, or the one called `title` if there is one. It is waited for: it is only seen once it has its size.
  public static long Settings(long process, string title) {
    IntPtr found = IntPtr.Zero;
    Wait(() => {
      IntPtr window = IntPtr.Zero;
      while ((window = FindWindowEx(IntPtr.Zero, window, "Tauri Window", null)) != IntPtr.Zero) {
        uint owner;
        GetWindowThreadProcessId(window, out owner);
        if (owner != process || !IsWindowVisible(window)) continue;
        string called = TitleOf(window);
        if (title == "" ? called != "Plinth" : called == title) { found = window; return true; }
      }
      return false;
    }, 5000);
    if (found == IntPtr.Zero) throw new Exception("process " + process + " has no window of the settings in view " + title);
    return found.ToInt64();
  }

  public static bool Minimized(long window) {
    if (!IsWindow(new IntPtr(window))) throw new Exception("there is no window " + window);
    return IsIconic(new IntPtr(window));
  }

  // As dragging its corner does: SWP_NOMOVE, SWP_NOZORDER and SWP_NOACTIVATE.
  public static void Resize(long window, int width, int height) {
    Check(SetWindowPos(new IntPtr(window), IntPtr.Zero, 0, 0, width, height, 0x0002 | 0x0004 | 0x0010));
  }

  // Puts the window there, without the focus and behind what it was behind: SWP_NOZORDER and
  // SWP_NOACTIVATE. Then looks at it for `ms`, or until somebody moves it, and says where it is and
  // when it was moved: the time since it was put there, in `after`, and as Date.now(), in `at`.
  public static string Put(long window, int x, int y, int width, int height, int ms) {
    IntPtr handle = new IntPtr(window);
    Check(SetWindowPos(handle, IntPtr.Zero, x, y, width, height, 0x0004 | 0x0010));
    var clock = System.Diagnostics.Stopwatch.StartNew();
    // A window may not take the size it is given.
    string put = WindowSize(window), now = put;
    bool moved = Wait(() => (now = WindowSize(window)) != put, ms);
    string when = moved ? "\"after\":" + clock.ElapsedMilliseconds + ",\"at\":" + Now() : "\"after\":null,\"at\":null";
    return "{\"put\":" + put + ",\"now\":" + now + "," + when + "}";
  }

  // The main display takes another size, and then what Put does, from the same process. Says too when it was
  // about to change, in `changing`: Windows tells the programs from then on, and before it has done.
  public static string PutResized(long window, int x, int y, int width, int height, int ms, string size) {
    int[] to = Array.ConvertAll(size.Split('x'), int.Parse);
    long changing = Now();
    SetResolution(to[0], to[1]);
    return "{\"changing\":" + changing + "," + Put(window, x, y, width, height, ms).Substring(1);
  }

  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point at);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr window, uint which);
  [DllImport("user32.dll", SetLastError = true)] static extern bool SystemParametersInfoW(uint what, uint value, IntPtr extra, uint how);
  [DllImport("user32.dll", SetLastError = true, EntryPoint = "SystemParametersInfoW")] static extern bool ReadParameter(uint what, uint value, out int found, uint how);

  // Drags the window by its title with the mouse until its corner is at `x`,`y`, holds it there for `hold`, drops it, and
  // looks at it for `ms` more. Gives where it was `held`, whether it `strayed` meanwhile, and then what Put gives.
  // It is seen where it goes, whatever this Windows does: with only its outline drawn it would not be there yet.
  public static string Drag(long window, int x, int y, int hold, int ms) {
    IntPtr handle = new IntPtr(window);
    ToFront(window);
    Rect area;
    Check(GetWindowRect(handle, out area));
    var from = new Point { X = (area.Left + area.Right) / 2, Y = area.Top + 15 };
    IntPtr under = GetAncestor(WindowFromPoint(from), 2); // GA_ROOT
    if (under != handle) throw new Exception("over the title of the window " + window + " there is a window " + Kind(under.ToInt64()));
    int whole;
    Check(ReadParameter(0x0026, 0, out whole, 0)); // SPI_GETDRAGFULLWINDOWS
    Check(SystemParametersInfoW(0x0025, 1, IntPtr.Zero, 0)); // SPI_SETDRAGFULLWINDOWS
    string held, now;
    bool strayed;
    try {
      Check(SetCursorPos(from.X, from.Y));
      Thread.Sleep(50);
      Button(0x0002); // MOUSEEVENTF_LEFTDOWN
      try {
        for (int i = 1; i <= 20; i++) {
          Thread.Sleep(15);
          Check(SetCursorPos(from.X + (x - area.Left) * i / 20, from.Y + (y - area.Top) * i / 20));
        }
        Rect at = area;
        if (!Wait(() => GetWindowRect(handle, out at) && at.Left == x && at.Top == y, 2000)) {
          throw new Exception("the window did not follow the mouse to " + x + "," + y + ": it is at " + at.Left + "," + at.Top);
        }
        held = WindowSize(window);
        strayed = Wait(() => WindowSize(window) != held, hold);
      } finally { Button(0x0004); } // MOUSEEVENTF_LEFTUP
    } finally { SystemParametersInfoW(0x0025, (uint)whole, IntPtr.Zero, 0); }
    var clock = System.Diagnostics.Stopwatch.StartNew();
    now = held;
    bool moved = Wait(() => (now = WindowSize(window)) != held, ms);
    string after = moved ? clock.ElapsedMilliseconds.ToString() : "null";
    return "{\"held\":" + held + ",\"strayed\":" + (strayed ? "true" : "false") + ",\"now\":" + now + ",\"after\":" + after + "}";
  }

  [DllImport("user32.dll", SetLastError = true)] static extern int GetWindowLongW(IntPtr window, int which);
  [DllImport("user32.dll", SetLastError = true)] static extern int SetWindowLongW(IntPtr window, int which, int value);

  // Without its title, and with a border to size it by: WS_CAPTION and WS_THICKFRAME of GWL_STYLE.
  // SWP_FRAMECHANGED, with SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER and SWP_NOACTIVATE.
  public static void Bare(long window) {
    IntPtr handle = new IntPtr(window);
    int style = (GetWindowLongW(handle, -16) & ~0x00C00000) | 0x00040000;
    SetWindowLongW(handle, -16, style);
    if (GetWindowLongW(handle, -16) != style) throw new Exception("the window " + window + " keeps its title");
    Check(SetWindowPos(handle, IntPtr.Zero, 0, 0, 0, 0, 0x0020 | 0x0001 | 0x0002 | 0x0004 | 0x0010));
  }

  // Always on top: HWND_TOPMOST with SWP_NOMOVE, SWP_NOSIZE and SWP_NOACTIVATE.
  public static void Pin(long window) {
    Check(SetWindowPos(new IntPtr(window), new IntPtr(-1), 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010));
  }

  public static long Taskbar() {
    IntPtr bar = FindWindowEx(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null);
    if (bar == IntPtr.Zero) throw new Exception("there is no taskbar");
    return bar.ToInt64();
  }

  // Neither gives the focus to anybody: SW_SHOWMINNOACTIVE and SW_SHOWNOACTIVATE.
  public static void Minimize(long window, bool minimized) {
    ShowWindow(new IntPtr(window), minimized ? 7 : 4);
    if (Minimized(window) != minimized) {
      throw new Exception("the window " + window + (minimized ? " was not minimized" : " was not restored"));
    }
  }

  // SW_SHOWMAXIMIZED and SW_RESTORE, as the button of its title does.
  public static void Maximize(long window, bool maximized) {
    ShowWindow(new IntPtr(window), maximized ? 3 : 9);
    if (IsZoomed(new IntPtr(window)) != maximized) {
      throw new Exception("the window " + window + (maximized ? " was not maximized" : " was not restored"));
    }
  }

  // The next window called `title` of the class Tauri gives that the Plinth `process` opens: a line once it is being looked
  // for, and one for each thing that changes in it for `ms` since it is in view, with whether it is and where.
  public static void WatchOpening(long process, string title, int ms) {
    Console.WriteLine("{\"at\":" + Now() + "}");
    IntPtr window = IntPtr.Zero;
    string last = null;
    long end = Now() + 30000;
    bool seen = false;
    while (Now() < end) {
      if (window == IntPtr.Zero) {
        IntPtr next = IntPtr.Zero;
        while ((next = FindWindowEx(IntPtr.Zero, next, "Tauri Window", title)) != IntPtr.Zero) {
          uint owner;
          GetWindowThreadProcessId(next, out owner);
          if (owner == process) window = next;
        }
      }
      if (window != IntPtr.Zero) {
        bool visible = IsWindowVisible(window);
        string now = "\"visible\":" + (visible ? "true" : "false") + ",\"place\":" + WindowSize(window.ToInt64());
        if (now != last) Console.WriteLine("{\"at\":" + Now() + "," + now + "}");
        last = now;
        if (visible && !seen) { seen = true; end = Now() + ms; }
      }
      Thread.Sleep(2);
    }
  }

  // WM_WTSSESSION_CHANGE to the hidden window of the Plinth `process`, as Windows sends it.
  public static void TellSession(long process, int what) {
    IntPtr window = WindowOf(process, "PlinthScreenWatcher", null);
    IntPtr session = new IntPtr(System.Diagnostics.Process.GetProcessById((int)process).SessionId);
    IntPtr answer;
    if (SendMessageTimeout(window, 0x02B1, new IntPtr(what), session, 0x0002, 5000, out answer) == IntPtr.Zero) throw new Exception("that Plinth does not answer");
  }

  // A finger down for `ms`, with `act` done `after` ms from when it went down.
  static void FingerAnd(int x, int y, int ms, int after, Action act) {
    Exception failed = null;
    var other = new Thread(() => {
      Thread.Sleep(after);
      try { act(); } catch (Exception e) { failed = e; }
    });
    other.IsBackground = true;
    other.Start();
    Finger(x, y, x, ms);
    other.Join();
    if (failed != null) throw failed;
  }

  public static void FingerScreensOff(int x, int y, int ms, int after) {
    FingerAnd(x, y, ms, after, ScreensOff);
  }

  public static void FingerTellSession(int x, int y, int ms, int after, long process, int what) {
    FingerAnd(x, y, ms, after, () => TellSession(process, what));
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
  'to-front' { [Desk]::ToFront($A) }
  'glance' { [Desk]::Glance($A, $B, $C) }
  'click-taskbar' { [Desk]::ClickTaskbar() }
  'show-desktop' { [Desk]::ShowDesktop() }
  'open-start' { [Desk]::OpenStart() }
  'close-start' { [Desk]::CloseStart() }
  'alt-tab' { [Desk]::AltTab($A) }
  'layout' { [Desk]::Layout($A, $Text) }
  # Adds the language $Text, with its keyboard, to those of the user; or one more keyboard to one they have, as
  # `en-US/0409:00020409`. Says the ones there were, for `languages-back`.
  'language-add' {
    $all = Get-WinUserLanguageList
    @($all | ForEach-Object { $_.LanguageTag }) -join ','
    $tag, $keyboard = $Text.Split('/')
    if ($keyboard) { ($all | Where-Object LanguageTag -eq $tag).InputMethodTips.Add($keyboard) } else { $all.Add($tag) }
    Set-WinUserLanguageList $all -Force -WarningAction SilentlyContinue
  }
  'languages-back' {
    $first, $rest = $Text.Split(',')
    $all = New-WinUserLanguageList $first
    foreach ($tag in $rest) { $all.Add($tag) }
    Set-WinUserLanguageList $all -Force -WarningAction SilentlyContinue
  }
  'chord' { [Desk]::Chord($Text) }
  'key-down' { "$([Desk]::KeyDown($A))" }
  'open-folder' { "$([Desk]::OpenFolder())" }
  # Takes back from the Recycle Bin what was in the path $Text, as `Restore` of its menu does: by its name for the
  # system, which is the same in every language. The bin may take a moment to list it.
  'undelete' {
    $folder, $name = (Split-Path -Parent $Text), (Split-Path -Leaf $Text)
    $bin = (New-Object -ComObject Shell.Application).NameSpace(10)
    $limit = (Get-Date).AddSeconds(10)
    while (-not (Test-Path -LiteralPath $Text)) {
      if ((Get-Date) -gt $limit) { throw "$Text did not come back from the Recycle Bin" }
      $there = @($bin.Items() | Where-Object {
        $_.ExtendedProperty('System.Recycle.DeletedFrom') -eq $folder -and $_.Name -eq $name })
      if ($there.Count -gt 0) { $there[0].InvokeVerb('undelete') }
      Start-Sleep -Milliseconds 500
    }
  }
  'all-windows' { [Desk]::AllWindows() }
  # Asked of the Explorer that has the folder, so that the window is its own: asked of the shell here, it
  # would be of this PowerShell, and close with it.
  'open-properties' {
    $window = @((New-Object -ComObject Shell.Application).Windows() | Where-Object { [long]$_.HWND -eq $A })[0]
    if (-not $window) { throw "the Explorer has no folder in the window $A" }
    $file = $window.Document.Folder.ParseName('explorer.exe')
    if (-not $file) { throw "the folder in the window $A, $($window.LocationURL), has no explorer.exe" }
    $file.InvokeVerb('properties')
  }
  'close-window' { [Desk]::CloseWindow($A) }
  'file-dialog' { [Desk]::FileDialog($A) }
  'dialog-texts' {
    $title, $accept = [Desk]::DialogTexts($A).Split("`n")
    # In ASCII, so no accent is lost on the way out.
    $texts = ConvertTo-Json -Compress @{ title = $title; accept = $accept }
    [regex]::Replace($texts, '[^\x00-\x7F]', { param($sign) '\u{0:x4}' -f [int][char]$sign.Value })
  }
  'pick-file' { [Desk]::PickFile($A, $Text) }
  'close-dialogs' { [Desk]::CloseDialogs($A) }
  'is-above' { "$([Desk]::Above($A, $B))" }
  'watch-front' { [Desk]::WatchFront($A) }
  'foreground' { "$([Desk]::Foreground())" }
  # In UTF-8: the console of Windows has an ñ of its own.
  'text' {
    [Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
    [Desk]::Text($A)
  }
  'cursor' { [Desk]::Cursor() }
  'click' { [Desk]::Click($A, $B) }
  'finger' { [Desk]::Finger($A, $B, $C, $D) }
  'finger-screens-off' { [Desk]::FingerScreensOff($A, $B, $C, $D) }
  'finger-tell-session' { [Desk]::FingerTellSession($A, $B, $C, $D, $E, $F) }
  'resolution' { [Desk]::Resolution() }
  'set-resolution' { [Desk]::SetResolution($A, $B) }
  'monitor-names' {
    # Windows fails when no monitor says anything: here that is an empty list.
    $monitors = @(Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorID -ErrorAction SilentlyContinue | Where-Object Active)
    $names = @($monitors | ForEach-Object { (-join [char[]]@($_.UserFriendlyName | Where-Object { $_ })).Trim() } | Where-Object { $_ })
    ConvertTo-Json -Compress -InputObject $names
  }
  'window-size' { [Desk]::WindowSize($A) }
  'resize' { [Desk]::Resize($A, $B, $C) }
  'put' { [Desk]::Put($A, $B, $C, $D, $E, $F) }
  'put-resized' { [Desk]::PutResized($A, $B, $C, $D, $E, $F, $Text) }
  'drag' { [Desk]::Drag($A, $B, $C, $D, $E) }
  'bare' { [Desk]::Bare($A) }
  'pin' { [Desk]::Pin($A) }
  'taskbar' { "$([Desk]::Taskbar())" }
  'screens-off' { [Desk]::ScreensOff() }
  'screens-on' { [Desk]::ScreensOn() }
  'panel' { "$([Desk]::Panel($A))" }
  'panel-visible' { "$([Desk]::PanelIsVisible($A))" }
  'settings-window' { "$([Desk]::Settings($A, $Text))" }
  'minimize' { [Desk]::Minimize($A, $true) }
  'restore' { [Desk]::Minimize($A, $false) }
  'maximize' { [Desk]::Maximize($A, $true) }
  'unmaximize' { [Desk]::Maximize($A, $false) }
  'watch-opening' { [Desk]::WatchOpening($A, $Text, $B) }
  'minimized' { "$([Desk]::Minimized($A))" }
  'lock-session' { [Desk]::LockSession() }
  'tell-session' { [Desk]::TellSession($A, $B) }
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
