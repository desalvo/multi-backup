# Cloud drives — r507 signed-only migration / migrazione signed-only

The historical r218 raw rclone explorer, download/upload/delete, mount and portable recovery CLI/web gateway are retired; no fallback is permitted. The web remotes endpoint reports disabled features; other historical endpoints return 410 after authorization. This is an intentional development-stage capability reduction, not a feature-complete replacement. Signed exact-file tasks remain available within their existing scoped roles. iCloud write roles and signed iCloud portable recovery remain unavailable.

## Portable ZIP64 / recupero bundle

Google Drive, OneDrive, Dropbox and Box now provide a candidate signed R-In operation `cloud-portable-inspect-v1` or `cloud-portable-restore-v1` through `plugins dynamic-execute` with approved digest, private request and role-specific recovery profile. Supply logical directory, private workspace, independent backup ID and ciphertext index SHA256, total transfer budget, age identity, and an object map keyed by bundle.index.age and each ZIP volume filename. Each entry contains id, version, bytes and sha256; all must independently match the remote pinned folder and metadata. No extra or duplicate members. Restore requires a new private destination, optional selections and exact confirmation `NEW-CLOUD-PORTABLE:PROVIDER:PRINCIPAL:DRIVE_OR_DASH:PARENT_ID:DIRECTORY:BACKUP_ID:DESTINATION`. The catalog is read twice; ZIP volumes and chunks are verified, age authentication is required, and the final directory is published no-replace. No provider-side atomic multi-object snapshot claim.

Non sono più operativi i comandi storici cloud-list/download/upload/delete/mount/backup-inspect/backup-restore né la gateway web rclone. I bundle esistenti possono essere importati localmente con storage import-zip o recuperati con la nuova operazione firmata, subordinatamente al collaudo esatto. Navigazione, mount e mutazioni raw necessitano di un contratto firmato separato. Non è ammessa la scrittura iCloud. Nessuna certificazione di account reale.

Historical documentation remains in Git history.
