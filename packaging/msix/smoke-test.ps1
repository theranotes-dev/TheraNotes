<#
.SYNOPSIS
  把 MSIX 解開、以開發人員模式註冊並啟動一次，確認套件可以安裝與執行。

.DESCRIPTION
  給 CI 與本機測試用。會開啟 Windows 的開發人員模式（需要系統管理員權限），
  測試結束後移除註冊的套件。電腦上已經裝有 Store 版 TheraNotes 時請不要執行，
  兩者的套件名稱相同。
#>
[CmdletBinding()]
param(
  [Parameter(Mandatory)][string]$Msix,
  [int]$WaitSeconds = 20
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
# Appx 模組在 PowerShell 7 需要透過相容層載入
Import-Module Appx -UseWindowsPowerShell -WarningAction SilentlyContinue -ErrorAction SilentlyContinue

$identity = Get-Content (Join-Path $PSScriptRoot 'identity.json') -Raw -Encoding utf8 | ConvertFrom-Json
if (Get-AppxPackage -Name $identity.name) { throw "這台電腦已經裝有 $($identity.name)，為避免影響既有安裝，不執行測試。" }

$kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
$makeappx = Get-ChildItem -Path $kits -Filter makeappx.exe -Recurse | Where-Object { $_.FullName -match '\\x64\\' } | Sort-Object FullName | Select-Object -Last 1
$dir = Join-Path ([System.IO.Path]::GetTempPath()) "theranotes-msix-smoke-$PID"
& $makeappx.FullName unpack /p $Msix /d $dir /o | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'makeappx unpack 失敗' }
Get-ChildItem $dir -Recurse -File | ForEach-Object { $_.FullName.Substring($dir.Length + 1) } | Sort-Object | Write-Host

# 開發人員模式：允許註冊未簽章的套件內容
$key = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock'
New-Item -Path $key -Force | Out-Null
Set-ItemProperty -Path $key -Name AllowDevelopmentWithoutDevLicense -Value 1 -Type DWord

# manifest 宣告的 VC++ 執行階段。Store 會自動安裝，這裡要自己裝。
if (-not (Get-AppxPackage -Name 'Microsoft.VCLibs.140.00.UWPDesktop' | Where-Object Architecture -eq 'X64')) {
  $vclibs = Join-Path ([System.IO.Path]::GetTempPath()) 'Microsoft.VCLibs.x64.14.00.Desktop.appx'
  Invoke-WebRequest -Uri 'https://aka.ms/Microsoft.VCLibs.x64.14.00.Desktop.appx' -OutFile $vclibs
  Add-AppxPackage -Path $vclibs
}

Add-AppxPackage -Register (Join-Path $dir 'AppxManifest.xml')
try {
  $pkg = Get-AppxPackage -Name $identity.name
  if (-not $pkg) { throw '註冊後找不到套件' }
  Write-Host "已註冊：$($pkg.PackageFullName)"
  $manifest = [xml](Get-Content (Join-Path $dir 'AppxManifest.xml') -Raw -Encoding utf8)
  $appId = $manifest.Package.Applications.Application.Id
  $exeName = [System.IO.Path]::GetFileNameWithoutExtension($manifest.Package.Applications.Application.Executable)

  Start-Process "shell:AppsFolder\$($pkg.PackageFamilyName)!$appId"
  Start-Sleep -Seconds $WaitSeconds
  $proc = Get-Process -Name $exeName -ErrorAction SilentlyContinue
  if (-not $proc) { throw "啟動 $WaitSeconds 秒後找不到 $exeName 程序，App 可能沒有成功啟動。" }
  Write-Host "App 已啟動並持續執行（PID $($proc.Id -join ', ')）。"
  $proc | Stop-Process -Force
} finally {
  Get-AppxPackage -Name $identity.name | Remove-AppxPackage -ErrorAction SilentlyContinue
  Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
}
