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

function Test-ProductMetadata($Info) {
    # Inno 6.7.1 writes fixed-width ProductName and ProductVersion over ASCII
    # spaces in Projects/Res/{Setup,SetupLdr}.version.rc. Accept only the
    # literal pair or those exact fields. Also require the fixed PE version.
    $name = 'Multi Backup'
    $version = '0.1.0.658'
    $exact = $name.Equals($Info.ProductName) -and $version.Equals($Info.ProductVersion)
    $inno = $name.PadRight(60).Equals($Info.ProductName) -and $version.PadRight(50).Equals($Info.ProductVersion)
    return ($exact -or $inno) -and $Info.ProductMajorPart -eq 0 -and $Info.ProductMinorPart -eq 1 -and
        $Info.ProductBuildPart -eq 0 -and $Info.ProductPrivatePart -eq 658
}

function Assert-Product([string]$Path) {
    $file = Get-Item -LiteralPath $Path -ErrorAction Stop
    $info = $file.VersionInfo
    if (!(Test-ProductMetadata $info)) {
        throw "Unexpected Windows product name or version for $($file.Name) (lengths $(([string]$info.ProductName).Length), $(([string]$info.ProductVersion).Length))"
    }
}
