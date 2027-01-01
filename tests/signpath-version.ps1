# Same assertions on Linux with pwsh and on the Windows signing runner.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. "$PSScriptRoot/../scripts/ci/windows-version.ps1"
$sample = @{
    ProductName = 'Multi Backup'
    ProductVersion = '0.1.0.658'
    ProductMajorPart = 0
    ProductMinorPart = 1
    ProductBuildPart = 0
    ProductPrivatePart = 658
}
if (!(Test-ProductMetadata $sample)) { throw 'Expected Rust fields' }
$sample.ProductName = $sample.ProductName.PadRight(60)
$sample.ProductVersion = $sample.ProductVersion.PadRight(50)
if (!(Test-ProductMetadata $sample)) { throw 'Expected Inno fields' }
foreach ($key in $sample.Keys) {
    $bad = $sample.Clone()
    if ($key -like '*Part') { $bad[$key]++ } else { $bad[$key] = $bad[$key].TrimEnd() }
    if (Test-ProductMetadata $bad) { throw "Accepted unexpected $key" }
}
foreach ($name in ('multi backup', ' Multi Backup', 'Multi Backup!', ('Multi Backup' + [char]9), ('Multi Backup' + [char]0))) {
    $bad = $sample.Clone()
    $bad.ProductName = $name.PadRight(60)
    if (Test-ProductMetadata $bad) { throw 'Accepted different product' }
}
foreach ($version in ('0.1.0.657', '0.1.0.6580', '0.1.0.658-rc', ('0.1.0.658' + [char]9))) {
    $bad = $sample.Clone()
    $bad.ProductVersion = $version.PadRight(50)
    if (Test-ProductMetadata $bad) { throw 'Accepted different version' }
}
Write-Output 'Windows resource checks passed for Rust, Inno and malformed fields.'
