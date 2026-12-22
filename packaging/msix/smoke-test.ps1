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
  Start-Sleep -Seconds 3

  # 以 .tndb 檔案啟動，確認檔案路徑放在啟動參數（App 由此得知要開啟哪個檔案）
  Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class FileActivation {
  [ComImport, Guid("2e941141-7f97-4756-ba1d-9decde894a3d"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IApplicationActivationManager {
    [PreserveSig] int ActivateApplication([MarshalAs(UnmanagedType.LPWStr)] string id, [MarshalAs(UnmanagedType.LPWStr)] string args, int options, out uint pid);
    [PreserveSig] int ActivateForFile([MarshalAs(UnmanagedType.LPWStr)] string id, IntPtr items, [MarshalAs(UnmanagedType.LPWStr)] string verb, out uint pid);
  }
  [ComImport, Guid("45BA127D-10A8-46EA-8AB7-56EA9078943C")]
  class ApplicationActivationManager { }
  [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
  static extern void SHCreateItemFromParsingName(string path, IntPtr context, ref Guid iid, out IntPtr item);
  [DllImport("shell32.dll", PreserveSig = false)]
  static extern void SHCreateShellItemArrayFromShellItem(IntPtr item, ref Guid iid, out IntPtr items);
  public static uint Open(string appId, string path) {
    Guid itemId = new Guid("43826d1e-e718-42ee-bc55-a1e261c37bfe");
    Guid arrayId = new Guid("b63ea76d-1f85-456f-a19c-48159efa858b");
    IntPtr item, items;
    uint pid;
    SHCreateItemFromParsingName(path, IntPtr.Zero, ref itemId, out item);
    SHCreateShellItemArrayFromShellItem(item, ref arrayId, out items);
    var manager = (IApplicationActivationManager)new ApplicationActivationManager();
    Marshal.ThrowExceptionForHR(manager.ActivateForFile(appId, items, null, out pid));
    return pid;
  }
}
'@
  $file = Join-Path $env:USERPROFILE '測試 資料庫.tndb'
  Set-Content -Path $file -Value 'test'
  try {
    $opened = [FileActivation]::Open("$($pkg.PackageFamilyName)!$appId", $file)
    $commandLine = (Get-CimInstance Win32_Process -Filter "ProcessId = $opened").CommandLine
    Write-Host "以檔案啟動：$commandLine"
    if (-not $commandLine -or -not $commandLine.Contains($file)) { throw '啟動參數裡沒有檔案路徑，對 .tndb 點兩下時無法開啟該檔案。' }
    Stop-Process -Id $opened -Force
  } finally {
    Remove-Item $file -Force -ErrorAction SilentlyContinue
  }
} finally {
  Get-AppxPackage -Name $identity.name | Remove-AppxPackage -ErrorAction SilentlyContinue
  Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
}
