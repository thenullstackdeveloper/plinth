# check-installer.ps1 - installs Plinth without its windows over a folder with the templates an
# earlier version left, checks which templates stay, the widgets and the language it keeps for the uninstaller,
# and uninstalls it. Then it installs it again for each way of uninstalling or updating it, and
# checks what is left of the user's data: only `Delete the application data`, ticked in an
# uninstallation that is no update, deletes it, and never what a link in it points to.
# It changes the Plinth of the user who runs it: it is for the machine of a test run, with its
# Windows in English and as an administrator, who may make links, and stops if Plinth is installed
# or has data.
#
#   ./scripts/windows/check-installer.ps1 -Folder target/debug/bundle/nsis
param([Parameter(Mandatory)][string]$Folder)
$ErrorActionPreference = 'Stop'

$installed = Join-Path $env:LOCALAPPDATA 'Plinth'
$templates = Join-Path $installed 'templates'
$program = Join-Path $installed 'Plinth.exe'
$uninstaller = Join-Path $installed 'uninstall.exe'
$key = 'HKCU:\Software\thenullstackdeveloper\Plinth'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

# The user's data: what Plinth keeps, and the two folders Tauri names after the app.
$data = Join-Path $env:APPDATA 'plinth'
$own = Join-Path $data 'templates'
$named = @($env:APPDATA, $env:LOCALAPPDATA | ForEach-Object { Join-Path $_ 'com.thenullstackdeveloper.plinth' })
# What the links in that data point to.
$outside = Join-Path $env:LOCALAPPDATA 'plinth-check-outside'

if (Test-Path $installed) { throw "Plinth is already installed in $installed" }
foreach ($place in @($data) + $named + $outside) {
  if (Test-Path $place) { throw "there is data of a user in $place" }
}

$setups = @(Get-ChildItem $Folder -Filter '*-setup.exe')
if ($setups.Count -ne 1) { throw "one installer expected in $Folder, not $($setups.Count)" }

# The windows of the uninstaller: its buttons are of another process, so they are asked by message.
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class Dialog {
  delegate bool Each(IntPtr window, IntPtr value);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, Each each, IntPtr value);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr value);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
  [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr dialog, int id);
  [DllImport("user32.dll")] static extern bool IsWindowEnabled(IntPtr window);
  [DllImport("user32.dll")] static extern bool PostMessageW(IntPtr window, uint message, IntPtr first, IntPtr second);
  [DllImport("user32.dll", EntryPoint = "SendMessageW")]
  static extern IntPtr Send(IntPtr window, uint message, IntPtr first, IntPtr second);
  [DllImport("user32.dll", EntryPoint = "SendMessageW", CharSet = CharSet.Unicode)]
  static extern IntPtr Read(IntPtr window, uint message, IntPtr size, StringBuilder text);

  static string TextOf(IntPtr window) {
    var text = new StringBuilder(1024);
    Read(window, 0x000D, (IntPtr)text.Capacity, text); // WM_GETTEXT
    return text.ToString();
  }

  // The control of `window` that says `text`, or zero.
  public static IntPtr Find(IntPtr window, string text) {
    var found = IntPtr.Zero;
    EnumChildWindows(window, (child, value) => {
      if (TextOf(child) != text) return true;
      found = child;
      return false;
    }, IntPtr.Zero);
    return found;
  }

  // Closes the message of `process` that says `text`, if there is one.
  public static bool Dismiss(int process, string text) {
    var found = IntPtr.Zero;
    EnumWindows((window, value) => {
      uint owner;
      GetWindowThreadProcessId(window, out owner);
      if (owner != process || Find(window, text) == IntPtr.Zero) return true;
      found = window;
      return false;
    }, IntPtr.Zero);
    return found != IntPtr.Zero && PostMessageW(found, 0x0010, IntPtr.Zero, IntPtr.Zero); // WM_CLOSE
  }

  // Ticks a box, and says whether it is ticked.
  public static bool Tick(IntPtr box) {
    Send(box, 0x00F1, (IntPtr)1, IntPtr.Zero); // BM_SETCHECK
    return Send(box, 0x00F0, IntPtr.Zero, IntPtr.Zero) == (IntPtr)1; // BM_GETCHECK
  }

  // Presses the main button of `window`, the one with the id 1, if it can be pressed and says
  // `text`, or whatever it says without one.
  public static bool Press(IntPtr window, string text) {
    var button = GetDlgItem(window, 1);
    if (button == IntPtr.Zero || !IsWindowEnabled(button) || (text != "" && TextOf(button) != text)) return false;
    return PostMessageW(window, 0x0111, (IntPtr)1, button); // WM_COMMAND
  }
}
'@

