$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$archive = Join-Path $env:RUNNER_TEMP 'guest.tar.gz'
if ((Get-FileHash $archive -Algorithm SHA256).Hash.ToLowerInvariant() -cne $env:IMAGE_SHA256) { throw 'Unexpected Linux image' }
$opts = @('--locked','--manifest-path','rust/Cargo.toml','--bin','multi-backup-agent')
$events = cargo test @opts --no-run --message-format=json
$bins = @($events | ConvertFrom-Json | Where-Object { $_.target.name -eq 'multi-backup-agent' -and $_.profile.test -and $_.executable })
if ($bins.Count -ne 1) { throw 'Expected one native Windows test harness' }
cargo build @opts
$agent = (Resolve-Path '.\rust\target\debug\multi-backup-agent.exe').Path
$name = 'mb-ci-' + [guid]::NewGuid().ToString('N')
$lab = Join-Path 'C:\' $name
$distribution = Join-Path $env:RUNNER_TEMP $name
$imported = $false
try {
    $dir = New-Item -ItemType Directory -Path $lab
    $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User
    $acl = [System.Security.AccessControl.DirectorySecurity]::new()
    $acl.SetOwner($sid)
    $acl.SetAccessRuleProtection($true, $false)
    $acl.AddAccessRule([System.Security.AccessControl.FileSystemAccessRule]::new($sid,'FullControl','ContainerInherit,ObjectInherit','None','Allow'))
    Set-Acl -LiteralPath $dir.FullName -AclObject $acl
    wsl.exe --import $name $distribution $archive --version 1
    $imported = $true
    python scripts/ci/windows-unix-driver.py --lab $lab --test $bins[0].executable --cli $agent
} finally {
    try {
        if ($imported) { wsl.exe --unregister $name }
    } finally {
        if ($dir) { Remove-Item -LiteralPath $lab -Recurse -Force }
    }
}
