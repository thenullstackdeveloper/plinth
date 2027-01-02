# Looks at a running Plinth from outside for measure.mjs, and says what it costs, as JSON. It sends
# no input, moves no mouse and never asks for the focus. With -Hidden it minimizes that Plinth first.
param(
  [Parameter(Mandatory)][int]$Plinth,
  [Parameter(Mandatory)][string]$Webview,
  [Parameter(Mandatory)][int]$Seconds,
  [Parameter(Mandatory)][string]$Out,
  [string]$Display,
  [switch]$Hidden
)
$ErrorActionPreference = 'Stop'

Add-Type -ReferencedAssemblies System.Drawing @'
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

public static class Look {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  delegate bool Each(IntPtr window, IntPtr data);
  [DllImport("user32.dll")] static extern bool SetProcessDpiAwarenessContext(IntPtr context);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr data);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr window, int how);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr window);
  [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr device, uint flags);
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, int process);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
  [DllImport("kernel32.dll")] static extern IntPtr GetCurrentThread();
  [DllImport("kernel32.dll")] static extern bool QueryProcessCycleTime(IntPtr process, out ulong cycles);
  [DllImport("kernel32.dll")] static extern bool QueryThreadCycleTime(IntPtr thread, out ulong cycles);

  // The cycles of the processor the process has had so far, or -1 if Windows does not say.
  public static double Cycles(int process) {
    IntPtr handle = OpenProcess(0x1000, false, process); // PROCESS_QUERY_LIMITED_INFORMATION
    if (handle == IntPtr.Zero) return -1;
    try {
      ulong cycles;
      return QueryProcessCycleTime(handle, out cycles) ? (double)cycles : -1;
    } finally { CloseHandle(handle); }
  }

  // How many of them one core gives in a millisecond: the most that a busy thread had, since another may have
  // had the core for some of the time.
  public static double CyclesPerMs() {
    double most = 0;
    for (int turn = 0; turn < 10; turn++) {
      ulong before, after;
      if (!QueryThreadCycleTime(GetCurrentThread(), out before)) return 0;
      var clock = System.Diagnostics.Stopwatch.StartNew();
      while (clock.Elapsed.TotalMilliseconds < 20) { }
      double ms = clock.Elapsed.TotalMilliseconds;
      if (!QueryThreadCycleTime(GetCurrentThread(), out after)) return 0;
      most = Math.Max(most, (after - before) / ms);
    }
    return most;
  }

  // Per monitor, version 2: the window in physical pixels, at any scale.
  public static void UsePixels() { SetProcessDpiAwarenessContext(new IntPtr(-4)); }

  // The panel of the process, or zero while it has none.
  public static IntPtr Panel(int process) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((window, data) => {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      var title = new StringBuilder(100);
      GetWindowText(window, title, title.Capacity);
      if (owner != process || !IsWindowVisible(window) || title.ToString() != "Plinth") return true;
      found = window;
      return false;
    }, IntPtr.Zero);
    return found;
  }

  // What the window draws, whatever lies over it. False if it is one flat colour: nothing drawn.
  public static bool Picture(IntPtr window, string path) {
    Rect rect;
    GetWindowRect(window, out rect);
    using (var picture = new Bitmap(rect.Right - rect.Left, rect.Bottom - rect.Top, PixelFormat.Format32bppArgb)) {
      using (var graphics = Graphics.FromImage(picture)) {
        IntPtr device = graphics.GetHdc();
        PrintWindow(window, device, 2); // PW_RENDERFULLCONTENT
        graphics.ReleaseHdc(device);
      }
      var all = new Rectangle(0, 0, picture.Width, picture.Height);
      var data = picture.LockBits(all, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
      var bytes = new byte[data.Stride * data.Height];
      Marshal.Copy(data.Scan0, bytes, 0, bytes.Length);
      picture.UnlockBits(data);
      bool flat = true;
      for (int i = 4; i < bytes.Length && flat; i += 4)
        flat = bytes[i] == bytes[0] && bytes[i + 1] == bytes[1] && bytes[i + 2] == bytes[2];
      if (flat) return false;
      File.WriteAllBytes(path + ".bgra", bytes);
      picture.Save(path + ".png", ImageFormat.Png);
      return true;
    }
  }

  // SW_SHOWMINNOACTIVE: nobody gets the focus.
  public static void Minimize(IntPtr window) { ShowWindow(window, 7); }

  public static int[] Size(IntPtr window) {
    Rect rect;
    GetWindowRect(window, out rect);
    return new[] { rect.Right - rect.Left, rect.Bottom - rect.Top };
  }
}
'@
[Look]::UsePixels()

