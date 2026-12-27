# Tangkapan layar tiap varian, plus memori proses yang sama saat jendelanya terbukti tergambar.
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W { [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
[DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
public struct R { public int L, T, Rt, B; } }
"@
[void][W]::SetProcessDpiAwarenessContext([IntPtr](-4))
$root = Split-Path $PSScriptRoot; $exe = Join-Path $root 'target\release\yulist-m0.exe'
$dir = Join-Path $root 'target\shots'; New-Item -ItemType Directory -Force $dir | Out-Null
$v = @(@('id','light','day'),@('id','light','summary'),@('id','dark','day'),@('id','dark','summary'),@('ru','light','summary'),@('ja','light','day'),@('de','light','summary'),@('zh','dark','summary'),@('zh','light','day'),@('ko','light','summary'))
$ps = foreach ($x in $v) { $n = $x -join '-'
  [pscustomobject]@{ N=$n; P=(Start-Process $exe -PassThru -ArgumentList '--lang',$x[0],'--theme',$x[1],'--view',$x[2],'--db',"`"$root\target\s-$n.redb`"") } }
Start-Sleep 5
foreach ($x in $ps) { $x.P.Refresh(); $h=$x.P.MainWindowHandle; $r=New-Object W+R; [void][W]::GetWindowRect($h,[ref]$r)
  $b=New-Object Drawing.Bitmap ($r.Rt-$r.L),($r.B-$r.T); $g=[Drawing.Graphics]::FromImage($b); $dc=$g.GetHdc(); [void][W]::PrintWindow($h,$dc,2); $g.ReleaseHdc($dc); $b.Save("$dir\$($x.N).png")
  $m=Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($x.P.Id)"
  "{0,-18} exited={1} {2}x{3} dpi={4} handle={5} privWS={6:N1} commit={7:N1} WS={8:N1} MB threads={9}" -f $x.N,$x.P.HasExited,$b.Width,$b.Height,[W]::GetDpiForWindow($h),$h,($m.WorkingSetPrivate/1MB),($m.PrivateBytes/1MB),($m.WorkingSet/1MB),$m.ThreadCount
  Stop-Process -Id $x.P.Id }
