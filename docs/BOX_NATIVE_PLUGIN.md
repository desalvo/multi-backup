# Box native signed plugin — r346 / plugin nativo firmato Box

**Status / Stato:** CANDIDATE, all four roles. Linux operation; package builds target x86_64/arm64 on all six supported OS/CPU targets, other OS execution rejects. Requires real account qualification. Not full account backup, version history, retention/ACL management, WORM or bulk sync.

## Configuration / Configurazione

Owner-private directories and files, separate scoped OAuth identities for backup-read, archive-write, recovery-read and restore-write. Profile: `{"provider":"box","access":"backup-read","config":"/private/box/read.json"}`. Config: `{"provider":"box","principal_id":"123","parent_id":"456","token_file":"/private/box/token"}`. IDs are numeric, explicit non-root folder; no administrator token in production. Token file contains a short-lived access token, no command-line or ambient environment token. Use independently attested SHA-256, bytes and Box file_version.id.

| Role | Operation / Operazione |
|---|---|
| B-In | Exact file ID, version, bytes, SHA256, age recipient, new .age file. Verify account, folder, version and content before publishing encrypted local file. |
| B-Out | Authenticated local .age, identity, bytes, SHA256, archive-*.age name, exact confirmation. Native new-file multipart upload (never upload new version over existing file), verify independent readback; retain returned ID/version. |
| R-In | Exact ciphertext file ID/version, bytes/hash, age identity, new local .age. Authenticate before publication. |
| R-Out | Exact age ciphertext and decrypted bytes/hash, restored-* name and explicit confirmation; native new-file upload, reject conflicts, independent readback. |

Confirm: `NEW-CLOUD:box:123:-:456:archive-fixture.age:-` for B-Out, analogous restored-* for R-Out. Source requests use profile/id/version/bytes/sha256/destination plus recipient (B-In) or identity (R-In). Output requests use profile/archive/identity/bytes/sha256/name/confirm; optional rate in bytes/s. B-In/R-Out max 8 MiB, B-Out/R-In max 16 MiB. The broker installs only trusted signed packages; use dynamic-execute. The raw cloud browser facade is distinct from backup tasks. No automatic remote delete or purge.

IT: ogni ruolo usa un profilo privato distinto; B-In cifra il singolo file esatto, B-Out pubblica esclusivamente un archivio cifrato autenticato, R-In recupera ciphertext verificato e R-Out crea un nuovo file senza sovrascrittura. In caso di esito incerto non riprovare alla cieca; verificare l'ID del file creato. Conservare ID/versione, byte, hash e ricevuta in luogo protetto. Le URL temporanee di download non vengono registrate e non ricevono il token OAuth. Retention e cancellazioni Box rimangono separate.

Official API references: https://developer.box.com/reference/post-files-content and https://developer.box.com/reference/get-files-id-content .