# Plinth and the WebView2 processes that keep their data in its folder, with those under them. The
# user's own Plinth has a WebView2 too, in another folder.
function Get-Measured {
  $all = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'")
  $found = @($all | Where-Object { $_.CommandLine -and $_.CommandLine.IndexOf($Webview, [StringComparison]::OrdinalIgnoreCase) -ge 0 } | ForEach-Object { $_.ProcessId })
  do {
    $more = @($all | Where-Object { $_.ParentProcessId -in $found -and $_.ProcessId -notin $found } | ForEach-Object { $_.ProcessId })
    $found += $more
  } while ($more)
  if (-not $found) { throw "Plinth has no WebView2 in $Webview" }
  @($Plinth) + $found
}

# The processor time of each process so far, in milliseconds: from the cycles it has had, if Windows says them
# ($perMs, how many there are in one). Otherwise from its time, which Windows counts in steps of 15.6 ms and only
# for whoever runs when one ends, so a short measure of something cheap can give none.
function Get-Cpu([int[]]$Ids) {
  $times = @{}
  if ($perMs -gt 0) {
    foreach ($id in $Ids) {
      $cycles = [Look]::Cycles($id)
      if ($cycles -ge 0) { $times[$id] = $cycles / $perMs }
    }
    return $times
  }
  Get-Process -Id $Ids -ErrorAction SilentlyContinue | ForEach-Object { $times[$_.Id] = $_.TotalProcessorTime.TotalMilliseconds }
  $times
}

# What the processes use of the graphics card now, in %, or nothing where Windows does not say. The
# names of this class are the same in every language, unlike those of the counters.
function Get-Gpu([int[]]$Ids) {
  try {
    $engines = @(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction Stop |
      Where-Object { $_.Name -match '^pid_(\d+)_' -and [int]$Matches[1] -in $Ids })
    if ($engines) { ($engines | Measure-Object UtilizationPercentage -Sum).Sum }
  } catch { }
}

# Plinth goes to the primary display when its own is away, and that is not what was asked.
Add-Type -AssemblyName System.Windows.Forms
if ($Display -and $Display -notin [Windows.Forms.Screen]::AllScreens.DeviceName) {
  throw "the display $Display is not connected"
}

$limit = (Get-Date).AddSeconds(30)
do {
  if ((Get-Date) -gt $limit) { throw 'the panel did not draw anything' }
  Start-Sleep -Milliseconds 250
  $window = [Look]::Panel($Plinth)
} until ($window -ne [IntPtr]::Zero -and [Look]::Picture($window, "$Out\1"))
if ($Hidden) {
  # Minimized, it has neither a size nor a picture.
  $size = [Look]::Size($window)
  Remove-Item "$Out\1.bgra", "$Out\1.png"
  [Look]::Minimize($window)
}
# Past the start: what is measured is a panel that nobody touches.
Start-Sleep -Seconds 5

$ids = Get-Measured
$perMs = [Look]::CyclesPerMs()
if (@($ids | Where-Object { [Look]::Cycles($_) -lt 0 }).Count -gt 0) { $perMs = 0 }
$before = Get-Cpu $ids
$clock = [Diagnostics.Stopwatch]::StartNew()
$gpu = @()
while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
  $gpu += @(Get-Gpu $ids)
  $left = $Seconds - $clock.Elapsed.TotalSeconds
  if ($left -gt 0) { Start-Sleep -Milliseconds ([int](1000 * [Math]::Min($left, 5))) }
}
$ids = Get-Measured
$after = Get-Cpu $ids
$wall = $clock.Elapsed.TotalMilliseconds
$cpu = 0
foreach ($id in $after.Keys) { $cpu += $after[$id] - [double]$before[$id] }

if ($Hidden) {
  # Somebody restored it meanwhile, or it never was: this is not what was asked.
  if (-not [Look]::IsIconic($window)) { throw 'the panel did not stay minimized' }
} else {
  # After the measure, since taking a picture costs.
  if (-not [Look]::Picture($window, "$Out\1")) { throw 'the panel is blank' }
  Start-Sleep -Milliseconds 700
  if (-not [Look]::Picture($window, "$Out\2")) { throw 'the panel is blank' }
  $size = [Look]::Size($window)
}

ConvertTo-Json -Compress @{
  cpuMs = $cpu
  counted = $(if ($perMs -gt 0) { 'cycles' } else { 'time' })
  wallMs = $wall
  gpu = $(if ($gpu) { [Math]::Round(($gpu | Measure-Object -Average).Average, 1) } else { $null })
  processes = $ids.Count
  width = $size[0]
  height = $size[1]
}
