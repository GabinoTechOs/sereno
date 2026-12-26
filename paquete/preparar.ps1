# Junta en un ZIP lo que se descarga: el programa, las instrucciones y las licencias.
$ErrorActionPreference = 'Stop'
$raiz = Split-Path $PSScriptRoot
$salida = Join-Path $raiz 'target\paquete'
$version = [regex]::Match((Get-Content "$raiz\Cargo.toml" -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
if (Test-Path $salida) { Remove-Item $salida -Recurse -Force }
$carpeta = Join-Path $salida 'Sereno'
New-Item -ItemType Directory -Force $carpeta | Out-Null
Copy-Item "$raiz\LICENSE", "$raiz\PRIVACIDAD.md", "$PSScriptRoot\LEEME.txt", "$PSScriptRoot\LICENCIAS-BIBLIOTECAS.txt" $carpeta
Copy-Item "$raiz\target\release\admintareas.exe" "$carpeta\Sereno.exe"
$zip = Join-Path $salida "Sereno-$version-windows-x64.zip"
Compress-Archive $carpeta $zip
Remove-Item $carpeta -Recurse -Force
$huella = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
[IO.File]::WriteAllText("$salida\SHA256SUMS.txt", "$huella  $(Split-Path $zip -Leaf)`n")
Copy-Item "$PSScriptRoot\NOTAS.md" $salida
"$huella  $zip"
