# Takes screenshots of the real app on temporary data and saves them to target/shots.
#   tools/build.ps1 build --release --bin yulist --examples
#   tools/shots.ps1 [-List tools/shots.json] [-Only 'day-*']
# A step is one of: click x y | move x y | press x y | release x y | key <name> | text <text>
# | fill <count> | wait <ms>. Places are in unscaled pixels inside the window. Input is posted
# to the window this script started, so the mouse and keyboard stay free. Hovering cannot be
# shown this way: Windows reports at once that the real pointer is somewhere else.
param(
    [string]$List = (Join-Path $PSScriptRoot 'shots.json'),
    [string]$Only = '*',
    [int]$Settle = 500,
    # 'debug' for a first look without the long release build.
    [string]$Build = 'release'
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Win {
  public struct Rect { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out Rect r);
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint type);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
}
"@
[void][Win]::SetProcessDpiAwarenessContext([IntPtr](-4))

$root = Split-Path $PSScriptRoot
$app = Join-Path $root "target\$Build\yulist.exe"
$themed = Join-Path $root "target\$Build\examples\themed.exe"
$seeder = Join-Path $root "target\$Build\examples\seed.exe"
$out = Join-Path $root 'target\shots'
New-Item -ItemType Directory -Force $out | Out-Null

function Get-Picture($window) {
    $area = New-Object Win+Rect
    [void][Win]::GetWindowRect($window, [ref]$area)
    $image = New-Object Drawing.Bitmap ($area.R - $area.L), ($area.B - $area.T)
    $graphics = [Drawing.Graphics]::FromImage($image)
    $dc = $graphics.GetHdc()
    [void][Win]::PrintWindow($window, $dc, 2)
    $graphics.ReleaseHdc($dc)
    $graphics.Dispose()
    $image
}
function Send-Message($window, [uint32]$message, [long]$w, [long]$l) {
    [void][Win]::PostMessageW($window, $message, [IntPtr]$w, [IntPtr]$l)
    Start-Sleep -Milliseconds 25
}
function Send-Key($window, [uint32]$key) {
    $scan = [long][Win]::MapVirtualKey($key, 0) -shl 16
    # Navigation keys share scan codes with the number pad; this bit tells them apart.
    if ($key -ge 0x21 -and $key -le 0x2E -or $key -eq 0x5D) { $scan = $scan -bor 0x1000000 }
    Send-Message $window 0x100 $key (1 -bor $scan)
    Send-Message $window 0x101 $key (0xC0000001L -bor $scan)
}
function Send-Text($window, [string]$text) {
    foreach ($character in $text.ToCharArray()) { Send-Key $window ([uint32][char]([string]$character).ToUpper()) }
}
function Invoke-Step($window, [string]$step, [double]$scale) {
    $verb, $rest = $step -split ' ', 2
    if ($verb -in 'click', 'move', 'press', 'release') {
        $x, $y = $rest -split ' ' | ForEach-Object { [int]([double]$_ * $scale) }
        $place = [long]($y -shl 16) -bor $x
        Send-Message $window 0x200 ([int]($verb -eq 'move' -and $script:pressed)) $place
        if ($verb -in 'click', 'press') { Send-Message $window 0x201 1 $place; $script:pressed = $true }
        if ($verb -in 'click', 'release') { Send-Message $window 0x202 0 $place; $script:pressed = $false }
    }
    elseif ($verb -eq 'key') { Send-Key $window ([uint32][Windows.Forms.Keys]$rest) }
    elseif ($verb -eq 'text') { Send-Text $window $rest }
    elseif ($verb -eq 'fill') { Send-Text $window ('word ' * [math]::Ceiling([int]$rest / 5)).Substring(0, [int]$rest - 1); Send-Text $window 'x' }
    elseif ($verb -eq 'wait') { Start-Sleep -Milliseconds ([int]$rest) }
    else { throw "unknown step: $step" }
}

$plan = [IO.File]::ReadAllText((Resolve-Path $List)) | ConvertFrom-Json
foreach ($shot in $plan.shots | Where-Object name -like $Only) {
    $folder = Join-Path ([IO.Path]::GetTempPath()) "yulist-shot-$([guid]::NewGuid())"
    $seed = "$folder.json"
    $tasks = @(if ($shot.tasks) { $plan.tasks.($shot.tasks) })
    $content = @{ settings = $shot.settings; tasks = $tasks; more = [int]$shot.more; damaged = [bool]$shot.damaged; missing = [bool]$shot.missing; backups = [bool]$shot.backups }
    [IO.File]::WriteAllText($seed, (ConvertTo-Json $content -Depth 8))
    & $seeder $folder $seed
    if ($LASTEXITCODE) { throw "seeding $($shot.name) failed" }

    $script:pressed = $false
    $clock = [Diagnostics.Stopwatch]::StartNew()
    # "force" shows a theme, and "language" a language, whatever the settings and Windows say.
    $process = if ($shot.force) { Start-Process $themed -PassThru -ArgumentList (@($shot.force, "`"$folder`"", $shot.language) -ne $null) }
        else { Start-Process $app -PassThru -ArgumentList '--data', "`"$folder`"" }
    try {
        # winit opens a window of its own first, which has no title.
        while (-not $process.HasExited -and -not $process.MainWindowTitle) {
            if ($clock.ElapsedMilliseconds -gt 15000) { throw "$($shot.name): no window" }
            Start-Sleep -Milliseconds 5
            $process.Refresh()
        }
        if ($process.HasExited) { throw "$($shot.name): the app ended with $($process.ExitCode)" }
        $window = $process.MainWindowHandle
        do { $first = Get-Picture $window; $drawn = $first.GetPixel($first.Width / 2, $first.Height / 2).R; $first.Dispose() }
        while ($drawn -eq 0 -and $clock.ElapsedMilliseconds -lt 15000)
        $opened = $clock.ElapsedMilliseconds
        $scale = [Win]::GetDpiForWindow($window) / 96
        $outer = New-Object Win+Rect; $inner = New-Object Win+Rect
        [void][Win]::GetWindowRect($window, [ref]$outer)
        [void][Win]::GetClientRect($window, [ref]$inner)
        $width = [int]($shot.size[0] * $scale) + ($outer.R - $outer.L) - $inner.R
        $height = [int]($shot.size[1] * $scale) + ($outer.B - $outer.T) - $inner.B
        [void][Win]::SetWindowPos($window, [IntPtr]::Zero, 0, 0, $width, $height, 0x16)
        Start-Sleep -Milliseconds $Settle
        foreach ($step in $shot.steps) { if ($step) { Invoke-Step $window $step $scale } }
        Start-Sleep -Milliseconds $Settle

        $image = Get-Picture $window
        $image.Save((Join-Path $out "$($shot.name).png"))
        $image.Dispose()
        $memory = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($process.Id)"
        '{0,-20} drawn after {1,4} ms, {2,5:N1} MB private' -f $shot.name, $opened, ($memory.WorkingSetPrivate / 1MB)
    }
    finally {
        if (-not $process.HasExited) { Stop-Process -Id $process.Id; $process.WaitForExit() }
        Remove-Item -Recurse -Force $folder, $seed
    }
}
