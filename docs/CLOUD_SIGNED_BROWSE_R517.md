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

## r519 — bounded snapshot pagination for native cloud providers

Google Drive, OneDrive, Dropbox and Box now accept optional `offset` and `snapshot_sha256` in the same signed B-In `cloud-folder-browse-v1` request. Start with `offset: 0`; use the returned `next_offset` and `snapshot_sha256` for subsequent pages. Omitting offset keeps the r517 first-page contract. Each paginated request independently enumerates the exact provisioned folder twice, sorts normalized metadata by name then ID, and binds the SHA-256 to provider/account/drive/parent and normalized snapshot. Reject repeated cursors, duplicate normalized IDs, incomplete Google searches, changed snapshots, and oversize listings (128 pages, 4096 raw children, 1 MiB normalized metadata; 40 entries and 48 KiB max receipt). Graph continuation is reduced to an opaque skiptoken after validating the exact HTTPS host and folder endpoint; the worker reconstructs requests to fixed endpoints. No external continuation URLs or tokens are returned or accepted. No content hash, raw write, unprovisioned navigation or mount authorization. Genuine provider account and large-folder acceptance pending; timeout remains bounded by signed worker policy. This is a candidate, not qualified production behavior.

Italiano: avviare con `offset: 0`; per le pagine successive usare `next_offset` e `snapshot_sha256` della ricevuta precedente. Due enumerazioni indipendenti e digest vincolato a provider/account/drive/cartella; ogni variazione impone una nuova esplorazione. Limiti 128 pagine, 4096 figli diretti, 1 MiB metadati normalizzati, 40 elementi per ricevuta. I token restano nel worker e non vengono accettati dal chiamante. Nessun fallback, mount, scrittura o qualificazione reale dichiarata.

## r520 — web task integration (administrator, standalone Linux)

In the existing owner-private `MULTI_BACKUP_DYNAMIC_TASKS` schema-1 configuration, add `"browse_pagination": true` only to a B-In task for google-drive, onedrive, dropbox, box or icloud. Keep the existing module digest, request path, independent request SHA-256, timeout and signed module policy. The pinned request template contains exactly operation, profile, limit and confirm (the r517 example above, or the iCloud equivalent). Do not put offset or snapshot_sha256 in the template. The web server derives only these two fields. Enablement changes the opaque task revision and invalidates earlier confirmations. Each call retains the existing administrator, same-origin, CSRF, recovery approval, invocation journal, slot and timeout protections. Start/restart via the task's Open/refresh folder button; Next page uses the preceding receipt digest and next_offset. No credentials, remote path, provider, operation or arbitrary continuation can be supplied from the browser. A changed snapshot requires reopening from page zero. The web panel lists only names, types and optional sizes; no arbitrary subfolder navigation, downloads, mounts or writes. The old static gateway is still retired. Server compilation and live account validation pending.

Italiano: nella configurazione privata dei task aggiungere `"browse_pagination": true` soltanto a un task B-In dei cinque provider cloud. Il template firmato e fissato tramite SHA-256 contiene operation, profile, limit e confirm; il browser può richiedere esclusivamente offset e digest dei metadati. Ogni pagina conserva autorizzazione amministrativa, CSRF, approvazione recovery, journal e timeout; la GUI mostra nome, tipo e dimensione. Per snapshot modificato riaprire dalla prima pagina. Nessun gateway statico, navigazione arbitraria, mount o download. Collaudi reali pendenti.