function Install([string]$How) {
  $setup = Start-Process $setups[0].FullName -ArgumentList $How -PassThru
  $null = $setup.Handle # without it, the exit code is not kept
  if (-not $setup.WaitForExit(120000)) { throw "the installer has not ended after two minutes ($How)" }
  if ($setup.ExitCode) { throw "the installer ended with $($setup.ExitCode) ($How)" }
  if (-not (Test-Path $program)) { throw "Plinth.exe is not installed ($How)" }
}

# Runs the uninstaller until it ends. With `-Windows` it goes through them, and with `-Tick` it ticks
# `Delete the application data` on the way. With `-Says` it has to tell that, and without it nothing:
# a message it did not expect keeps it waiting. `-Polish` is for one in that language. It goes on in a copy of itself, with another name, after
# the first process ends.
function Uninstall([string]$Arguments, [switch]$Windows, [switch]$Tick, [string]$Says, [switch]$Polish) {
  $boxText, $uninstallText, $closeText = 'Delete the application data', '&Uninstall', '&Close'
  if ($Polish) {
    Set-ItemProperty $key 'Installer Language' '1045'
    $texts = Get-Content (Join-Path $PSScriptRoot '../../crates/plinth-tauri/windows/Polish.nsh') -Encoding utf8
    $boxText = ($texts -match '^LangString deleteAppData ' -split '"')[1]
    $uninstallText, $closeText = '', ''
  }
  $start = @{ FilePath = $uninstaller }
  if ($Arguments) { $start.ArgumentList = $Arguments }
  Start-Process @start
  $confirmed = $told = $false
  $limit = (Get-Date).AddSeconds(60)
  do {
    Start-Sleep -Milliseconds 500
    $running = @(Get-Process -Name 'uninstall', 'Un', 'Un_*', 'Au_' -ErrorAction SilentlyContinue)
    if ($Says -and -not $told) {
      foreach ($process in $running) { if ([Dialog]::Dismiss($process.Id, $Says)) { $told = $true } }
    }
    if ($Windows) {
      foreach ($window in $running.MainWindowHandle) {
        if ($window -eq [IntPtr]::Zero) { continue }
        if ($confirmed) {
          $null = [Dialog]::Press($window, $closeText)
          continue
        }
        $box = [Dialog]::Find($window, $boxText)
        if ($box -eq [IntPtr]::Zero) { continue }
        if ($Tick -and -not [Dialog]::Tick($box)) { throw 'the box could not be ticked' }
        $confirmed = [Dialog]::Press($window, $uninstallText)
      }
    }
    $left = Test-Path $program
  } while (($running.Count -or $left) -and (Get-Date) -lt $limit)
  if ($running.Count) {
    $titles = $running.MainWindowTitle -join ', '
    $running | Stop-Process -Force
    throw "the uninstaller is still waiting after a minute: $titles"
  }
  if ($left) { throw 'the uninstaller left Plinth.exe' }
  if ($Windows -and -not $confirmed) { throw 'the uninstaller never asked about the data' }
  if ($Says -and -not $told) { throw "the uninstaller never said: $Says" }
}

# Everything in the user's data and outside it: each path, and what each file says.
function Get-Everything {
  $places = @($data) + $named + $outside | Where-Object { Test-Path $_ }
  $all = @(Get-Item $places -Force) + @(Get-ChildItem $places -Recurse -Force)
  $lines = foreach ($one in $all) {
    $says = if ($one.PSIsContainer) { 'folder' } else { (Get-FileHash -LiteralPath $one.FullName).Hash }
    "$($one.FullName) $says"
  }
  ($lines | Sort-Object -Unique) -join "`n"
}

