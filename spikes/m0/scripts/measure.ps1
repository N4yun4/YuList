# Mengukur M0: ukuran exe, waktu buka (10x), lalu memori dan CPU saat diam.
param([int]$IdleSeconds = 30)
$root = Split-Path $PSScriptRoot
$exe = Join-Path $root 'target\release\yulist-m0.exe'
$db = Join-Path $root 'target\measure.redb'
$out = Join-Path $root 'target\bench.txt'
"Ukuran exe : {0:N1} MB" -f ((Get-Item $exe).Length / 1MB)

$times = foreach ($i in 0..10) {
    if (Test-Path $out) { Remove-Item $out }
    $p = Start-Process $exe -ArgumentList '--db', "`"$db`"", '--bench', "`"$out`"" -PassThru
    if (-not $p.WaitForExit(10000)) { $p.Kill(); throw 'Tidak tampil dalam 10 detik' }
    [double](Get-Content $out)
}
"Buka pertama (database baru) : {0:N0} ms" -f $times[0]
$rest = $times[1..10] | Sort-Object
"Buka berikutnya, median 10x  : {0:N0} ms (min {1:N0}, maks {2:N0})" -f (($rest[4] + $rest[5]) / 2), $rest[0], $rest[9]

function Get-Mem($id) { Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$id" }
$procs = foreach ($a in @('Hari', '0'), @('Ringkasan', 'summary')) {
    $p = Start-Process $exe -ArgumentList '--db', "`"$root\target\measure-$($a[1]).redb`"", '--view', $a[1] -PassThru
    [pscustomobject]@{ Name = $a[0]; P = $p }
}
Start-Sleep 5
foreach ($x in $procs) { $x.P.Refresh(); $x | Add-Member Cpu0 $x.P.TotalProcessorTime.TotalMilliseconds }
$sw = [Diagnostics.Stopwatch]::StartNew()
Start-Sleep $IdleSeconds
foreach ($x in $procs) {
    $x.P.Refresh(); $m = Get-Mem $x.P.Id
    $cpu = ($x.P.TotalProcessorTime.TotalMilliseconds - $x.Cpu0) / $sw.ElapsedMilliseconds * 100
    "{0,-10}: private working set {1:N1} MB, commit {2:N1} MB, CPU {3:N2}% satu core" -f $x.Name, ($m.WorkingSetPrivate / 1MB), ($m.PrivateBytes / 1MB), $cpu
    $gpu = $x.P.Modules | Where-Object ModuleName -match '^(nv|ati|amdxx|d3d1|opengl32|vulkan)' | ForEach-Object ModuleName
    "            modul GPU: " + $(if ($gpu) { $gpu -join ', ' } else { 'tidak ada' })
    "            koneksi jaringan: " + @(Get-NetTCPConnection -OwningProcess $x.P.Id -ErrorAction SilentlyContinue).Count
    Stop-Process -Id $x.P.Id
}
