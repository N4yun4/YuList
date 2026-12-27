# Measures the release build with 1,000 tasks in a temporary --data folder: exe size, time from
# start to the first frame, memory and CPU while idle, and network connections, and with 10,000
# tasks around today how long it takes to show another page. It takes about a minute and leaves
# the real data alone.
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
  [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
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

# A pixel of the window, at a place in unscaled pixels.
function Get-Pixel($window, [int]$x, [int]$y) {
    $area = New-Object Win+Rect
    [void][Win]::GetClientRect($window, [ref]$area)
    if ($area.R -le 0 -or $area.B -le 0) { return [Drawing.Color]::Black }
    $image = New-Object Drawing.Bitmap $area.R, $area.B
    $graphics = [Drawing.Graphics]::FromImage($image)
    $dc = $graphics.GetHdc()
    # The client area only, as the compositor has it.
    [void][Win]::PrintWindow($window, $dc, 3)
    $graphics.ReleaseHdc($dc)
    $graphics.Dispose()
    $script:scale = [Win]::GetDpiForWindow($window) / 96
    $pixel = $image.GetPixel([int]($x * $script:scale), [int]($y * $script:scale))
    $image.Dispose()
    $pixel
}

# The window counts as drawn once the sidebar has its light blue.
function Test-Drawn($window) {
    $pixel = Get-Pixel $window 100 500
    $pixel.R -gt 0xA0 -and $pixel.B -gt $pixel.R + 8
}

# Clicks a page in the sidebar and waits until it is marked there, which comes with the page.
function Measure-Page($window, [int]$x, [int]$y) {
    $place = [IntPtr](([long]($y * $script:scale) -shl 16) -bor [int]($x * $script:scale))
    $clock = [Diagnostics.Stopwatch]::StartNew()
    foreach ($message in 0x200, 0x201, 0x202) { [void][Win]::PostMessageW($window, $message, [IntPtr][int]($message -eq 0x201), $place) }
    while ((Get-Pixel $window ($x - 23) $y).R -lt 0xFC) {
        if ($clock.ElapsedMilliseconds -gt 5000) { throw 'the page was not shown' }
    }
    $clock.ElapsedMilliseconds
    Start-Sleep -Milliseconds 250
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

    Stop-App $running

    # Fewer than on any one day before, but every page has to find its own among them.
    $content = @{ settings = @{ language = 'en'; theme = 'Light'; motion = 'Off'; first_page = 'Home' }; tasks = @(); more = 10000; spread = 400 }
    [IO.File]::WriteAllText($seed, (ConvertTo-Json $content -Depth 4))
    & $seeder "$folder-many" $seed
    if ($LASTEXITCODE) { throw 'seeding failed' }
    $running = (Start-App "$folder-many").Process
    Start-Sleep -Milliseconds 800
    $pages = [ordered]@{ day = 42, 67; week = 104, 67; month = 165, 67; home = 68, 109 }
    $switches = foreach ($page in $pages.Keys) {
        $all = @(foreach ($round in 1..5) {
            # From another page every time.
            $other = if ($page -eq 'day') { $pages.week } else { $pages.day }
            [void](Measure-Page $running.MainWindowHandle $other[0] $other[1])
            Measure-Page $running.MainWindowHandle $pages[$page][0] $pages[$page][1]
        }) | Sort-Object
        "$page $($all[2]) ms"
    }

    $os = Get-CimInstance Win32_OperatingSystem
    "Machine             : $((Get-CimInstance Win32_Processor).Name.Trim()), $($os.Caption) $($os.Version), display scale $($script:scale * 100)%"
    "Data                : $Tasks tasks, all on today, window 1120 x 720"
    'Exe size            : {0:N1} MB ({1:N0} bytes), target 20 MB or less' -f ((Get-Item $app).Length / $mb), (Get-Item $app).Length
    "First start         : $($first.Milliseconds) ms"
    "Next $Starts starts      : median $median ms, worst $($times[-1]) ms, best $($times[0]) ms, target 500 ms or less"
    'Private working set : {0:N1} MB, commit {1:N1} MB, {2} s after the first frame, target 40 MB or less' -f ($memory.WorkingSetPrivate / $mb), ($memory.PrivateBytes / $mb), (5 + $IdleSeconds)
    'Idle CPU            : {0:N2}% of one core over {1} s, target below 0.5%' -f $cpu, $IdleSeconds
    "Pages, 10,000 tasks : $($switches -join ', ') (middle of 5, with the time to look), target 50 ms or less"
    "Network             : $tcp TCP connections, $udp UDP endpoints"
}
finally {
    if ($running) { Stop-App $running }
    Remove-Item -Recurse -Force $folder, "$folder-many", $seed -ErrorAction SilentlyContinue
}
