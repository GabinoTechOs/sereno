# Junta en un ZIP lo que se descarga: el programa, las instrucciones y las licencias.
param([string]$Arquitectura = 'x64')
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
$salida = Join-Path $raiz 'target\paquete'
$version = [regex]::Match((Get-Content "$raiz\Cargo.toml" -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
if (Test-Path $salida) { Remove-Item $salida -Recurse -Force }
$carpeta = Join-Path $salida 'Sereno'
New-Item -ItemType Directory -Force $carpeta | Out-Null
Copy-Item "$raiz\LICENSE", "$raiz\PRIVACIDAD.md", "$PSScriptRoot\LEEME.txt", "$PSScriptRoot\LICENCIAS-BIBLIOTECAS.txt" $carpeta
Copy-Item "$raiz\target\release\admintareas.exe" "$carpeta\Sereno.exe"
Copy-Item "$raiz\target\release\SerenoTermometro.exe" $carpeta
$zip = Join-Path $salida "Sereno-$version-windows-$Arquitectura.zip"
Compress-Archive $carpeta $zip
# El instalador necesita Inno Setup 6. GitHub lo trae; sin él, aquí sale solo el ZIP. En ARM vale el de x64.
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if ($Arquitectura -ne 'x64') {
} elseif (Test-Path $iscc) {
    & $iscc /Qp "/DVersion=$version" "/DOrigen=$carpeta" "/O$salida" "$PSScriptRoot\instalador.iss"
    if ($LASTEXITCODE) { throw "ISCC: $LASTEXITCODE" }
} elseif ($env:CI) { throw 'Falta Inno Setup' }
Remove-Item $carpeta -Recurse -Force
$huellas = Get-ChildItem $salida -File | ForEach-Object { "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.Name)" }
[IO.File]::WriteAllText("$salida\SHA256SUMS.txt", ($huellas -join "`n") + "`n")
Copy-Item "$PSScriptRoot\NOTAS.md" $salida
$huellas
