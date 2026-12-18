<#
.SYNOPSIS
  把已經建置好的 TheraNotes 包成 Microsoft Store 用的 MSIX。

.DESCRIPTION
  先執行 `npm run tauri build`，再執行這支腳本。腳本會：
    1. 從 src-tauri/tauri.conf.json 讀版本，轉成 Store 要求的四段版號（x.y.z.0）。
    2. 把執行檔、tauri.windows.conf.json 列出的資源（OpenSSL DLL）與圖示排進暫存資料夾。
    3. 用 AppxManifest.template.xml 與 identity.json 產生 AppxManifest.xml。
    4. 用 Windows SDK 的 makepri、makeappx 產生 .msix。

  產生的 MSIX 沒有簽章。上傳到 Partner Center 後由 Microsoft 簽署，所以不需要任何憑證。
  完整說明見 docs/MICROSOFT_STORE.md。

.PARAMETER Target
  Rust 的 target triple。有指定 --target 建置時要帶同一個值，例如 x86_64-pc-windows-msvc。

.PARAMETER Publisher
  覆寫 identity.json 的 publisher（Partner Center 的 Package/Identity/Publisher，CN=...）。

.PARAMETER AllowTestPublisher
  identity.json 還沒填 publisher 時，改用測試用的 Publisher 打包，只用來確認打包流程沒壞。
  這樣產生的檔案不能上傳到 Store，檔名會標上 TEST。

.EXAMPLE
  pwsh packaging/msix/build-msix.ps1
#>
[CmdletBinding()]
param(
  [string]$Target = '',
  [string]$Publisher = '',
  [string]$OutDir = '',
  [switch]$AllowTestPublisher
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$tauriDir = Join-Path $repoRoot 'src-tauri'
if (-not $OutDir) { $OutDir = Join-Path $repoRoot 'dist-msix' }

# Package Family Name 尾端的 Publisher ID：Publisher 字串（UTF-16LE）的 SHA-256 前 8 個位元組，
# 以 Crockford base32 編成 13 個字元。用來確認填入的 Publisher 與 Store 上的套件相符。
function Get-PublisherId([string]$PublisherName) {
  $sha = [System.Security.Cryptography.SHA256]::Create()
  try { $hash = $sha.ComputeHash([System.Text.Encoding]::Unicode.GetBytes($PublisherName)) }
  finally { $sha.Dispose() }
  $bits = (($hash[0..7] | ForEach-Object { [Convert]::ToString($_, 2).PadLeft(8, '0') }) -join '') + '0'
  $alphabet = '0123456789abcdefghjkmnpqrstvwxyz'
  $id = ''
  for ($i = 0; $i -lt 65; $i += 5) { $id += $alphabet[[Convert]::ToInt32($bits.Substring($i, 5), 2)] }
  return $id
}

function Find-SdkTool([string]$Name) {
  $cmd = Get-Command $Name -ErrorAction SilentlyContinue
  if ($cmd) { return $cmd.Source }
  $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
  $found = Get-ChildItem -Path $kits -Filter $Name -Recurse -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match '\\(10\.[\d.]+)\\x64\\' } |
    Sort-Object { [version]([regex]::Match($_.FullName, '\\(10\.[\d.]+)\\x64\\').Groups[1].Value) } |
    Select-Object -Last 1
  if (-not $found) { throw "找不到 $Name，請安裝 Windows SDK。/ $Name not found; install the Windows SDK." }
  return $found.FullName
}

function Invoke-Tool([string]$Exe, [string[]]$Arguments) {
  Write-Host "> $(Split-Path $Exe -Leaf) $($Arguments -join ' ')"
  & $Exe @Arguments
  if ($LASTEXITCODE -ne 0) { throw "$(Split-Path $Exe -Leaf) 失敗（exit code $LASTEXITCODE）" }
}

