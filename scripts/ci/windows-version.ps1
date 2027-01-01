# Windows SDK and Cargo are already present on GitHub's windows-2025 image.
# Link each resource only to its own EXE, without changing libraries or upstream files.
function Build-VersionedProgram([string]$Manifest, [string]$Program) {
    $rc = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\rc.exe' -File |
        Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
    if (!$rc) { throw 'Windows SDK resource compiler missing' }
    $base = Join-Path $env:RUNNER_TEMP $Program
    $src = Join-Path $PSScriptRoot '../../packaging/windows/product.rc'
    & $rc /nologo "/fo$base.res" $src
    if ($LASTEXITCODE -ne 0) { throw 'Failed to generate version resource' }
    cargo rustc --locked --manifest-path $Manifest --release --bin $Program -- -C "link-arg=$base.res"
    if ($LASTEXITCODE -ne 0) { throw 'Windows link failed' }
    $file = Join-Path (Split-Path $Manifest) "target/release/$Program.exe"
    Assert-Product $file
}

function Assert-Product([string]$Path) {
    $info = (Get-Item -LiteralPath $Path -ErrorAction Stop).VersionInfo
    if ($info.ProductName -cne 'Multi Backup' -or $info.ProductVersion -cne '0.1.0.658') {
        throw 'Unexpected Windows product name or version'
    }
}
