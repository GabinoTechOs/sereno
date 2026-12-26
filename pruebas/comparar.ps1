# Compara lo que lee el programa con los contadores de Windows durante el mismo rato.
# Uso: powershell -ExecutionPolicy Bypass -File pruebas\comparar.ps1 -Exe ruta [-Segundos 40]
# Mientras tanto gasta un hilo, escribe 400 MB en disco y descarga 20 MB: así hay cifras conocidas que acertar.
param([string]$Exe, [string]$Victima, [int]$Segundos = 40)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$sal = Join-Path $env:TEMP "comparar-$PID.jsonl"; $bulto = Join-Path $env:TEMP "comparar-$PID.bin"
function Crudo($c, $f) { Get-CimInstance "Win32_PerfRawData_$c" -Filter $f }
function Leer {
  @{ cpu = Crudo 'PerfOS_Processor' "Name='_Total'"; disco = @(Crudo 'PerfDisk_PhysicalDisk' "Name<>'_Total'"); red = @(Crudo 'Tcpip_NetworkInterface' "Name<>''")
     gpu = @(Crudo 'GPUPerformanceCounters_GPUEngine' "Name like '%engtype_3D%'"); proc = @(Crudo 'PerfProc_Process' "Name<>'_Total'") }
}
$g = Start-Process $Victima 'gasta' -PassThru
$v = Start-Process $Exe "--volcar `"$sal`" $($Segundos + 14)" -PassThru
Start-Sleep 3
$a = Leer; $h0 = ([DateTimeOffset]::UtcNow).ToUnixTimeMilliseconds() / 1000.0
$d = Start-Process curl.exe '-s -o NUL --limit-rate 2M https://speed.cloudflare.com/__down?bytes=20000000' -PassThru -WindowStyle Hidden
$b = New-Object byte[] 4MB; (New-Object Random 1).NextBytes($b)
$f = [IO.FileStream]::new($bulto, [IO.FileMode]::Create, [IO.FileAccess]::Write, [IO.FileShare]::None, 4096, [IO.FileOptions]::WriteThrough)
for ($i = 0; $i -lt 100; $i++) { $f.Write($b, 0, $b.Length); Start-Sleep -m 40 }; $f.Close()
$mem = @(); while (([DateTimeOffset]::UtcNow).ToUnixTimeMilliseconds() / 1000.0 -lt $h0 + $Segundos) { $o = Get-CimInstance Win32_OperatingSystem; $mem += ($o.TotalVisibleMemorySize - $o.FreePhysicalMemory) * 1KB; Start-Sleep 2 }
$z = Leer; $h1 = ([DateTimeOffset]::UtcNow).ToUnixTimeMilliseconds() / 1000.0
$v.WaitForExit(); $n = $env:NUMBER_OF_PROCESSORS
$todo = Get-Content $sal | ForEach-Object { $_ | ConvertFrom-Json }
$l = @($todo | Where-Object { $_.hora -gt $h0 -and $_.hora -le $h1 + 0.5 })
function Media($x) { ($x | Measure-Object -Average).Average }
function Fila($que, $w, $s, $u) { [pscustomobject]@{ Dato = $que; Windows = [math]::Round($w, 2); Nuestro = [math]::Round($s, 2); Diferencia = [math]::Round($s - $w, 2); Unidad = $u } }
$r = @()
$r += Fila 'Procesador' (100 * (1 - ($z.cpu.PercentProcessorTime - $a.cpu.PercentProcessorTime) / ($z.cpu.Timestamp_Sys100NS - $a.cpu.Timestamp_Sys100NS))) (Media $l.cpu) '%'
$r += Fila 'Memoria en uso' ((Media $mem) / 1GB) ((Media $l.usada) / 1GB) 'GB'
foreach ($x in $z.disco) {
  $y = $a.disco | Where-Object Name -eq $x.Name; $t = ($x.Timestamp_Sys100NS - $y.Timestamp_Sys100NS) / 1e7; $k = [int]($x.Name -split ' ')[0]
  $m = $l | ForEach-Object { , ($_.discos | Where-Object { $_[0] -eq $k }) }
  $r += Fila "Disco $($x.Name): ocupado" (100 * (1 - ($x.PercentIdleTime - $y.PercentIdleTime) / 1e7 / $t)) (Media ($m | ForEach-Object { $_[1] })) '%'
  $r += Fila "Disco $($x.Name): lee" (($x.DiskReadBytesPersec - $y.DiskReadBytesPersec) / $t / 1MB) ((Media ($m | ForEach-Object { $_[2] })) / 1MB) 'MB/s'
  $r += Fila "Disco $($x.Name): escribe" (($x.DiskWriteBytesPersec - $y.DiskWriteBytesPersec) / $t / 1MB) ((Media ($m | ForEach-Object { $_[3] })) / 1MB) 'MB/s'
}
$w = ($z.red | ForEach-Object { $x = $_; $y = $a.red | Where-Object Name -eq $x.Name; if ($y) { ($x.BytesReceivedPersec - $y.BytesReceivedPersec) / (($x.Timestamp_Sys100NS - $y.Timestamp_Sys100NS) / 1e7) } } | Measure-Object -Maximum).Maximum
$r += Fila 'Red: baja' ($w / 1MB) ((Media ($l | ForEach-Object { ($_.red | ForEach-Object { $_[0] } | Measure-Object -Maximum).Maximum })) / 1MB) 'MB/s'
$mot = @{}; foreach ($x in $z.gpu) { $y = $a.gpu | Where-Object Name -eq $x.Name; if ($y) { $c = $x.Name -replace '^pid_\d+_', ''; $mot[$c] += 100 * ($x.UtilizationPercentage - $y.UtilizationPercentage) / ($x.Timestamp_Sys100NS - $y.Timestamp_Sys100NS) } }
$r += Fila 'Gráfica (3D)' (($mot.Values | Measure-Object -Maximum).Maximum) (Media ($l | ForEach-Object { ($_.gpu | ForEach-Object { $_[0] } | Measure-Object -Maximum).Maximum })) '%'
# Los diez procesos que más procesador usan: la peor diferencia de todas.
$pr = foreach ($x in $z.proc) { $y = $a.proc | Where-Object { $_.IDProcess -eq $x.IDProcess -and $_.Name -eq $x.Name }; if ($y -and $x.IDProcess) { [pscustomobject]@{ id = $x.IDProcess; cpu = 100 * ($x.PercentProcessorTime - $y.PercentProcessorTime) / ($x.Timestamp_Sys100NS - $y.Timestamp_Sys100NS) / $n; mem = ($x.WorkingSetPrivate + $y.WorkingSetPrivate) / 2 } } }
function Suyo($id, $c) { $s = 0.0; foreach ($p in $l) { foreach ($q in $p.procesos) { if ($q[0] -eq $id) { $s += $q[$c] } } }; $s / $l.Count }
$r += Fila 'Programa que gasta un hilo' (($pr | Where-Object id -eq $g.Id).cpu) (Suyo $g.Id 1) '%'
$peorC = 0; $peorM = 0
foreach ($p in ($pr | Sort-Object cpu -Descending | Select-Object -First 10)) { $e = (Suyo $p.id 1) - $p.cpu; if ([math]::Abs($e) -gt [math]::Abs($peorC)) { $peorC = $e } }
foreach ($p in ($pr | Sort-Object mem -Descending | Select-Object -First 10)) { $e = 100 * ((Suyo $p.id 2) - $p.mem) / $p.mem; if ([math]::Abs($e) -gt [math]::Abs($peorM)) { $peorM = $e } }
$r += Fila '10 procesos con más procesador: peor diferencia' 0 $peorC 'puntos'
$r += Fila '10 procesos con más memoria: peor diferencia' 0 $peorM '%'
$suma = 0.0; $antes = 0; $ritmos = @(); foreach ($p in $todo) { $dt = if ($antes) { $p.hora - $antes } else { 1 }; $antes = $p.hora; foreach ($q in $p.procesos) { if ($q[0] -eq $d.Id) { $suma += $q[4] * $dt; $ritmos += $q[4] } } }
# Lo del último segundo se pierde: cuando se mira, el programa ya no está.
$r += Fila 'Descarga de 20 MB: bytes de ese programa' 20 ($suma / 1e6) 'MB'
$ord = @($ritmos | Where-Object { $_ -gt 1e5 } | Sort-Object); $r += Fila 'Descarga: ritmo sostenido (límite de curl)' 2.1 ($ord[[int]($ord.Count / 2)] / 1e6) 'MB/s'
$r | Format-Table -AutoSize | Out-String -Width 200
"Lecturas: $($l.Count). Coste de cada una: $([math]::Round((Media $l.coste_ms), 1)) ms."
Stop-Process -Id $g.Id; Remove-Item $sal, $bulto
