# Kurulum programını derler. Inno Setup'ı ve VB-CABLE'ı üreticilerinin adresinden indirir,
# özetlerini doğrular. Hiçbirini sisteme kurmaz, geçici klasörden kullanır.
param(
  [Parameter(Mandatory)] [string] $Exe,
  [Parameter(Mandatory)] [string] $Version,
  [string] $Out = 'target\kurulum',
  # VB-CABLE'ı pakete koymaz; program eksik olduğunu söyler ve üreticinin sitesini açar.
  [switch] $Kablosuz
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$dir = Join-Path ([IO.Path]::GetTempPath()) 'rst-voice-kurulum'
New-Item -ItemType Directory -Force $dir | Out-Null

function Get-Checked($Url, $Sha256) {
  $path = Join-Path $dir (Split-Path $Url -Leaf)
  if (-not (Test-Path $path) -or (Get-FileHash $path).Hash -ne $Sha256) {
    Invoke-WebRequest $Url -OutFile $path -UseBasicParsing
  }
  if ((Get-FileHash $path).Hash -ne $Sha256) { throw "$Url beklenen dosya değil" }
  $path
}

$inno = Get-Checked 'https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-6.7.4.exe' `
  'a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c'
$options = '/PORTABLE=1', '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CURRENTUSER', "/DIR=`"$dir\inno`""
$p = Start-Process $inno $options -Wait -PassThru
if ($p.ExitCode) { throw "Inno Setup açılamadı: $($p.ExitCode)" }

$root = Split-Path $PSScriptRoot
$full = (Resolve-Path $Exe).Path
# Simgeyi build.rs çizer.
$icon = Get-ChildItem (Join-Path (Split-Path $full) 'build\*\out\simge.ico') |
  Sort-Object LastWriteTime | Select-Object -Last 1
if (-not $icon) { throw 'simge.ico yok; önce cargo build --release' }
$defines = @("/DExe=$full", "/DVersion=$Version", "/DIcon=$($icon.FullName)")

if (-not $Kablosuz) {
  $zip = Get-Checked 'https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip' `
    'bc44e8974191a5a2427d6c979e2dab08dbb09925f3f435dfa2f0ba3e45b6eb90'
  $cable = Join-Path $dir 'VB-CABLE'
  if (Test-Path $cable) { Remove-Item -Recurse -Force $cable }
  Expand-Archive $zip $cable
  foreach ($name in 'VBCABLE_Setup_x64.exe', 'vbaudio_cable64_win10.sys') {
    $s = Get-AuthenticodeSignature (Join-Path $cable $name)
    if ($s.Status -ne 'Valid' -or $s.SignerCertificate.Subject -notmatch '^CN=BUREL VINCENT ') {
      throw "$name dosyasının imzası beklenen değil: $($s.Status)"
    }
  }
  $defines += "/DCable=$cable"
}

$target = [IO.Path]::GetFullPath((Join-Path $root $Out))
& "$dir\inno\ISCC.exe" /Q @defines "/O$target" "$PSScriptRoot\RST-Voice-Changer.iss"
if ($LASTEXITCODE) { throw "Kurulum derlenemedi: $LASTEXITCODE" }
