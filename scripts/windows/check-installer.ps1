# check-installer.ps1 - installs Plinth without its windows over a folder with the templates an
# earlier version left, checks which templates stay and the language it keeps for the uninstaller,
# and uninstalls it. It changes the Plinth of the user who runs it: it is for the machine of a test
# run, with its Windows in English, and stops if Plinth is installed.
#
#   ./scripts/windows/check-installer.ps1 -Folder target/debug/bundle/nsis
param([Parameter(Mandatory)][string]$Folder)
$ErrorActionPreference = 'Stop'

$installed = Join-Path $env:LOCALAPPDATA 'Plinth'
$templates = Join-Path $installed 'templates'
$own = Join-Path $env:APPDATA 'plinth\templates'
$key = 'HKCU:\Software\thenullstackdeveloper\Plinth'
if (Test-Path $installed) { throw "Plinth is already installed in $installed" }
if (Test-Path $own) { throw "there are templates of a user in $own" }

$setups = @(Get-ChildItem $Folder -Filter '*-setup.exe')
if ($setups.Count -ne 1) { throw "one installer expected in $Folder, not $($setups.Count)" }

# What an earlier version left, and a copy of the user's own with the same name.
$gone = 'wow-demo.yaml', 'wow-default-keys.yaml'
New-Item -ItemType Directory -Force $templates, $own | Out-Null
foreach ($name in $gone) {
  Set-Content (Join-Path $templates $name) 'left by an earlier version'
  Set-Content (Join-Path $own $name) 'of the user'
}

# One an earlier installation kept would hide that this one does not.
if (Test-Path $key) { Remove-ItemProperty $key 'Installer Language' -ErrorAction SilentlyContinue }

$setup = Start-Process $setups[0].FullName -ArgumentList '/S' -Wait -PassThru
if ($setup.ExitCode) { throw "the installer ended with $($setup.ExitCode)" }
if (-not (Test-Path (Join-Path $installed 'Plinth.exe'))) { throw 'Plinth.exe is not installed' }

$found = (Get-ChildItem $templates | Sort-Object Name).Name -join ', '
"Templates installed: $found"
if ($found -ne 'desktop, features.yaml, v-rising') { throw 'not the three templates Plinth brings' }
foreach ($name in $gone) {
  if ((Get-Content (Join-Path $own $name)) -ne 'of the user') { throw "the user's $name changed" }
}

# The language it was installed in, as Windows numbers them: 1033 is English.
$language = (Get-ItemProperty $key -ErrorAction SilentlyContinue).'Installer Language'
"Installer Language: $language"
if ($language -ne '1033') { throw "the installer kept the language '$language', not 1033" }

# With `/P` the uninstaller has its windows and picks nothing in them: if it asked for a language, it
# would wait there. It goes on in a copy of itself, `Un_A.exe` or `Au_.exe`, after the first process ends.
Start-Process (Join-Path $installed 'uninstall.exe') -ArgumentList '/P'
$limit = (Get-Date).AddSeconds(60)
do {
  Start-Sleep -Milliseconds 500
  $running = @(Get-Process -Name 'uninstall', 'Un_*', 'Au_' -ErrorAction SilentlyContinue)
  $left = Test-Path (Join-Path $installed 'Plinth.exe')
} while (($running.Count -or $left) -and (Get-Date) -lt $limit)
if ($running.Count) {
  $titles = $running.MainWindowTitle -join ', '
  $running | Stop-Process -Force
  throw "the uninstaller is still waiting after a minute: $titles"
}
if ($left) { throw 'the uninstaller left Plinth.exe' }
foreach ($name in $gone) {
  if (-not (Test-Path (Join-Path $own $name))) { throw "the uninstaller deleted the user's $name" }
}
Remove-Item $own -Recurse
'Installed, checked and uninstalled'
