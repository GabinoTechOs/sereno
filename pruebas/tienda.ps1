# Instala el paquete de la Tienda y lo prueba por dentro. Solo en un equipo de usar y tirar, como los de GitHub.
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Cambia el Windows donde se ejecuta: solo en GitHub.' }
$raiz = Split-Path $PSScriptRoot
$carpeta = "$raiz\target\tienda\paquete"
function Comprobar($que, $si) { if ($si) { "bien: $que" } else { throw "MAL: $que" } }

# Las pruebas del programa, para lanzarlas desde dentro del paquete.
$prueba = cargo test --locked --release --no-run --message-format json --bin admintareas | ForEach-Object { $_ | ConvertFrom-Json } |
    Where-Object { $_.reason -eq 'compiler-artifact' -and $_.executable -and $_.profile.test } | Select-Object -Last 1 -ExpandProperty executable
Copy-Item $prueba "$carpeta\prueba.exe"

$modo = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock'
if (-not (Test-Path $modo)) { New-Item $modo -Force | Out-Null }
Set-ItemProperty $modo AllowDevelopmentWithoutDevLicense 1 -Type DWord
Add-AppxPackage -Register "$carpeta\AppxManifest.xml"
$p = Get-AppxPackage Sereno.Prueba
Comprobar 'se instala' ($p.PackageFamilyName -and $p.InstallLocation -eq $carpeta)

function Dentro($exe, $con) { Invoke-CommandInDesktopPackage -PackageFamilyName $p.PackageFamilyName -AppId Sereno -Command "$carpeta\$exe" -Args $con }
$dice = "$carpeta\resultado.txt"
Dentro 'prueba.exe' 'dentro_del_paquete --ignored'
for ($i = 0; $i -lt 120 -and -not ((Test-Path $dice) -and (Get-Content $dice -Raw) -match ': fin'); $i++) { Start-Sleep -Milliseconds 500 }
Comprobar 'la prueba de dentro acaba' (Test-Path $dice)
$lineas = Get-Content $dice -Encoding UTF8
$lineas
Comprobar 'todo bien por dentro' ($lineas[-1] -match ': fin' -and -not ($lineas -match '^MAL'))

$cifras = "$carpeta\cifras.json"
Dentro 'Sereno.exe' "--volcar `"$cifras`" 3"
for ($i = 0; $i -lt 60 -and -not (Test-Path $cifras); $i++) { Start-Sleep -Milliseconds 500 }
Start-Sleep 1
Comprobar 'mide el equipo' ((Get-Item $cifras).Length -gt 100)

Dentro 'Sereno.exe' '--atajo'
Start-Sleep 3
$o = @(Get-CimInstance Win32_Process -Filter "Name='Sereno.exe'")
Comprobar 'escucha la combinación' ($o.Count -eq 1)
Stop-Process -Id $o[0].ProcessId -Force

Remove-AppxPackage $p.PackageFullName
Comprobar 'se quita y no deja datos' (-not (Get-AppxPackage Sereno.Prueba) -and -not (Test-Path "$env:LOCALAPPDATA\Packages\$($p.PackageFamilyName)\LocalState\ajustes.json"))
