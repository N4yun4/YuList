# Measures the release build with 1,000 tasks in a temporary --data folder: exe size, time from
# start to the first frame, memory and CPU while idle, and network connections. It takes about a
# minute and leaves the real data alone.
#   tools/build.ps1 build --release --bin yulist --examples
#   tools/measure.ps1 [-IdleSeconds 30] [-Starts 10]
# The first start is reported on its own: right after a build Windows has not seen the exe yet,
# and its virus scanner makes that start slower than the ones after it.
param([int]$IdleSeconds = 30, [int]$Starts = 10, [int]$Tasks = 1000)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Win {
  public struct Rect { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out Rect r);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
}
"@
[void][Win]::SetProcessDpiAwarenessContext([IntPtr](-4))

# Decimal, as in the README. PowerShell's own 1MB is 1,048,576 bytes.
$mb = 1e6
$root = Split-Path $PSScriptRoot
$app = Join-Path $root 'target\release\yulist.exe'
$seeder = Join-Path $root 'target\release\examples\seed.exe'
foreach ($file in $app, $seeder) {
    if (-not (Test-Path $file)) {
        throw "$file is missing. Build first: tools/build.ps1 build --release --bin yulist --examples"
    }
}

# The window counts as drawn once the sidebar has its colour in the light theme (#F5F6F7).
function Test-Drawn($window) {
    $area = New-Object Win+Rect
    [void][Win]::GetClientRect($window, [ref]$area)
    if ($area.R -le 0 -or $area.B -le 0) { return $false }
    $image = New-Object Drawing.Bitmap $area.R, $area.B
    $graphics = [Drawing.Graphics]::FromImage($image)
    $dc = $graphics.GetHdc()
    # The client area only, as the compositor has it.
    [void][Win]::PrintWindow($window, $dc, 3)
    $graphics.ReleaseHdc($dc)
    $graphics.Dispose()
    $script:scale = [Win]::GetDpiForWindow($window) / 96
    $pixel = $image.GetPixel([int](90 * $script:scale), [int](300 * $script:scale))
    $image.Dispose()
    $pixel.R -eq 0xF5 -and $pixel.G -eq 0xF6 -and $pixel.B -eq 0xF7
}

# Starts the app and waits for its first frame. Returns the process and the milliseconds it took.
function Start-App($folder) {
    $start = New-Object Diagnostics.ProcessStartInfo $app, "--data `"$folder`""
    $start.UseShellExecute = $false
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $process = [Diagnostics.Process]::Start($start)
    $ready = $false
    try {
        while (-not $ready) {
            if ($process.HasExited) { throw "the app ended with $($process.ExitCode)" }
            if ($clock.ElapsedMilliseconds -gt 15000) { throw 'nothing was drawn within 15 seconds' }
            $process.Refresh()
            # winit opens a window of its own first, which has no title.
            if ($process.MainWindowTitle) { $ready = Test-Drawn $process.MainWindowHandle }
            if (-not $ready) { Start-Sleep -Milliseconds 2 }
        }
    }
    catch { Stop-App $process; throw }
    @{ Process = $process; Milliseconds = $clock.ElapsedMilliseconds }
}

function Stop-App($process) {
    if (-not $process.HasExited) { Stop-Process -Id $process.Id; $process.WaitForExit() }
}

$folder = Join-Path ([IO.Path]::GetTempPath()) "yulist-measure-$([guid]::NewGuid())"
$seed = "$folder.json"
$running = $null
try {
    $content = @{ settings = @{ language = 'en'; theme = 'Light' }; tasks = @(); more = $Tasks }
    [IO.File]::WriteAllText($seed, (ConvertTo-Json $content -Depth 4))
    & $seeder $folder $seed
    if ($LASTEXITCODE) { throw 'seeding failed' }

    $first = Start-App $folder
    Stop-App $first.Process
    $times = @(foreach ($i in 1..$Starts) {
        $run = Start-App $folder
        Stop-App $run.Process
        $run.Milliseconds
    }) | Sort-Object
    $median = ($times[[math]::Floor(($Starts - 1) / 2)] + $times[[math]::Floor($Starts / 2)]) / 2

    $running = (Start-App $folder).Process
    Start-Sleep -Seconds 5
    $running.Refresh()
    $used = $running.TotalProcessorTime.TotalMilliseconds
    $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $IdleSeconds
    $running.Refresh()
    $cpu = ($running.TotalProcessorTime.TotalMilliseconds - $used) / $clock.ElapsedMilliseconds * 100
    $memory = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($running.Id)"
    $tcp = @(Get-NetTCPConnection | Where-Object OwningProcess -eq $running.Id).Count
    $udp = @(Get-NetUDPEndpoint | Where-Object OwningProcess -eq $running.Id).Count

    $os = Get-CimInstance Win32_OperatingSystem
    "Machine             : $((Get-CimInstance Win32_Processor).Name.Trim()), $($os.Caption) $($os.Version), display scale $($script:scale * 100)%"
    "Data                : $Tasks tasks, all on today, window 960 x 640"
    'Exe size            : {0:N1} MB ({1:N0} bytes), target 20 MB or less' -f ((Get-Item $app).Length / $mb), (Get-Item $app).Length
    "First start         : $($first.Milliseconds) ms"
    "Next $Starts starts      : median $median ms, worst $($times[-1]) ms, best $($times[0]) ms, target 500 ms or less"
    'Private working set : {0:N1} MB, commit {1:N1} MB, {2} s after the first frame, target 40 MB or less' -f ($memory.WorkingSetPrivate / $mb), ($memory.PrivateBytes / $mb), (5 + $IdleSeconds)
    'Idle CPU            : {0:N2}% of one core over {1} s, target below 0.5%' -f $cpu, $IdleSeconds
    "Network             : $tcp TCP connections, $udp UDP endpoints"
}
finally {
    if ($running) { Stop-App $running }
    Remove-Item -Recurse -Force $folder, $seed -ErrorAction SilentlyContinue
}
