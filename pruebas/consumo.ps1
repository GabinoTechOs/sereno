# Arranque y consumo de este programa y del Administrador de tareas de Windows, medidos igual.
# El de Windows se abre sin permiso de administrador para poder cerrarlo después.
param([string]$Exe, [int]$Segundos = 12)
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$ErrorActionPreference = 'Stop'
Add-Type -Name V -Namespace M -MemberDefinition '[DllImport("user32.dll")]public static extern bool ShowWindow(IntPtr h,int n);[DllImport("user32.dll")]public static extern bool IsHungAppWindow(IntPtr h);
delegate bool En(IntPtr h, IntPtr l); [DllImport("user32.dll")]static extern bool EnumWindows(En f, IntPtr l); [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); [DllImport("user32.dll")]static extern bool IsWindowVisible(IntPtr h); [DllImport("user32.dll")]static extern bool GetClientRect(IntPtr h, out R r); struct R { public int l, t, r, b; }
// La primera ventana de un proceso puede ser una auxiliar que no se ve: vale la visible y de tamaño normal.
public static IntPtr Ventana(int pid) { IntPtr x = IntPtr.Zero; EnumWindows((h, l) => { uint p; GetWindowThreadProcessId(h, out p); R r; if (p == pid && IsWindowVisible(h) && GetClientRect(h, out r) && r.r > 400) { x = h; return false; } return true; }, IntPtr.Zero); return x; }'
$env:__COMPAT_LAYER = 'RunAsInvoker'
function Gasto($p, $s) {
  $p.Refresh(); $a = $p.TotalProcessorTime.TotalMilliseconds; $t = [Diagnostics.Stopwatch]::StartNew(); Start-Sleep $s
  $p.Refresh(); $c = 100 * ($p.TotalProcessorTime.TotalMilliseconds - $a) / $t.ElapsedMilliseconds / $env:NUMBER_OF_PROCESSORS
  $w = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$($p.Id)").WorkingSetPrivate
  @([math]::Round($c, 2), [math]::Round($w / 1MB, 1))
}
function Medir($que, $ruta, $con) {
  $veces = @(); 1..3 | ForEach-Object {
    $t = [Diagnostics.Stopwatch]::StartNew()
    if ($con) { Start-Process $ruta $con } else { Start-Process $ruta }
    # El de Windows se vuelve a lanzar a sí mismo: se busca por nombre y no por el que se abrió.
    $n = [IO.Path]::GetFileNameWithoutExtension($ruta); $p = $null
    while (!$p -and $t.ElapsedMilliseconds -lt 15000) { $p = Get-Process $n -ea 0 | Where-Object { [M.V]::Ventana($_.Id) -ne [IntPtr]::Zero } | Select-Object -First 1; if (!$p) { Start-Sleep -m 5 } }
    $null = $p.Handle; $veces += $t.ElapsedMilliseconds
    if ($_ -lt 3) { Start-Sleep -m 700; $null = $p.CloseMainWindow(); if (!$p.WaitForExit(4000)) { $p.Kill() }; Start-Sleep -m 300 }
  }
  Start-Sleep 4; $v = Gasto $p $Segundos
  $null = [M.V]::ShowWindow([M.V]::Ventana($p.Id), 7); Start-Sleep 2; $m = Gasto $p $Segundos
  $null = $p.CloseMainWindow(); if (!$p.WaitForExit(4000)) { $p.Kill() }
  [pscustomobject]@{ Programa = $que; 'Abre (ms)' = $veces -join ' / '; 'CPU a la vista %' = $v[0]; 'Memoria MB' = $v[1]; 'CPU minimizado %' = $m[0]; 'Memoria min. MB' = $m[1] }
}
@((Medir 'Este' $Exe '--pagina programas --sin-foco'), (Medir 'Windows' "$env:WINDIR\System32\Taskmgr.exe" '')) | Format-List
