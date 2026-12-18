<#
.SYNOPSIS
    使用当前 Windows 用户的自签名代码签名证书为本地构建的 MouseDock.exe 签名，
    消除本机运行时的"未知发布者"确认弹窗（仅对导入该证书的本机用户生效）。
.EXAMPLE
    powershell -ExecutionPolicy Bypass -File .\scripts\sign-local.ps1
    powershell -ExecutionPolicy Bypass -File .\scripts\sign-local.ps1 -ExePath .\target\release\MouseDock.exe
#>
param(
    [string]$ExePath = "",
    [string]$Subject = "CN=Wenjun Deng (MouseDock Local)",
    [switch]$SkipRootTrust
)

$ErrorActionPreference = "Stop"

if ([string]::IsNullOrWhiteSpace($ExePath)) {
    $root = Split-Path -Parent $PSScriptRoot
    $ExePath = Join-Path $root "target\release\MouseDock.exe"
}

if (-not (Test-Path $ExePath)) {
    throw "Executable not found: $ExePath (run cargo build --release first)"
}

# 1. 查找或创建当前用户的代码签名证书（无需管理员权限）
$cert = Get-ChildItem -Path Cert:\CurrentUser\My -CodeSigningCert |
    Where-Object { $_.Subject -eq $Subject -and $_.NotAfter -gt (Get-Date).AddDays(7) } |
    Sort-Object NotAfter -Descending |
    Select-Object -First 1

if (-not $cert) {
    Write-Host "[MouseDock] Creating local code-signing cert: $Subject ..."
    $cert = New-SelfSignedCertificate `
        -Type CodeSigningCert `
        -Subject $Subject `
        -CertStoreLocation "Cert:\CurrentUser\My" `
        -KeyAlgorithm RSA `
        -KeyLength 2048 `
        -HashAlgorithm SHA256 `
        -NotAfter (Get-Date).AddYears(5)
    Write-Host "[MouseDock] Created cert thumbprint: $($cert.Thumbprint)"
} else {
    Write-Host "[MouseDock] Reusing existing cert thumbprint: $($cert.Thumbprint)"
}

# 2. 导出公钥 .cer 到产物目录，并导入 CurrentUser\TrustedPublisher（及可选 Root）
$pubBytes = $cert.Export([System.Security.Cryptography.X509Certificates.X509ContentType]::Cert)
$cerPath = Join-Path (Split-Path -Parent $ExePath) "MouseDock-LocalCert.cer"
[System.IO.File]::WriteAllBytes($cerPath, $pubBytes)
$pubCert = New-Object System.Security.Cryptography.X509Certificates.X509Certificate2(,$pubBytes)

$stores = if ($SkipRootTrust) { @("TrustedPublisher") } else { @("TrustedPublisher", "Root") }
foreach ($storeName in $stores) {
    $store = New-Object System.Security.Cryptography.X509Certificates.X509Store($storeName, "CurrentUser")
    $store.Open([System.Security.Cryptography.X509Certificates.OpenFlags]::ReadWrite)
    try {
        $exists = $store.Certificates | Where-Object { $_.Thumbprint -eq $cert.Thumbprint } | Select-Object -First 1
        if (-not $exists) {
            $store.Add($pubCert)
            Write-Host "[MouseDock] Trusted public cert -> CurrentUser\$storeName"
        }
    } finally {
        $store.Close()
    }
}

# 3. 为可执行文件签名（先尝试 RFC3161 时间戳，失败自动回退本地离线签名）
Write-Host "[MouseDock] Signing: $ExePath"
$sig = $null
try {
    $sig = Set-AuthenticodeSignature -FilePath $ExePath -Certificate $cert -HashAlgorithm SHA256 -TimestampServer "http://timestamp.digicert.com" -ErrorAction Stop
} catch {
    $sig = Set-AuthenticodeSignature -FilePath $ExePath -Certificate $cert -HashAlgorithm SHA256
}

if ($sig.Status -ne "Valid") {
    $sig = Set-AuthenticodeSignature -FilePath $ExePath -Certificate $cert -HashAlgorithm SHA256
}

$verify = Get-AuthenticodeSignature -FilePath $ExePath
Write-Host "[MouseDock] Status: $($verify.Status) | Signer: $($verify.SignerCertificate.Subject) | Cert: $cerPath"
if ($verify.Status -ne "Valid") {
    Write-Host "[MouseDock] Note: Run sign-local.ps1 once without -SkipRootTrust and click Yes on the Windows trust prompt to mark this local cert as Valid."
}