# What the uninstaller says when the box is ticked and the data is still there.
function Get-Kept([string]$Where, [string]$Then) { "$Where`r`n$data`r`n`r`n$Then" }
$kept = Get-Kept 'Your preferences and templates are still in this folder:' "Delete it if you don't want to keep them."
$keptInPolish = Get-Kept 'Twoje ustawienia i szablony są nadal w tym folderze:' 'Usuń go, jeśli nie chcesz ich zachować.'

function Assert-Untouched([string]$Before, [string]$After) {
  $now = Get-Everything
  if ($now -ne $Before) { throw "$After changed the user's data. It was:`n$Before`nand it is:`n$now" }
  "${After}: the user's data is as it was"
}

# --- The templates an earlier version left, and the language ---

# What an earlier version left, and a copy of the user's own with the same name.
$gone = 'wow-demo.yaml', 'wow-default-keys.yaml'
New-Item -ItemType Directory -Force $templates, $own | Out-Null
foreach ($name in $gone) {
  Set-Content (Join-Path $templates $name) 'left by an earlier version'
  Set-Content (Join-Path $own $name) 'of the user'
}

# The rest of what a user has: preferences, a template in a folder, a file that is read only and
# another hidden, and what the webview and Tauri keep.
$mine = Join-Path $own 'mine'
New-Item -ItemType Directory -Force (Join-Path $mine 'images'), $outside | Out-Null
Set-Content (Join-Path $data 'prefs.json') '{}'
# What was chosen of the plugins: installing over it keeps it as it is, and it goes with the rest.
Set-Content (Join-Path $data 'plugins.json') '{ "plugins": { "performance-meter": { "off": true, "settings": { "cpu_warn": 60 } } } }'
Set-Content (Join-Path $mine 'template.yaml') 'of the user'
Set-Content (Join-Path $mine 'images\read-only.png') 'of the user'
Set-ItemProperty (Join-Path $mine 'images\read-only.png') IsReadOnly $true
Set-Content (Join-Path $mine 'hidden.txt') 'of the user'
(Get-Item (Join-Path $mine 'hidden.txt')).Attributes = 'Hidden'
foreach ($place in $named) {
  New-Item -ItemType Directory $place | Out-Null
  Set-Content (Join-Path $place 'kept.txt') 'of the webview'
}

# Links out of it, of each kind, and one to a folder that is no longer there.
New-Item -ItemType Directory (Join-Path $outside 'folder'), (Join-Path $outside 'missing') | Out-Null
Set-Content (Join-Path $outside 'file.txt') 'of somebody else'
Set-Content (Join-Path $outside 'folder\file.txt') 'of somebody else'
New-Item -ItemType Junction (Join-Path $own 'junction') -Target $outside | Out-Null
New-Item -ItemType SymbolicLink (Join-Path $own 'folder-link') -Target (Join-Path $outside 'folder') | Out-Null
New-Item -ItemType SymbolicLink (Join-Path $own 'file-link.yaml') -Target (Join-Path $outside 'file.txt') | Out-Null
New-Item -ItemType Junction (Join-Path $mine 'broken') -Target (Join-Path $outside 'missing') | Out-Null
Remove-Item (Join-Path $outside 'missing')
$before = Get-Everything

# One an earlier installation kept would hide that this one does not.
if (Test-Path $key) { Remove-ItemProperty $key 'Installer Language' -ErrorAction SilentlyContinue }

Install '/S'

$found = (Get-ChildItem $templates | Sort-Object Name).Name -join ', '
"Templates installed: $found"
if ($found -ne 'contraband, desktop, features.yaml, v-rising') { throw 'not the four templates Plinth brings' }

# What Night Shift and Contraband change of their two meters goes with them, and not the template with texts of the tests.
$changed = @{ desktop = 'green.webp, red.webp, widget.yaml'; contraband = 'amber.webp, cyan.webp, red.webp, widget.yaml' }
foreach ($template in $changed.Keys) {
  $meters = Join-Path $templates "$template\widgets\performance-meter"
  $found = (Get-ChildItem $meters -ErrorAction SilentlyContinue | Sort-Object Name).Name -join ', '
  "Of the meters of $template`: $found"
  if ($found -ne $changed[$template]) { throw "not what $template changes of its meters" }
}
if (Get-ChildItem $installed -Recurse -Filter 'night-shift-text') { throw 'a template of the tests is installed' }

