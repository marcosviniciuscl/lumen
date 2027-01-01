# Instala o Lumen de verdade num Windows e confere o que dá para conferir sem projetor nem placa de
# som: abre, o que vai dentro funciona, volta depois de uma queda, e fecha tudo junto. O workflow
# Pacotes roda quando é chamado à mão. Uso: scripts/testar-windows.ps1 <instalador.exe> <pasta das provas>
param([string]$Setup, [string]$Out)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force $Out | Out-Null
$dir = "$env:LOCALAPPDATA\Lumen"
$logs = "$env:LOCALAPPDATA\app.lumen.desktop\logs"
$script:bad = @()

function Check($what, $ok) {
  if ($ok) { Write-Host "ok     $what" } else { Write-Host "FALHOU $what"; $script:bad += $what }
}
function Wait-For($seconds, [scriptblock]$test) {
  for ($i = 0; $i -lt $seconds * 2; $i++) { if (& $test) { return $true }; Start-Sleep -Milliseconds 500 }
  return $false
}
function App { Get-Process lumen-desktop -ErrorAction SilentlyContinue }
function Log { if (Test-Path "$logs\lumen.log") { [string](Get-Content "$logs\lumen.log" -Raw -Encoding utf8) } else { "" } }
function Opened { ([regex]::Matches((Log), "aberto pelo launcher")).Count }
function Shot($name) {
  try {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
    $i.Save("$Out\$name.png")
  } catch { Write-Host "sem foto da tela: $_" }
}

$p = Start-Process $Setup -ArgumentList "/S" -PassThru -Wait
Check "instala sem perguntas (código $($p.ExitCode))" ($p.ExitCode -eq 0)
foreach ($f in "lumen-desktop.exe", "lumen-launcher.exe", "uninstall.exe", "libmpv-2.dll", "ffmpeg.exe", "cloudflared.exe", "electron\electron.exe", "electron\resources\app\main.js", "poppler\pdftoppm.exe") {
  Check "tem $f" (Test-Path "$dir\$f")
}
# Guarda tudo antes de olhar: o "Select-Object -First" mata o programa no meio e estraga o código de saída.
$ff = & "$dir\ffmpeg.exe" -hide_banner -version
Check "o ffmpeg abre: $($ff[0])" ($LASTEXITCODE -eq 0)
$pdf = & cmd /c "`"$dir\poppler\pdftoppm.exe`" -v 2>&1"
Check "o leitor de PDF abre: $($pdf[0])" ("$pdf" -match "version")

Start-Process "$dir\lumen-desktop.exe"
Check "abre pelo launcher" (Wait-For 60 { (App) -and (Get-Process lumen-launcher -ErrorAction SilentlyContinue) -and (Opened) -ge 1 })
Start-Sleep 15
Shot "aberto"
Check "continua aberto" ([bool](App))

Get-Process lumen-desktop | Stop-Process -Force
Check "volta sozinho depois de uma queda" (Wait-For 40 { (App) -and (Opened) -ge 2 })
Check "anota a queda" (Test-Path "$logs\relatorios\lumen-queda-*.txt")
Start-Sleep 8
Shot "depois-da-queda"

# Instalar por cima, com ele aberto: fecha, troca e não fica reabrindo no meio.
$p = Start-Process $Setup -ArgumentList "/P", "/UPDATE" -PassThru -Wait
Check "instala por cima com o Lumen aberto (código $($p.ExitCode))" ($p.ExitCode -eq 0)
Start-Sleep 3
Check "fecha tudo junto" (-not (Get-Process lumen-desktop, lumen-launcher, electron, ffmpeg, cloudflared -ErrorAction SilentlyContinue))

Copy-Item "$logs\*" $Out -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "---- fim do lumen.log"; (Log) -split "`n" | Select-Object -Last 40
if ($script:bad) { Write-Host "::error::Falhou: $($script:bad -join '; ')"; exit 1 }
