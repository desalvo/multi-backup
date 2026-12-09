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
