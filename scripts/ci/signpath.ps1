# Same checks for a disposable Windows CI run and the two external exchanges.
[CmdletBinding()]
param([Parameter(Mandatory)][ValidateSet('Lab','Prepare','Package','Verify')][string]$Phase)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$PSNativeCommandUseErrorActionPreference = $false
Set-Location (Resolve-Path "$PSScriptRoot/../..")
. "$PSScriptRoot/windows-version.ps1"
$lab = $Phase -eq 'Lab'
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:GITHUB_REPOSITORY -cne 'desalvo/multi-backup' -or
    (git rev-parse HEAD) -cne $env:GITHUB_SHA -or $env:GITHUB_REF -cne 'refs/heads/feature/r423-independent-virtual-storage') {
    throw 'Unexpected source or runner'
}
if (!$lab -and ($env:GITHUB_EVENT_NAME -ne 'workflow_dispatch' -or $env:GITHUB_ACTOR -cne 'desalvo' -or
    $env:GITHUB_RUN_ATTEMPT -ne '1' -or $env:GITHUB_REF_PROTECTED -ne 'true' -or
    $env:REVIEWED_SHA -cne $env:GITHUB_SHA -or $env:EXPECTED_CERT_SHA256 -notmatch '^[0-9a-f]{64}$')) {
    throw 'Manual approval and a pinned certificate required'
}
$tool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe' -File |
    Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