function Resize-Png([string]$Source, [string]$Destination, [int]$Size) {
  $src = [System.Drawing.Image]::FromFile($Source)
  try {
    $bmp = New-Object System.Drawing.Bitmap($Size, $Size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    try {
      $g = [System.Drawing.Graphics]::FromImage($bmp)
      try {
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
        $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
        $g.Clear([System.Drawing.Color]::Transparent)
        $g.DrawImage($src, 0, 0, $Size, $Size)
      } finally { $g.Dispose() }
      $bmp.Save($Destination, [System.Drawing.Imaging.ImageFormat]::Png)
    } finally { $bmp.Dispose() }
  } finally { $src.Dispose() }
}

function ConvertTo-XmlText([string]$Text) { return [System.Security.SecurityElement]::Escape($Text) }

# --- 讀設定 ---
$identity = Get-Content (Join-Path $PSScriptRoot 'identity.json') -Raw -Encoding utf8 | ConvertFrom-Json
$tauriConf = Get-Content (Join-Path $tauriDir 'tauri.conf.json') -Raw -Encoding utf8 | ConvertFrom-Json

if ($tauriConf.version -notmatch '^(\d+)\.(\d+)\.(\d+)') { throw "無法解析版本：$($tauriConf.version)" }
# Store 規定第四段必須是 0
$version = "$($Matches[1]).$($Matches[2]).$($Matches[3]).0"

$isTest = $false
if (-not $Publisher) { $Publisher = $identity.publisher }
if (-not $Publisher) {
  if (-not $AllowTestPublisher) {
    throw 'packaging/msix/identity.json 的 publisher 還沒填。請填入 Partner Center「產品身分識別」頁面的 Package/Identity/Publisher（CN=...）。'
  }
  $Publisher = 'CN=TheraNotes Test Build'
  $isTest = $true
  Write-Warning 'identity.json 的 publisher 還沒填，改用測試用 Publisher。這個套件不能上傳到 Store。'
} else {
  $publisherId = Get-PublisherId $Publisher
  if ($identity.publisherId -and $publisherId -ne $identity.publisherId) {
    throw "Publisher 與 Store 上的套件不符：算出的 Publisher ID 是 $publisherId，identity.json 記錄的是 $($identity.publisherId)。請確認 Publisher 字串與 Partner Center 完全一致（含大小寫與空白）。"
  }
}

# --- 找執行檔 ---
$releaseDir = if ($Target) { Join-Path $tauriDir "target\$Target\release" } else { Join-Path $tauriDir 'target\release' }
if (-not (Test-Path $releaseDir)) { throw "找不到 $releaseDir，請先執行 npm run tauri build。" }
$exes = @(Get-ChildItem -Path $releaseDir -Filter '*.exe' -File)
if ($exes.Count -ne 1) { throw "預期 $releaseDir 裡只有一個 .exe，實際找到 $($exes.Count) 個：$($exes.Name -join ', ')" }
$exe = $exes[0]

# --- 排出套件內容 ---
$work = Join-Path $OutDir 'work'
$layout = Join-Path $work 'layout'
if (Test-Path $work) { Remove-Item $work -Recurse -Force }
New-Item -ItemType Directory -Force -Path (Join-Path $layout 'Assets') | Out-Null

Copy-Item $exe.FullName $layout

# 與 NSIS 安裝檔相同的資源（OpenSSL DLL），放在執行檔旁邊
$winConfPath = Join-Path $tauriDir 'tauri.windows.conf.json'
if (Test-Path $winConfPath) {
  $winConf = Get-Content $winConfPath -Raw -Encoding utf8 | ConvertFrom-Json
  foreach ($res in @($winConf.bundle.resources)) {
    $src = Join-Path $tauriDir $res
    if (-not (Test-Path $src)) { throw "找不到資源 $src（OpenSSL DLL 的準備方式見 README）。" }
    $dest = Join-Path $layout $res
    New-Item -ItemType Directory -Force -Path (Split-Path $dest -Parent) | Out-Null
    Copy-Item $src $dest
  }
}

# --- 圖示 ---
$icons = Join-Path $tauriDir 'icons'
$assets = Join-Path $layout 'Assets'
foreach ($name in 'StoreLogo.png', 'Square44x44Logo.png', 'Square71x71Logo.png', 'Square150x150Logo.png') {
  Copy-Item (Join-Path $icons $name) $assets
}
# 工作列、開始功能表清單與 Alt+Tab 用的各尺寸圖示。unplated 版本讓工作列直接顯示圖示，不加底色方塊。
Add-Type -AssemblyName System.Drawing
$master = Join-Path $icons 'icon.png'
foreach ($size in 16, 24, 32, 48, 256) {
  $base = Join-Path $assets "Square44x44Logo.targetsize-$size.png"
  Resize-Png $master $base $size
  Copy-Item $base (Join-Path $assets "Square44x44Logo.targetsize-${size}_altform-unplated.png")
  Copy-Item $base (Join-Path $assets "Square44x44Logo.targetsize-${size}_altform-lightunplated.png")
}

# --- manifest ---
$manifest = Get-Content (Join-Path $PSScriptRoot 'AppxManifest.template.xml') -Raw -Encoding utf8
$values = [ordered]@{
  NAME                   = $identity.name
  PUBLISHER              = $Publisher
  VERSION                = $version
  DISPLAY_NAME           = $identity.displayName
  PUBLISHER_DISPLAY_NAME = $identity.publisherDisplayName
  LANGUAGE               = $identity.language
  MIN_VERSION            = $identity.minVersion
  MAX_VERSION_TESTED     = $identity.maxVersionTested
  EXECUTABLE             = $exe.Name
  APP_DISPLAY_NAME       = $identity.appDisplayName
  DESCRIPTION            = $identity.description
}
foreach ($key in $values.Keys) {
  $manifest = $manifest.Replace("{{$key}}", (ConvertTo-XmlText ([string]$values[$key])))
}
if ($manifest -match '\{\{[A-Z_]+\}\}') { throw "manifest 範本有未填入的欄位：$($Matches[0])" }
$manifestPath = Join-Path $layout 'AppxManifest.xml'
[System.IO.File]::WriteAllText($manifestPath, $manifest, (New-Object System.Text.UTF8Encoding($false)))

# --- resources.pri（讓各尺寸圖示生效）與 MSIX ---
$makepri = Find-SdkTool 'makepri.exe'
$makeappx = Find-SdkTool 'makeappx.exe'
$priConfig = Join-Path $work 'priconfig.xml'
Invoke-Tool $makepri @('createconfig', '/cf', $priConfig, '/dq', $identity.language, '/pv', '10.0.0', '/o')
Invoke-Tool $makepri @('new', '/pr', $layout, '/cf', $priConfig, '/mn', $manifestPath, '/of', (Join-Path $layout 'resources.pri'), '/o')

$suffix = if ($isTest) { '_TEST-not-for-store' } else { '' }
$msix = Join-Path $OutDir "TheraNotes_${version}_x64$suffix.msix"
Invoke-Tool $makeappx @('pack', '/d', $layout, '/p', $msix, '/o')

Remove-Item $work -Recurse -Force

Write-Host ''
Write-Host "完成：$msix"
Write-Host "套件名稱 $($identity.name)，版本 $version，Publisher $Publisher"
if ($isTest) { Write-Host '這是測試套件，不能上傳到 Store。' }
if ($env:GITHUB_OUTPUT) {
  "msix=$msix" | Out-File -FilePath $env:GITHUB_OUTPUT -Append -Encoding utf8
  "test=$($isTest.ToString().ToLower())" | Out-File -FilePath $env:GITHUB_OUTPUT -Append -Encoding utf8
  "version=$version" | Out-File -FilePath $env:GITHUB_OUTPUT -Append -Encoding utf8
}
