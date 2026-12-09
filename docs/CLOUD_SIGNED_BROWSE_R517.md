# Signed cloud folder metadata explorer — r517

Supported candidate modules: google-drive, onedrive, dropbox, box. Use a protected dedicated read-only OAuth token/config and an owner-private profile with `provider`, `access: "browse-read"` and `config`. Config retains exact principal_id, parent_id, optional OneDrive drive_id and token_file. No ambient credentials.

Invoke the existing local `plugins dynamic-execute` with role b-in, installed signed module and policy, host, private request and deadline. Request example:

```json
{
  "operation": "cloud-folder-browse-v1",
  "profile": "/absolute/private/browse-profile.json",
  "limit": 40,
  "confirm": "BROWSE-CLOUD:google-drive:ACCOUNT:-:PARENT"
}
```

The confirmation binds provider, account, drive (dash if absent), and exact parent. Two independent fresh first-page reads must match; folder/account checks before and after each. The receipt includes only normalized names, IDs, kind, file size and version, truncation and excluded unsupported count. Provider-native documents/shortcuts and remote items are excluded. Never treat the returned metadata as an independent content digest. Use existing signed exact-object import/recovery with separately supplied SHA256. A truncated page is incomplete; no continuation token or URL is exposed, and no arbitrary URL is accepted. No full explorer navigation, mount, raw mutation, iCloud browsing or legacy web gateway restoration yet. Real account qualification pending.

Italiano: la navigazione firmata riparte con metadati della prima pagina (massimo 40), account/cartella esatti e doppia lettura. Il risultato non è un inventario completo quando truncated è true, non certifica hash dei contenuti e non espone credenziali/URL firmati. Nessun fallback statico.

## r518 — iCloud

The iCloud module uses the same operation but its dedicated profile also includes `remote_parent`, `config_sha256`, `ram_stage` and optional operation_timeout_seconds. Confirmation: `BROWSE-ICLOUD:CONFIG_SHA256:icloud:EXACT/PARENT`. Two fresh isolated listings must agree. At most 4096 direct children and 1 MiB raw metadata; oversize snapshots fail, not silently truncate. Request limit 1–40, optional offset; nonzero offset must include the preceding snapshot_sha256. Any change requires restarting the browse. Returned digest is only normalized metadata, not content. No Apple account identity/version claim beyond the pinned config. No raw rclone output or signed URLs. Other four providers currently expose the first page only.
