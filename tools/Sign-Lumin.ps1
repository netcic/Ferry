# Sign-Lumin.ps1
# 为 Lumin（萤火虫）安装包与可执行文件应用自签名代码签名证书。
# - 无证书时自动创建 CN=Lumin 自签名证书（RSA 2048 / SHA256 / 5 年）
# - 自动定位 signtool.exe（Windows Kits 或 NuGet 的 Microsoft.Windows.SDK.BuildTools）
# - 默认附加 RFC3161 时间戳（证书过期后签名仍有效），多服务器自动回退；-NoTimestamp 可跳过
# - -InstallRoot：将证书导入 CurrentUser\Root 与 TrustedPublisher，使本机信任该签名
[CmdletBinding()]
param(
    [string]$ExePath,
    [string]$Subject = "CN=Lumin",
    [string[]]$TimestampServer = @('http://timestamp.digicert.com', 'http://timestamp.sectigo.com'),
    [switch]$NoTimestamp,
    [switch]$InstallRoot
)

$ErrorActionPreference = 'Stop'

if (-not $ExePath) {
    $ExePath = Join-Path $PSScriptRoot "..\desktop\artifacts\lumin-desktop.exe"
}
if (-not (Test-Path $ExePath)) { throw "找不到目标文件: $ExePath" }
$ExePath = (Resolve-Path $ExePath).Path

function Find-SignTool {
    $candidates = @()
    $candidates += Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue
    $nugetRoot = (& dotnet nuget locals global-packages --list 2>$null) -replace '^global-packages:\s*', ''
    if ($nugetRoot) {
        $candidates += Get-ChildItem (Join-Path $nugetRoot.Trim() "microsoft.windows.sdk.buildtools\*\bin\*\x64\signtool.exe") -ErrorAction SilentlyContinue
    }
    $candidates | Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
}

$signtool = Find-SignTool
if (-not $signtool) { throw "未找到 signtool.exe，请安装 Windows SDK 或还原 Microsoft.Windows.SDK.BuildTools。" }
Write-Host "signtool: $signtool"

$cert = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
    Where-Object { $_.Subject -eq $Subject } |
    Sort-Object NotAfter -Descending |
    Select-Object -First 1

if (-not $cert) {
    Write-Host "未找到 $Subject 代码签名证书，正在创建自签名证书..."
    $cert = New-SelfSignedCertificate -Subject $Subject -Type CodeSigningCert `
        -CertStoreLocation Cert:\CurrentUser\My -KeyAlgorithm RSA -KeyLength 2048 `
        -HashAlgorithm SHA256 -NotAfter (Get-Date).AddYears(5)
}
Write-Host "证书: $($cert.Subject) [$($cert.Thumbprint)] 有效期至 $($cert.NotAfter.ToString('yyyy-MM-dd'))"

$signed = $false
if ($NoTimestamp) {
    & $signtool sign /fd SHA256 /sha1 $cert.Thumbprint /d "Lumin 萤火虫" $ExePath | Out-Host
    if ($LASTEXITCODE -eq 0) { $signed = $true }
}
else {
    foreach ($server in $TimestampServer) {
        Write-Host "时间戳服务器: $server"
        & $signtool sign /fd SHA256 /td SHA256 /tr $server /sha1 $cert.Thumbprint /d "Lumin 萤火虫" $ExePath | Out-Host
        if ($LASTEXITCODE -eq 0) { $signed = $true; break }
        Write-Warning "通过 $server 签名失败，尝试下一个时间戳服务器..."
    }
}
if (-not $signed) {
    throw "signtool 签名失败。若是时间戳服务器不可达，可加 -NoTimestamp 跳过时间戳（证书过期后签名将失效）。"
}

$sig = Get-AuthenticodeSignature $ExePath
Write-Host "签名状态: $($sig.Status) - $($sig.StatusMessage)"
if ($sig.TimeStamperCertificate) {
    Write-Host "时间戳副署: $($sig.TimeStamperCertificate.Subject)"
}
elseif (-not $NoTimestamp) {
    Write-Warning "未检测到时间戳副署。"
}

if ($InstallRoot) {
    $cerFile = Join-Path $env:TEMP "Lumin-CodeSign.cer"
    Export-Certificate -Cert $cert -FilePath $cerFile -Force | Out-Null
    Import-Certificate -FilePath $cerFile -CertStoreLocation Cert:\CurrentUser\Root | Out-Null
    Import-Certificate -FilePath $cerFile -CertStoreLocation Cert:\CurrentUser\TrustedPublisher | Out-Null
    Remove-Item $cerFile -Force -ErrorAction SilentlyContinue
    Write-Host "证书已导入 CurrentUser\Root 与 CurrentUser\TrustedPublisher（本机信任）。"
    $sig = Get-AuthenticodeSignature $ExePath
    Write-Host "重新验证: $($sig.Status) - $($sig.StatusMessage)"
    if ($sig.Status -ne 'Valid') { throw "签名验证失败: $($sig.Status) - $($sig.StatusMessage)" }
}
elseif ($sig.Status -eq 'UnknownError') {
    Write-Host "提示: 自签名证书尚未被本机信任（状态 UnknownError 属预期）。加 -InstallRoot 可导入本机信任；分发时需使用受信 CA 证书。"
}
