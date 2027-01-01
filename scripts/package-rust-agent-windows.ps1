# Build independent Rust agent Windows x64 EXE installer. Never auto-start.
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
Set-Location (Split-Path -Parent $PSScriptRoot)
cargo test --locked --manifest-path rust/Cargo.toml --lib agent_protocol
if ($LASTEXITCODE -ne 0) { throw 'Agent protocol test failed' }
cargo test --locked --manifest-path rust/Cargo.toml --lib afs_volume
if ($LASTEXITCODE -ne 0) { throw 'AFS command validation failed' }
. "$PSScriptRoot/ci/windows-version.ps1"
Build-VersionedProgram rust/Cargo.toml multi-backup-agent
if ($LASTEXITCODE -ne 0) { throw 'Native agent compilation failed' }
$agent='rust/target/release/multi-backup-agent.exe'
if (!(Test-Path $agent)) { throw 'Missing agent exe' }
& $agent --version
if ($LASTEXITCODE -ne 0) { throw 'Agent version smoke failed' }
$stage=Join-Path (Get-Location) 'dist-agent-windows'
New-Item -ItemType Directory -Force -Path $stage | Out-Null
python -I scripts/early/pillow_rc.py windows-x64 $stage
if ($LASTEXITCODE -ne 0) { throw 'Offline wheel failed verification' }
Copy-Item $agent (Join-Path $stage 'multi-backup-agent.exe')
python -I scripts/ci/windows-helpers.py agent $stage
if ($LASTEXITCODE -ne 0) { throw 'Pinned age staging failed' }
Copy-Item 'packaging/linux/age-helper/LICENSE.age' $stage
Copy-Item 'LICENSE' $stage
Copy-Item docs/AGENTS_AFS_R039_EN.md (Join-Path $stage 'AGENT-README.md')
New-Item -ItemType Directory -Force -Path installers | Out-Null
$inno='C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
if (!(Test-Path $inno)) { throw 'Inno Setup not present' }
& $inno 'packaging/windows/rust-agent-preview.iss'
if ($LASTEXITCODE -ne 0) { throw 'Agent installer compilation failed' }
$installer='installers/multi-backup-agent-preview-windows-x64.exe'
if (!(Test-Path $installer)) { throw 'No agent installer created' }
Get-FileHash $installer -Algorithm SHA256 |
  ForEach-Object { "$($_.Hash.ToLowerInvariant())  $([System.IO.Path]::GetFileName($_.Path))" } |
  Set-Content -Encoding ascii installers/checksums-agent-windows-x64.txt
Write-Output 'Windows agent installer built; no agent registered or enabled.'
