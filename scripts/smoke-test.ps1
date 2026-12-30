# Installs a build, starts it on data of its own, and removes it again. Meant for a machine without
# Sidekick, such as the release runner: it would replace an installed copy.
param([Parameter(Mandatory)][string]$Installer, [Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
$folder = Join-Path $env:LOCALAPPDATA 'Sidekick'
$exe = Join-Path $folder 'sidekick.exe'
$data = Join-Path ([IO.Path]::GetTempPath()) "sidekick-smoke-$PID"
if (Test-Path $exe) { throw "Sidekick is already installed in $folder" }

Start-Process $Installer '/S' -Wait
if (-not (Test-Path $exe)) { throw 'The installer left no program behind' }
$found = (Get-Item $exe).VersionInfo.ProductVersion
if ($found -ne $Version) { throw "Installed version is $found, expected $Version" }

$app = Start-Process $exe @('--data-dir', "`"$data`"") -PassThru
$limit = (Get-Date).AddSeconds(60)
$log = $null
while (-not $log) {
  if ($app.HasExited) { throw "Sidekick ended with code $($app.ExitCode)" }
  if ((Get-Date) -gt $limit) { throw 'Sidekick did not start within a minute' }
  Start-Sleep 1
  $log = Get-ChildItem (Join-Path $data 'logs') -ErrorAction SilentlyContinue | Select-String -SimpleMatch 'started' | Select-Object -First 1
}
Start-Sleep 5
if ($app.HasExited) { throw 'Sidekick ended right after it started' }
if (-not (Test-Path (Join-Path $data 'sidekick.db'))) { throw 'There is no database' }
Stop-Process -Id $app.Id -Force
Start-Sleep 2

Start-Process (Join-Path $folder 'uninstall.exe') '/S' -Wait
$limit = (Get-Date).AddSeconds(30)
while ((Test-Path $exe) -and (Get-Date) -lt $limit) { Start-Sleep 1 }
if (Test-Path $exe) { throw 'The program was still there after uninstalling' }
Remove-Item $data -Recurse -Force -ErrorAction SilentlyContinue
Write-Output "Installed, started and removed $Version"
