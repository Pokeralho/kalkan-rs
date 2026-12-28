# Monta o zip e o instalador do Windows em dist\, a partir de target\release (cargo build --release --workspace).
#   powershell -ExecutionPolicy Bypass -File packaging\windows\pacote.ps1 [-Versao 0.9.0] [-Saida dist] [-Makensis caminho]
param([string]$Versao, [string]$Saida, [string]$Makensis)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path (Split-Path $PSScriptRoot)
$doCargo = [regex]::Match([IO.File]::ReadAllText("$raiz\Cargo.toml"), '(?m)^version = "([\d.]+)"').Groups[1].Value
if (-not $Versao) { $Versao = $doCargo }
if ($Versao -ne $doCargo) { throw "a tag diz $Versao e o Cargo.toml diz $doCargo" }
if (-not $Saida) { $Saida = "$raiz\dist" }
if (-not $Makensis) {
  $Makensis = "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
  if (-not (Test-Path $Makensis)) { $Makensis = (Get-Command makensis).Source }
}
$bin = "$raiz\target\release"
$pasta = "$Saida\Kalkan-RS"
if (Test-Path $pasta) { throw "$pasta já existe: apague antes" }
$null = New-Item -ItemType Directory -Force $pasta
Copy-Item "$bin\kalkan-rs.exe", "$bin\kalkan-studio.exe" $pasta
Copy-Item "$raiz\README.md", "$raiz\README.pt-BR.md", "$raiz\LICENSE", "$raiz\CHANGELOG.md", "$raiz\config.example.toml" $pasta
Copy-Item -Recurse "$raiz\assets" "$pasta\assets"

$zip = "$Saida\Kalkan-RS-$Versao-win-x64.zip"
Compress-Archive -Path "$pasta\*" -DestinationPath $zip -Force

# O motor: o instalador NSIS, que também leva a janela de remoção.
Copy-Item "$bin\kalkan-setup.exe" "$pasta\remover.exe"
$motor = "$Saida\motor.exe"
& $Makensis -V2 -INPUTCHARSET UTF8 "-DVERSION=$Versao" "-DSRC=$pasta" "-DOUT=$motor" "$PSScriptRoot\kalkan-rs.nsi"
if ($LASTEXITCODE) { throw 'makensis falhou' }

# A janela com o motor no fim. setup\src\motor.rs lê estes últimos bytes.
$setup = "$Saida\Kalkan-RS-$Versao-setup.exe"
$instalado = (Get-ChildItem $pasta -Recurse -File | Measure-Object Length -Sum).Sum
$sha = [Security.Cryptography.SHA256]::Create()
$b = [IO.File]::ReadAllBytes($motor)
$para = [IO.File]::Create($setup)
try {
  foreach ($parte in [IO.File]::ReadAllBytes("$bin\kalkan-setup.exe"), $b, [Text.Encoding]::ASCII.GetBytes('KRSETUP1'), [BitConverter]::GetBytes([uint64]$b.Length), [BitConverter]::GetBytes([uint64]$instalado), $sha.ComputeHash($b)) {
    $para.Write($parte, 0, $parte.Length)
  }
} finally { $para.Dispose(); $sha.Dispose() }
Remove-Item $motor

$linhas = foreach ($f in $setup, $zip, "$pasta\kalkan-rs.exe", "$pasta\kalkan-studio.exe") {
  "$((Get-FileHash -Algorithm SHA256 $f).Hash.ToLower())  $(Split-Path $f -Leaf)"
}
$linhas | Set-Content -Encoding ascii "$Saida\SHA256SUMS-windows.txt"
$linhas
