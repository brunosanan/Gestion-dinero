# Compila la versión final y arma el instalador con vpk, en la carpeta Releases\ (no va al repo).
# Lo usa .github/workflows/release.yml, y sirve para probar en la PC sin publicar nada:
#
#   .\tools\empaquetar.ps1 -Prueba C:\Temp\prueba                    # instala con otro nombre y otros datos
#   .\tools\empaquetar.ps1 -Prueba C:\Temp\prueba -Version 0.1.1     # la "nueva", para probar que se actualiza
#
# Con -Prueba, los datos van a <carpeta>\datos y las versiones a <carpeta>\versiones; de ahí las busca la app.
# Hace falta vpk: dotnet tool install -g vpk --version 1.2.161 (la misma versión que el crate velopack).
param(
    [string]$Prueba,
    [string]$Version,
    # Para el workflow: solo revisa que el tag coincida con la versión y que haya notas.
    [switch]$SoloRevisar,
    [string]$Tag
)
$ErrorActionPreference = "Stop"
$repo = Split-Path $PSScriptRoot
$utf8 = New-Object System.Text.UTF8Encoding $false

$cargo = [IO.File]::ReadAllText("$repo\Cargo.toml", $utf8)
$deCargo = [regex]::Match($cargo, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
if (-not $deCargo) { throw "No encontré la versión en Cargo.toml" }
if ($Tag -and $Tag -ne "v$deCargo") { throw "El tag es $Tag y la versión de Cargo.toml es $deCargo" }
if (-not $Version) { $Version = $deCargo }

# Las notas: lo que está en el CHANGELOG entre "## [versión]" y el siguiente "## ".
$cambios = [IO.File]::ReadAllText("$repo\CHANGELOG.md", $utf8) -replace "`r", ""
$patron = '(?ms)^## \[' + [regex]::Escape($Version) + '\][^\n]*\n(.*?)(?=^## |\z)'
$notas = [regex]::Match($cambios, $patron).Groups[1].Value.Trim()
if (-not $notas) {
    if (-not $Prueba) { throw "El CHANGELOG no tiene notas para la versión $Version" }
    $notas = "### Prueba`n- Versión $Version, para probar el instalador."
}
if ($SoloRevisar) { Write-Host "Versión $Version, con notas."; return }

$id = "GestionDinero"; $titulo = "Gestión de dinero"; $salida = "$repo\Releases"; $destino = "$repo\target"
if ($Prueba) {
    # Otro nombre: se instala al lado de la app de verdad, sin tocarla. Y otra carpeta para compilar.
    $Prueba = [IO.Path]::GetFullPath($Prueba)
    $id = "GestionDineroPrueba"; $titulo = "Gestión de dinero (prueba)"
    $salida = "$Prueba\versiones"; $destino = "$repo\target\prueba"
    $env:GESTION_PRUEBA = $Prueba
}
try {
    cargo build --release --locked -p gestion-dinero --manifest-path "$repo\Cargo.toml" --target-dir $destino
    if ($LASTEXITCODE) { throw "No compiló" }
} finally {
    Remove-Item Env:GESTION_PRUEBA -ErrorAction SilentlyContinue
}

# vpk empaqueta la carpeta entera: se le da una solo con el exe.
$paquete = "$destino\paquete"
New-Item -ItemType Directory -Force $paquete, $salida | Out-Null
Copy-Item "$destino\release\GestionDinero.exe" $paquete -Force
$archivoNotas = "$destino\notas.md"
[IO.File]::WriteAllText($archivoNotas, $notas, $utf8)

# vcredist143: si a la PC le falta Visual C++, el instalador lo baja de Microsoft (decisión F6-7).
vpk pack --packId $id --packTitle $titulo --packVersion $Version --packDir $paquete --mainExe GestionDinero.exe `
    --releaseNotes $archivoNotas --framework vcredist143-x64 --noPortable --outputDir $salida
if ($LASTEXITCODE) { throw "vpk falló" }
