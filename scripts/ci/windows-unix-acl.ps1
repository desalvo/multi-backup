# Windows PowerShell, private CI files only. The elevated runner can default
# the owner to Administrators even under a current-user-only inherited DACL.
$ErrorActionPreference = 'Stop'
$user = [Security.Principal.WindowsIdentity]::GetCurrent().User
$root = [IO.DirectoryInfo]::new($env:MB_WINDOWS_CASE)
if ($root.FullName -cnotmatch '^C:\\mb-ci-[0-9a-f]{32}\\[a-z_]+$') { throw 'Unexpected scratch path' }
foreach ($item in @($root) + $root.GetFiles()) {
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected redirect' }
    if ($item -is [IO.DirectoryInfo]) {
        $acl = [Security.AccessControl.DirectorySecurity]::new()
        $flags = [Security.AccessControl.InheritanceFlags]'ContainerInherit,ObjectInherit'
    } else {
        $acl = [Security.AccessControl.FileSecurity]::new()
        $flags = [Security.AccessControl.InheritanceFlags]::None
    }
    $acl.SetOwner($user)
    $acl.SetAccessRuleProtection($true, $false)
    $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($user, 'FullControl', $flags, 'None', 'Allow'))
    $item.SetAccessControl($acl)
    $readback = $item.GetAccessControl()
    $sid = [Security.Principal.SecurityIdentifier]
    $rules = $readback.GetAccessRules($true, $true, $sid)
    if (-not $readback.GetOwner($sid).Equals($user) -or -not $readback.AreAccessRulesProtected -or
        $rules.Count -ne 1 -or -not $rules[0].IdentityReference.Equals($user) -or
        $rules[0].AccessControlType -ne 'Allow') { throw 'Unsafe Windows fixture' }
}
