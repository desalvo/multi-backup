# Lab-only signing on a fresh Windows runner. Never import trust on a client.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:GITHUB_REPOSITORY -ne 'desalvo/multi-backup' -or
    $env:GITHUB_REF -ne 'refs/heads/feature/r423-independent-virtual-storage' -or
    (git rev-parse HEAD) -ne $env:GITHUB_SHA) { throw 'Unexpected signing context' }

function Get-Digest([string]$File) {
    return (Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash.ToLowerInvariant()
}
function Confirm-Image([string]$File) {
    $s = Get-AuthenticodeSignature -LiteralPath $File
    if ($s.Status -ne 'Valid' -or $s.SignerCertificate.Thumbprint -ne $pin) { throw 'Unexpected signer or signature' }
    & $tool verify /pa /q $File
    if ($LASTEXITCODE -ne 0) { throw 'SignTool rejected image' }
}
$tool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe' -File |
    Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
$inno = 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
if (!$tool -or !(Test-Path $inno)) { throw 'Missing Windows tools' }
$dest = Join-Path $env:RUNNER_TEMP 'sealed'
New-Item -ItemType Directory -Path $dest, 'installers' | Out-Null
$folders = @{ desktop='dist-rust-win'; agent='dist-agent-windows' }
$inputs = @{ desktop=$env:DESKTOP_SHA; agent=$env:AGENT_SHA }
foreach ($part in $folders.Keys) {
    $archive = Join-Path $env:RUNNER_TEMP "inputs\$part.zip"
    if ((Get-Digest $archive) -cne $inputs[$part]) { throw 'Windows input hash mismatch' }
    Expand-Archive -LiteralPath $archive -DestinationPath $folders[$part]
}
$certFile = Join-Path $dest 'RC3-Windows-LAB.cer'
$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=Multi Backup RC3 LAB ONLY' -KeyAlgorithm RSA -KeyLength 3072 -HashAlgorithm SHA256 -KeyExportPolicy NonExportable -CertStoreLocation Cert:\CurrentUser\My -NotAfter ([datetime]::UtcNow.AddDays(10))
$pin = $cert.Thumbprint
$gui = 'multi-backup-0.1.0-rc3-r654-windows-x64'
$agent = 'multi-backup-agent-0.1.0-rc3-r654-windows-x64'
$files = @{}
try {
    Export-Certificate -Cert $cert -FilePath $certFile -Type CERT | Out-Null
    Import-Certificate -FilePath $certFile -CertStoreLocation Cert:\LocalMachine\Root | Out-Null
    foreach ($path in @('dist-rust-win\MultiBackupRust.exe','dist-rust-win\bin\multi-backup-native.exe','dist-agent-windows\multi-backup-agent.exe')) {
        & $tool sign /fd SHA256 /sha1 $pin /q $path
        if ($LASTEXITCODE -ne 0) { throw 'Signing failed' }
        Confirm-Image $path
    }
    $sign = '/Smb=$q' + $tool + '$q sign /fd SHA256 /sha1 ' + $pin + ' /q $f'
    foreach ($part in @('desktop','agent')) {
        $app = if ($part -eq 'desktop') { 'native' } else { 'agent' }
        $old = if ($part -eq 'desktop') { 'rust' } else { 'agent' }
        $name = if ($part -eq 'desktop') { "$gui.exe" } else { "$agent.exe" }
        & $inno '/DMB_RC3_SIGN' $sign "packaging/windows/rust-$app-preview.iss"
        if ($LASTEXITCODE -ne 0) { throw 'Inno compilation failed' }
        $setup = Join-Path $dest $name
        Move-Item -LiteralPath "installers/multi-backup-$old-preview-windows-x64.exe" -Destination $setup
        Confirm-Image $setup
        $files[$name] = Get-Digest $setup
        $install = Join-Path $env:RUNNER_TEMP "installed-$part"
        $process = Start-Process -FilePath $setup -ArgumentList ('/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR="' + $install + '"') -Wait -PassThru
        if ($process.ExitCode -ne 0) { throw 'Installer failed' }
        Confirm-Image (Join-Path $install 'unins000.exe')
        $src = (Resolve-Path $folders[$part]).Path
        foreach ($f in (Get-ChildItem -LiteralPath $src -File -Recurse)) {
            $to = Join-Path $install ([IO.Path]::GetRelativePath($src,$f.FullName))
            if ((Get-Digest $to) -ne (Get-Digest $f.FullName)) { throw 'Installed content changed' }
        }
        if ($part -eq 'desktop') {
            $test = Start-Process -FilePath "$install\MultiBackupRust.exe" -ArgumentList '--self-test' -Wait -PassThru
            if ($test.ExitCode -ne 0) { throw 'GUI self-test failed' }
            & "$install\bin\multi-backup-native.exe" --version
        } else {
            & "$install\multi-backup-agent.exe" --version
        }
        if ($LASTEXITCODE -ne 0) { throw 'Installed executable failed' }
    }
    $zip = Join-Path $dest "$gui.zip"
    [IO.Compression.ZipFile]::CreateFromDirectory((Resolve-Path $folders.desktop).Path, $zip)
    $files["$gui.zip"] = Get-Digest $zip
    $damaged = Join-Path $env:RUNNER_TEMP 'damaged.exe'
    $bytes = [IO.File]::ReadAllBytes((Resolve-Path 'dist-rust-win\bin\multi-backup-native.exe').Path)
    $bytes[64] = $bytes[64] -bxor 1
    [IO.File]::WriteAllBytes($damaged,$bytes)
    $tamper = (Get-AuthenticodeSignature -LiteralPath $damaged).Status.ToString()
    if ($tamper -ne 'HashMismatch') { throw 'Tamper control failed' }
    $receipt = @{
        source=$env:GITHUB_SHA; run=$env:GITHUB_RUN_ID; trust='disposable-lab-only'; publicly_trusted=$false
        cert_sha256=(Get-Digest $certFile); desktop=$inputs.desktop; agent=$inputs.agent
        tamper=$tamper; verified=7; installed=2; files=$files
    }
    $receipt | ConvertTo-Json -Depth 4 | Set-Content -Encoding utf8NoBOM (Join-Path $dest 'RC3-Windows.json')
    Write-Output "RC3 Windows LAB SHA256 $($receipt.cert_sha256)"
} finally {
    try {
        if (Test-Path "Cert:\LocalMachine\Root\$pin") { Remove-Item -LiteralPath "Cert:\LocalMachine\Root\$pin" -Force }
    } finally {
        Remove-Item -LiteralPath "Cert:\CurrentUser\My\$pin" -DeleteKey -Force
    }
}
