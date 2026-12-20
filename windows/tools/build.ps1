# Builds KiPass for Windows: the Rust core as a DLL, its C# bindings, then the WinUI app.
# Expects the repository at C:\dev\kipass\src (or pass -Src). Tools: Rust (MSVC target), .NET SDK 10, the C++ build tools.
# The app goes to -Out (default C:\dev\kipass\app); a running copy locks KiPass.exe there, so quit it first.
param(
    [string]$Src = "C:\dev\kipass\src",
    [string]$Out = "C:\dev\kipass\app",
    [string]$Version = ""
)
# Native tools print progress on stderr, which Stop would turn into errors: their exit codes are checked instead.
$ErrorActionPreference = "Continue"
$env:Path = [Environment]::GetEnvironmentVariable("Path", "Machine") + ";" + [Environment]::GetEnvironmentVariable("Path", "User")
$env:DOTNET_CLI_TELEMETRY_OPTOUT = "1"
$win = Join-Path $Src "windows"
$native = Join-Path $win "native"
New-Item -ItemType Directory -Force $native | Out-Null

Push-Location $Src
try {
    # The debug build keeps the metadata that the bindings generator reads; the release one is shipped.
    cargo build -p kipass-core --features ffi --lib
    if ($LASTEXITCODE) { throw "cargo build (debug) failed" }
    if (-not (Get-Command uniffi-bindgen-cs -ErrorAction SilentlyContinue)) {
        cargo install --git https://github.com/NordSecurity/uniffi-bindgen-cs --tag v0.12.1+v0.32.2 uniffi-bindgen-cs
        if ($LASTEXITCODE) { throw "installing uniffi-bindgen-cs failed" }
    }
    Remove-Item -Recurse -Force "$native\bindings" -ErrorAction SilentlyContinue
    uniffi-bindgen-cs --library target\debug\kipass_core.dll --out-dir "$native\bindings"
    if ($LASTEXITCODE) { throw "bindings generator failed" }
    cargo build -p kipass-core --release --features ffi --lib
    if ($LASTEXITCODE) { throw "cargo build (release) failed" }
    Copy-Item target\release\kipass_core.dll $native -Force -ErrorAction Stop
}
finally { Pop-Location }

$extra = if ($Version) { "-p:Version=$Version" } else { "-p:Version=$((([xml](Get-Content "$win\src\KiPass\KiPass.csproj")).Project.PropertyGroup.Version | Where-Object { $_ } | Select-Object -First 1))" }
dotnet build "$win\src\KiPass\KiPass.csproj" -c Release -p:Platform=x64 $extra -o $Out -nologo -v q
if ($LASTEXITCODE) { throw "dotnet build failed" }
Copy-Item "$native\kipass_core.dll" $Out -Force -ErrorAction Stop
"built $Out\KiPass.exe"