# Of each widget, its card, its brain and its looks, and nothing of what makes them.
$plugins = Join-Path $installed 'plugins'
$found = (Get-ChildItem $plugins -Recurse -File | ForEach-Object { $_.FullName.Substring($plugins.Length + 1) } | Sort-Object) -join ', '
"Widgets installed: $found"
$expected = 'brain.wasm', 'looks\bar.svg', 'looks\gauge.svg', 'looks\radar.svg', 'plugin.json' | ForEach-Object { "performance-meter\$_" }
if ($found -ne ($expected -join ', ')) { throw 'not the widgets Plinth brings' }

# The language it was installed in, as Windows numbers them: 1033 is English.
$language = (Get-ItemProperty $key -ErrorAction SilentlyContinue).'Installer Language'
"Installer Language: $language"
if ($language -ne '1033') { throw "the installer kept the language '$language', not 1033" }
Assert-Untouched $before 'Installing'

# --- What does not delete the user's data ---

# With `/P` the uninstaller has its windows and picks nothing in them: if it asked for a language, it
# would wait there.
Uninstall '/P'
Assert-Untouched $before 'Uninstalling with nobody to ask'

Install '/S'
Uninstall '' -Windows
Assert-Untouched $before 'Uninstalling with the box as it comes'

# With `/P` over the same version, the installer runs the uninstaller that is there and installs
# again. That uninstaller takes Plinth out of what starts with Windows, which tells that it ran.
Install '/S'
if (-not (Test-Path $run)) { New-Item $run -Force | Out-Null }
Set-ItemProperty $run 'Plinth' 'left to see it go'
Install '/P'
if ((Get-ItemProperty $run).Plinth) { throw 'the installer did not run the uninstaller that was there' }
Assert-Untouched $before 'Updating with nobody to ask'

# As an installer with its windows runs it, when the user leaves `Uninstall before installing`: where
# it is, which `_?=` says, and with nothing that says it is an update. It cannot delete itself there.
# An installer of the same version runs it just so when the user picks `Uninstall`.
Uninstall "_?=$installed" -Windows -Tick -Says $kept
Assert-Untouched $before 'Updating with the box ticked'
Remove-Item $installed -Recurse -Force

Install '/S'
Uninstall '/UPDATE' -Windows -Tick -Says $kept
Assert-Untouched $before 'Updating with /UPDATE and the box ticked'

# --- What does ---

function Assert-Deleted([string]$After) {
  # Every folder is told before any of them fails.
  $left = foreach ($place in @($data) + $named) {
    $there = [bool](Get-Item $place -Force -ErrorAction SilentlyContinue)
    Write-Host "${After}: $place $(if ($there) { 'is still there' } else { 'is deleted' })"
    if ($there) { $place }
  }
  $now = Get-ChildItem $outside -Recurse -Force | ForEach-Object { $_.FullName }
  $expected = 'file.txt', 'folder', 'folder\file.txt' | ForEach-Object { Join-Path $outside $_ }
  if (Compare-Object $expected @($now)) { throw "$After deleted what a link points to. There is: $now" }
  if ($left) { throw "$After left $($left -join ', ')" }
}

Install '/S'
Uninstall '' -Windows -Tick
Assert-Deleted 'Uninstalling with the box ticked'

# A file that another program has open stays, and it is told.
New-Item -ItemType Directory $own | Out-Null
$open = Join-Path $own 'open.yaml'
Set-Content $open 'of the user'
Set-Content (Join-Path $data 'prefs.json') '{}'
Set-Content (Join-Path $data 'plugins.json') '{}'
Install '/S'
$held = [IO.File]::Open($open, 'Open', 'Read', 'Read')
try { Uninstall '' -Windows -Tick -Says $keptInPolish -Polish } finally { $held.Close() }
$left = (Get-ChildItem $data -Recurse -Force).FullName -join ', '
if ($left -ne "$own, $open") { throw "with a file open, the uninstaller left: $left" }
'Uninstalling with a file open: it said, in Polish, that it was still there'
Remove-Item $data -Recurse

# The whole folder can be a link too, to keep it in another disk.
New-Item -ItemType Junction $data -Target $outside | Out-Null
Install '/S'
Uninstall '' -Windows -Tick
Assert-Deleted 'Uninstalling with the box ticked and the folder a link'

Remove-Item $outside -Recurse
'Installed, updated, uninstalled and checked'