$inno = 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
if (!$tool -or !(Test-Path $inno)) { throw 'Required signing or installer tool missing' }
$pin = $env:EXPECTED_CERT_SHA256
$programs = [ordered]@{
    'MultiBackupRust.exe' = 'dist-rust-win/MultiBackupRust.exe'
    'multi-backup-native.exe' = 'dist-rust-win/bin/multi-backup-native.exe'
    'multi-backup-agent.exe' = 'dist-agent-windows/multi-backup-agent.exe'
}
$packages = [ordered]@{desktop='native'; agent='agent'}
function Get-Digest([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}
function Confirm-Image([string]$Path) {
    Assert-Product $Path
    $sig = Get-AuthenticodeSignature -LiteralPath $Path
    if ($sig.Status -ne 'Valid' -or $sig.SignatureType -ne 'Authenticode' -or
        $sig.SignerCertificate.GetCertHashString('SHA256') -ne $pin) { throw 'Untrusted origin' }
    if (!$lab -and (!$sig.TimeStamperCertificate -or
        $sig.SignerCertificate.GetNameInfo('SimpleName',$false) -cne 'SignPath Foundation')) {
        throw 'Missing timestamp or unexpected publisher'
    }
    & $tool verify /pa /all /q $Path
    if ($LASTEXITCODE -ne 0) { throw 'Windows rejected the signature' }
}
function Get-Engine([string]$Part) {
    $items = @(Get-ChildItem "engines/$Part" -Force)
    if ($items.Count -ne 1 -or $items[0].Name -notmatch '^uninst-[0-9a-z.-]+\.e(32|64)$' -or
        ($items[0].Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Unexpected Inno engine' }
    $items[0].FullName
}
function Invoke-Inno([string]$Part, [bool]$FirstPass) {
    $engineDir = Join-Path $PWD "engines/$Part"
    $iss = "packaging/windows/rust-$($packages[$Part])-preview.iss"
    # Without a SignTool, pass one must request an external signature and stop.
    $log = & $inno "/DMB_EXTERNAL=$engineDir" $iss 2>&1
    $exitCode = $LASTEXITCODE
    if (($FirstPass -and $exitCode -ne 2) -or (!$FirstPass -and $exitCode -ne 0)) {
        $log | Write-Output
        throw 'Unexpected Inno compiler result'
    }
}
function Prepare-Inputs {
    New-Item -ItemType Directory -Path 'input-apps','engines','evidence' | Out-Null
    python -I scripts/ci/signpath.py inventory evidence/windows-inputs.json
    if ($LASTEXITCODE -ne 0) { throw 'Invalid Windows components' }
    foreach ($name in $programs.Keys) {
        Copy-Item -LiteralPath $programs[$name] -Destination "input-apps/$name"
    }
    foreach ($part in $packages.Keys) {
        New-Item -ItemType Directory "engines/$part" | Out-Null
        Invoke-Inno $part $true
        Copy-Item -LiteralPath (Get-Engine $part) -Destination "input-apps/$part-uninstall.exe"
    }
    foreach ($file in Get-ChildItem 'input-apps' -File) {
        Assert-Product $file.FullName
        if ((Get-AuthenticodeSignature -LiteralPath $file.FullName).Status -ne 'NotSigned') { throw 'Unexpected signature' }
    }
}
function Confirm-Exchange([string]$Batch) {
    python -I scripts/ci/signpath.py $Batch "input-$Batch" "signed-$Batch"
    if ($LASTEXITCODE -ne 0) { throw 'Invalid signing exchange' }
    foreach ($file in Get-ChildItem "signed-$Batch" -File) { Confirm-Image $file.FullName }
}
function Build-Installers {
    Confirm-Exchange apps
    python -I scripts/ci/signpath.py inventory evidence/before-packaging.json
    if ($LASTEXITCODE -ne 0 -or (Get-Digest 'evidence/before-packaging.json') -ne (Get-Digest 'evidence/windows-inputs.json')) {
        throw 'Packaging inputs changed between jobs'
    }
    foreach ($name in $programs.Keys) {
        Copy-Item "signed-apps/$name" -Destination $programs[$name] -Force
    }
    New-Item -ItemType Directory 'input-setup' | Out-Null
    foreach ($part in $packages.Keys) {
        Copy-Item "signed-apps/$part-uninstall.exe" -Destination (Get-Engine $part) -Force
        Invoke-Inno $part $false
        $prefix = if ($part -eq 'desktop') { 'rust' } else { 'agent' }
        $dest = "input-setup/$part-setup.exe"
        Move-Item "installers/multi-backup-$prefix-preview-windows-x64.exe" -Destination $dest
        Assert-Product $dest
        if ((Get-AuthenticodeSignature $dest).Status -ne 'NotSigned') { throw 'Already signed installer' }
    }
}
function Test-Installers {
    Confirm-Exchange apps
    Confirm-Exchange setup
    python -I scripts/ci/signpath.py packaged evidence/packaged.json
    if ($LASTEXITCODE -ne 0) { throw 'Packaged inventory failed' }
    foreach ($name in $programs.Keys) {
        if ((Get-Digest $programs[$name]) -ne (Get-Digest "signed-apps/$name")) { throw 'Program changed after signing' }
    }
    New-Item -ItemType Directory 'verified' | Out-Null
    foreach ($part in $packages.Keys) {
        $payload = if ($part -eq 'desktop') { 'dist-rust-win' } else { 'dist-agent-windows' }
        $setup = (Resolve-Path "signed-setup/$part-setup.exe").Path
        $dest = Join-Path $env:RUNNER_TEMP "mb-check-$part"
        if (Test-Path $dest) { throw 'Test directory already exists' }
        $argsInstall = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /DIR="' + $dest + '"'
        $process = Start-Process -FilePath $setup -ArgumentList $argsInstall -Wait -PassThru
        if ($process.ExitCode -ne 0) { throw 'Installation failed' }
        $uninstaller = Join-Path $dest 'unins000.exe'
        Confirm-Image $uninstaller
        if ((Get-Digest $uninstaller) -ne (Get-Digest "signed-apps/$part-uninstall.exe")) { throw 'Uninstaller changed' }
        $source = (Resolve-Path $payload).Path
        foreach ($file in Get-ChildItem $source -Recurse -File) {
            $to = Join-Path $dest ([IO.Path]::GetRelativePath($source,$file.FullName))
            if ((Get-Digest $to) -ne (Get-Digest $file.FullName)) { throw 'Installed file differs' }
        }
        if ($part -eq 'desktop') {
            Confirm-Image "$dest/MultiBackupRust.exe"
            Confirm-Image "$dest/bin/multi-backup-native.exe"
            $smoke = Start-Process "$dest/MultiBackupRust.exe" -ArgumentList '--self-test' -Wait -PassThru
            if ($smoke.ExitCode -ne 0) { throw 'Desktop self-test failed' }
            & "$dest/bin/multi-backup-native.exe" --version
        } else {
            Confirm-Image "$dest/multi-backup-agent.exe"
            & "$dest/multi-backup-agent.exe" --version
        }
        if ($LASTEXITCODE -ne 0) { throw 'Installed program failed' }
        $remove = Start-Process $uninstaller -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -Wait -PassThru
        if ($remove.ExitCode -ne 0) { throw 'Uninstall failed' }
        for ($i=0; $i -lt 20 -and (Test-Path $uninstaller); $i++) { Start-Sleep -Seconds 1 }
        if ((Test-Path $dest) -and (Get-ChildItem $dest -Recurse -File -Force | Where-Object Extension -in '.exe','.dll')) {
            throw 'Uninstall left executable files'
        }
        Copy-Item $setup -Destination "verified/$part-setup.exe"
    }
    $probe = Join-Path $env:RUNNER_TEMP 'mb-corrupted.exe'
    $bytes = [IO.File]::ReadAllBytes((Resolve-Path 'signed-apps/multi-backup-native.exe').Path)
    $bytes[64] = $bytes[64] -bxor 1
    [IO.File]::WriteAllBytes($probe,$bytes)
    if ((Get-AuthenticodeSignature $probe).Status -ne 'HashMismatch') { throw 'Tamper control failed' }
    [IO.Compression.ZipFile]::CreateFromDirectory((Resolve-Path 'dist-rust-win').Path, (Join-Path $PWD 'verified/desktop.zip'))
    $hashes = @{}
    foreach ($file in Get-ChildItem 'verified' -File) { $hashes[$file.Name] = Get-Digest $file.FullName }
    @{source=$env:GITHUB_SHA; run=$env:GITHUB_RUN_ID; attempt=$env:GITHUB_RUN_ATTEMPT; lab=$lab
      certificate=$pin; verified=7; uninstalled=2; tamper='HashMismatch'; files=$hashes
    } | ConvertTo-Json -Depth 3 | Set-Content -Encoding utf8NoBOM 'evidence/windows-check.json'
}
function Invoke-LabSigning([string]$Batch) {
    if (!$lab) { throw 'No fallback to local signing' }
    Copy-Item "input-$Batch" -Destination "signed-$Batch" -Recurse
    foreach ($file in Get-ChildItem "signed-$Batch" -File) {
        & $tool sign /fd SHA256 /sha1 $cert.Thumbprint /q $file.FullName
        if ($LASTEXITCODE -ne 0) { throw 'Lab signing failed' }
    }
}
switch ($Phase) {
    Prepare { Prepare-Inputs }
    Package { Build-Installers }
    Verify  { Test-Installers }
    Lab {
        Prepare-Inputs
        $cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject 'CN=Multi Backup CI LAB ONLY' -KeyAlgorithm RSA -KeyLength 3072 -HashAlgorithm SHA256 -KeyExportPolicy NonExportable -CertStoreLocation Cert:\CurrentUser\My -NotAfter ([datetime]::UtcNow.AddDays(1))
        try {
            $pin = $cert.GetCertHashString('SHA256')
            $cer = Join-Path $env:RUNNER_TEMP 'mb-lab.cer'
            Export-Certificate -Cert $cert -FilePath $cer -Type CERT | Out-Null
            Import-Certificate -FilePath $cer -CertStoreLocation Cert:\LocalMachine\Root | Out-Null
            Invoke-LabSigning apps
            Build-Installers
            Invoke-LabSigning setup
            Test-Installers
        } finally {
            try {
                if (Test-Path "Cert:\LocalMachine\Root\$($cert.Thumbprint)") {
                    Remove-Item "Cert:\LocalMachine\Root\$($cert.Thumbprint)" -Force
                }
            } finally {
                Remove-Item "Cert:\CurrentUser\My\$($cert.Thumbprint)" -DeleteKey -Force
            }
        }
    }
}
# Do not propagate the expected first-pass Inno exit code to the Actions shell.
exit 0
