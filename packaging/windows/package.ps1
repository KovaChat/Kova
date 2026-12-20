param(
    [string]$Binary = "target\release\kova.exe",
    [string]$Output = "dist"
)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..\..")
$gstreamer = $env:GSTREAMER_ROOT
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches.Groups[1].Value
$root = Join-Path $Output "kova-$version-windows-x86_64"
$bin = Join-Path $root "bin"
$plugins = Join-Path $root "lib\gstreamer-1.0"
$dumpbin = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -find "VC\Tools\MSVC\**\bin\Hostx64\x64\dumpbin.exe" | Select-Object -First 1
if (-not $dumpbin) { throw "dumpbin.exe not found" }

if (Test-Path $root) { Remove-Item -Recurse -Force $root }
New-Item -ItemType Directory -Force $bin, $plugins | Out-Null
Copy-Item $Binary $bin

foreach ($plugin in Get-Content packaging\gstreamer-plugins.txt) {
    $file = Join-Path $gstreamer "lib\gstreamer-1.0\gst$plugin.dll"
    if (Test-Path $file) { Copy-Item $file $plugins } else { Write-Host "skipping $plugin, this GStreamer does not have it" }
}

$pending = [System.Collections.Generic.Queue[string]]::new()
Get-ChildItem -Recurse -File $root | ForEach-Object { $pending.Enqueue($_.FullName) }
while ($pending.Count -gt 0) {
    $imports = & $dumpbin /nologo /dependents $pending.Dequeue() | Select-String -Pattern '^\s+(\S+\.dll)$'
    foreach ($import in $imports) {
        $name = $import.Matches.Groups[1].Value
        $source = Join-Path $gstreamer "bin\$name"
        $target = Join-Path $bin $name
        if ((Test-Path $source) -and -not (Test-Path $target)) {
            Copy-Item $source $target
            $pending.Enqueue((Resolve-Path $target).Path)
        }
    }
}

$runtime = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -find "VC\Redist\MSVC\**\x64\Microsoft.VC*.CRT\*.dll"
if (-not $runtime) { throw "the Visual C++ runtime was not found" }
$runtime | ForEach-Object { Copy-Item $_ $bin -Force }

Compress-Archive -Path $root -DestinationPath "$root.zip" -Force
$flat = Join-Path $Output "installer-files"
if (Test-Path $flat) { Remove-Item -Recurse -Force $flat }
New-Item -ItemType Directory -Force $flat | Out-Null
Copy-Item "$bin\*" $flat
Copy-Item -Recurse (Join-Path $root "lib") $flat
vpk pack --packId KovaApp --packTitle Kova --packAuthors Kova --packVersion $version --packDir $flat --mainExe kova.exe --icon assets\kova.ico --aumid kova --runtime win-x64 --noPortable --outputDir (Join-Path $Output "installer")
if ($LASTEXITCODE -ne 0) { throw "vpk failed" }
Remove-Item -Recurse -Force $flat

Get-ChildItem -Recurse $root | Measure-Object -Property Length -Sum | ForEach-Object { Write-Host "unpacked size: $([math]::Round($_.Sum / 1MB)) MB" }
