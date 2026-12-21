param(
    [string]$Output = "dist",
    [string]$Screenshots = "screenshots"
)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..\..")
New-Item -ItemType Directory -Force $Screenshots | Out-Null
$exe = (Get-ChildItem $Output -Recurse -Filter kova.exe | Select-Object -First 1).FullName
$errors = Join-Path $Screenshots "errors.txt"
$env:KOVA_LOG = "warn"

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public static class Frame {
    [StructLayout(LayoutKind.Sequential)]
    public struct Edges { public int Left, Top, Right, Bottom; }

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr window, out Edges edges);
}

public static class Letters {
    const int CardColor = 18, Tolerance = 5, WidestLetter = 40, BrightSum = 500;

    static bool IsCard(byte[] bgra, int at) {
        return Math.Abs(bgra[at] - CardColor) < Tolerance && Math.Abs(bgra[at + 1] - CardColor) < Tolerance && Math.Abs(bgra[at + 2] - CardColor) < Tolerance;
    }

    public static int Count(byte[] bgra, int width) {
        int bright = 0;
        for (int row = 0; row < bgra.Length; row += width * 4) {
            int last = -1, card = 0, letters = 0;
            for (int at = row; at < row + width * 4; at += 4) {
                if (!IsCard(bgra, at)) continue;
                if (last >= 0 && at - last <= WidestLetter * 4) {
                    for (int between = last + 4; between < at; between += 4) {
                        if (bgra[between] + bgra[between + 1] + bgra[between + 2] > BrightSum) letters++;
                    }
                }
                last = at;
                card++;
            }
            if (card > width / 8) bright += letters;
        }
        return bright;
    }
}
"@

function Start-Kova([string[]]$Arguments) {
    $options = @{ FilePath = $exe; PassThru = $true; RedirectStandardError = $errors }
    if ($Arguments) { $options.ArgumentList = $Arguments }
    $app = Start-Process @options
    $null = $app.Handle
    $app
}

function Assert-Running($App) {
    if ($App.HasExited) { throw "kova exited with $($App.ExitCode): $(Get-Content $errors -Raw)" }
}

function Wait-Window($App) {
    foreach ($attempt in 1..30) {
        Start-Sleep 1
        Assert-Running $App
        $App.Refresh()
        if ($App.MainWindowHandle -ne 0) {
            Write-Host "window: '$($App.MainWindowTitle)' after $attempt seconds"
            $edges = [Frame+Edges]::new()
            $null = [Frame]::GetWindowRect($App.MainWindowHandle, [ref]$edges)
            $area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
            Write-Host "window from $($edges.Left),$($edges.Top) to $($edges.Right),$($edges.Bottom), screen $area"
            if ($edges.Top -lt $area.Top -or $edges.Bottom -gt $area.Bottom) { throw "the window is not inside the screen" }
            return
        }
    }
    throw "kova runs but has no window: $(Get-Content $errors -Raw)"
}

function Save-Screenshot([string]$Name) {
    try {
        $bounds = [System.Windows.Forms.SystemInformation]::VirtualScreen
        $bitmap = [System.Drawing.Bitmap]::new($bounds.Width, $bounds.Height)
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
        $bitmap.Save((Join-Path (Resolve-Path $Screenshots) "$Name.png"))
    } catch {
        Write-Host "::warning::no screenshot ${Name}: $_"
        return
    }
    $area = [System.Drawing.Rectangle]::new(0, 0, $bitmap.Width, $bitmap.Height)
    $data = $bitmap.LockBits($area, "ReadOnly", "Format32bppRgb")
    $pixels = [byte[]]::new($data.Stride * $data.Height)
    [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $pixels, 0, $pixels.Length)
    $bitmap.UnlockBits($data)
    $bright = [Letters]::Count($pixels, $bitmap.Width)
    Write-Host "$bright bright pixels on the cards"
    if ($bright -lt 20) { throw "the cards have no text: $(Get-Content $errors -Raw)" }
}

Get-CimInstance Win32_VideoController | ForEach-Object { Write-Host "display adapter: $($_.Name)" }

$inspect = Join-Path (Split-Path $exe) "gst-inspect-1.0.exe"
Copy-Item (Join-Path $env:GSTREAMER_ROOT "bin\gst-inspect-1.0.exe") $inspect
$env:GST_REGISTRY = Join-Path $env:RUNNER_TEMP "kova-smoke-registry.bin"
Get-ChildItem env: | Where-Object Name -Match '^GST(REAMER)?_.*(ROOT|PATH)' | ForEach-Object { Remove-Item "env:$($_.Name)" }
Rename-Item C:\gstreamer gstreamer-hidden
$missing = foreach ($element in "playbin", "opusenc", "oggmux", "autoaudiosrc", "appsink", "qtdemux", "matroskademux", "vp8dec", "avdec_h264", "wasapi2sink") {
    & $inspect --exists $element
    if ($LASTEXITCODE -ne 0) { $element }
}
Remove-Item $inspect
if ($missing) { throw "the bundled GStreamer does not find: $($missing -join ', ')" }
Write-Host "the bundled GStreamer finds its plugins"

$settings = Join-Path $env:APPDATA "kova\settings.toml"
if (-not (Test-Path $settings)) {
    New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
    Set-Content $settings "problem_reports = false"
}

[System.Windows.Forms.Cursor]::Position = [System.Drawing.Point]::Empty
$app = Start-Kova
Wait-Window $app
Start-Sleep 5
Save-Screenshot "started"
Assert-Running $app
$app.Kill()
$app.WaitForExit()

$app = Start-Kova "--background"
Start-Sleep 10
Assert-Running $app
$app.Refresh()
if ($app.MainWindowHandle -ne 0) { throw "kova opened a window in the background" }
$second = Start-Process $exe -PassThru
$null = $second.Handle
if (-not $second.WaitForExit(20000)) { throw "the second launch does not exit" }
if ($second.ExitCode -ne 0) { throw "the second launch exited with $($second.ExitCode)" }
Wait-Window $app
Start-Sleep 5
Save-Screenshot "second-launch"
Assert-Running $app
$app.Kill()
