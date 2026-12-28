# Instala, actualiza y desinstala de verdad. Solo en un equipo de usar y tirar, como los de GitHub.
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Cambia el Windows donde se ejecuta: solo en GitHub.' }
$inst = (Get-ChildItem "$PSScriptRoot\..\target\paquete\*-instalador.exe").FullName
$app = "$env:LOCALAPPDATA\Programs\Sereno"
$exe = "$app\Sereno.exe"
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$tema = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize'
function Comprobar($que, $si) { if ($si) { "bien: $que" } else { throw "MAL: $que" } }
# Sin -Wait: esperaría también al que escucha el teclado, que se queda abierto.
function Lanzar($p, $a) {
    $x = Start-Process $p $a -PassThru
    $null = $x.Handle
    if (-not $x.WaitForExit(60000)) { throw "MAL: no acaba: $p $a" }
    $x.ExitCode
}
function Oyente { @(Get-CimInstance Win32_Process -Filter "Name='Sereno.exe'" | Where-Object CommandLine -like '*--atajo*') }
function Icono { @(Get-CimInstance Win32_Process -Filter "Name='Sereno.exe'" | Where-Object CommandLine -like '*--bandeja*') }
function Desinstalar {
    Comprobar 'desinstala' ((Lanzar "$app\unins000.exe" '/VERYSILENT /SUPPRESSMSGBOXES') -eq 0)
    for ($i = 0; $i -lt 120 -and (Test-Path "$app\unins000.exe"); $i++) { Start-Sleep -Milliseconds 250 }
}

Comprobar 'instala' ((Lanzar $inst '/VERYSILENT /SUPPRESSMSGBOXES /LANG=es') -eq 0)
Comprobar 'está el programa y su acceso directo' ((Test-Path $exe) -and (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Sereno.lnk"))
Comprobar 'no se pone solo en el arranque' (-not (Get-ItemProperty $run).Sereno)
Lanzar $exe "--volcar `"$env:TEMP\cifras.json`" 3" | Out-Null
Comprobar 'funciona' ((Get-Item "$env:TEMP\cifras.json").Length -gt 100)

# Actualizar con la combinación encendida.
Set-ItemProperty $run Sereno "`"$exe`" --atajo"
Set-ItemProperty $run 'Sereno junto al reloj' "`"$exe`" --bandeja"
Start-Process $exe '--atajo'; Start-Process $exe '--bandeja'; Start-Sleep 2
$antes = (Oyente).ProcessId
Comprobar 'actualiza con el programa abierto' ((Lanzar $inst '/VERYSILENT /SUPPRESSMSGBOXES') -eq 0)
Start-Sleep 2
Comprobar 'la combinación sigue, con la copia nueva' ((Oyente).Count -eq 1 -and (Oyente).ProcessId -ne $antes)
Comprobar 'el icono junto al reloj también' ((Icono).Count -eq 1)

# Con una mejora encendida, desinstalar en silencio conserva el apunte.
if (-not (Test-Path $tema)) { New-Item $tema -Force | Out-Null }
Set-ItemProperty $tema EnableTransparency 0 -Type DWord
New-Item "$app\datos" -ItemType Directory -Force | Out-Null
[IO.File]::WriteAllText("$app\datos\mejoras.json", '{"transparencia":["1"]}')
Desinstalar
Comprobar 'cierra y quita la combinación' ((Oyente).Count -eq 0 -and -not (Get-ItemProperty $run).Sereno)
Comprobar 'cierra y quita el icono' ((Icono).Count -eq 0 -and -not (Get-ItemProperty $run).'Sereno junto al reloj')
Comprobar 'conserva cómo estaba' ((Test-Path "$app\datos\mejoras.json") -and -not (Test-Path $exe))

# Al volver a instalar se puede deshacer, y ya no queda nada.
Comprobar 'reinstala' ((Lanzar $inst '/VERYSILENT /SUPPRESSMSGBOXES') -eq 0)
Comprobar 'deshace' ((Lanzar $exe '--deshacer') -eq 0 -and (Get-ItemProperty $tema).EnableTransparency -eq 1)
Desinstalar
Start-Sleep 1
Comprobar 'no deja nada' (-not (Test-Path $app) -and -not (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Sereno.lnk"))
