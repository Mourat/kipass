# Builds the per-user installer: the app into a staging folder (tools\build.ps1), then the MSI with WiX 5
# (`dotnet tool install --global wix --version 5.0.2`; `wix extension add -g WixToolset.UI.wixext/5.0.2 WixToolset.Util.wixext/5.0.2`).
# Writes C:\dev\kipass\out\KiPass-<version>.msi. It does not touch C:\dev\kipass\app, so it runs while a copy of the app runs.
# `-Version x.y.z` builds a package with another version, e.g. to test an update.
param([string]$Version = "", [string]$Src = "C:\dev\kipass\src")
$ErrorActionPreference = "Continue"
$env:Path = [Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [Environment]::GetEnvironmentVariable("Path", "User")
$win = Join-Path $Src "windows"
if (-not $Version) { $Version = ([xml](Get-Content "$win\src\KiPass\KiPass.csproj")).Project.PropertyGroup.Version | Where-Object { $_ } | Select-Object -First 1 }
$stage = "C:\dev\kipass\stage"
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
& "$win\tools\build.ps1" -Src $Src -Out $stage -Version $Version
$out = "C:\dev\kipass\out"
New-Item -ItemType Directory -Force $out | Out-Null
$msi = "$out\KiPass-$Version.msi"
& "$env:USERPROFILE\.dotnet\tools\wix.exe" build "$win\installer\KiPass.wxs" -arch x64 -ext WixToolset.UI.wixext -ext WixToolset.Util.wixext -d "Version=$Version" -d "Stage=$stage" -o $msi
if ($LASTEXITCODE) { throw "wix build failed" }
Remove-Item "$out\*.wixpdb" -ErrorAction SilentlyContinue
Get-Item $msi | ForEach-Object { "{0} {1:N0} bytes" -f $_.FullName, $_.Length }
