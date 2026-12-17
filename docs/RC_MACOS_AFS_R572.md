# r572 — macOS release inputs and AFS agent integrity

## English

### Verified baseline

Linux run 50109683800 on r571 (135efb9dfc2b36adf5be5b8031a422bf319287d8) passed on AMD64 and ARM64. Both jobs verified Sigsum, the private DEB and the independent Rocky 10 RPM. Both completed hybrid and classic recovery through the Rust CLI, signed AFS package lifecycle, strict environment isolation, rejection of unsafe, missing and tampered helpers or receipts, reinstall and cleanup. The AFS lifecycle used a temporary test signer and an offline worker. Native installer run 50109683783 passed the Python, Linux ARM core, Ubuntu, Windows and macOS ARM tasks. Intel job 154503619816 spent its 85-minute budget building Homebrew dependencies and stopped while installing LLVM for Git LFS. Its DMG installation step never ran.

### macOS build inputs

Both macOS runners now fetch exact native assets directly from the official releases. The architecture-specific size and SHA-256 pins in scripts/ci/stage-macos-helpers.py come from the corresponding GitHub release asset records. Verify any change independently before review.

- [age v1.4.0](https://github.com/FiloSottile/age/releases/tag/v1.4.0), release 464878894. Check the archive and proof, the checked-in public keys and the Sigsum verifier module and command. Require verification under sigsum-generic-2025-1 before extracting age and age-keygen.
- [GitHub CLI v2.106.1](https://github.com/cli/cli/releases/tag/v2.106.1), release 468519089, and [Git LFS v3.8.1](https://github.com/git-lfs/git-lfs/releases/tag/v3.8.1), release 420940071. Their pinned archive digests provide integrity against changed downloads. Independent signature and transitive license review remain open.

Only exact ordinary members are read into a fresh private directory. No archive paths become output paths. Missing, duplicate, linked or oversized selected members abort staging. Check CPU and version before packaging, compare copied bytes before ad-hoc signing and probe the installed application again. Each application includes the three upstream license notices. Both native DMG installations, GUI launch, signature checks and installed CLI restore are mandatory. The branch wrapper disables installer uploads. Apple Developer ID signing and notarization remain separate.

### AFS agent

Use one owner-private regular profile per ID (0600 on Unix, single link, maximum 32 KiB). Review older shared files and replace them with a private copy owned by the agent. Admission, preview and upload use the digest of the same bytes from which the job was parsed. A queued job rechecks the digest before invoking the signed worker. A profile change before upload stops the transfer and retains encrypted data for review. Check the approved job, destination, status and local encrypted spool before retrying. A new approved hash is needed even for whitespace changes.

The agent checks the worker's volume ID, plaintext length, ciphertext length and SHA-256. The same opened file supplies the authenticated request body, bounded by the verified length. Unix checks reject a changed device, inode, mode, owner, link count or time stamp at the verification points. The private spool and its owner remain trusted. There is no filesystem transaction spanning the remote acknowledgement and local unlink. The existing server authorization, lease, TLS and transfer limits still apply.

For a standalone receipt, use `multi-backup-agent run --config /private/agent.json --profile read-lab --json true`. The output gives the profile hash, numeric volume ID, byte counts, ciphertext digest and upload status. Keep this metadata private. The default human-readable output remains available. The command performs a local signed backup only.

The hosted integration test initializes a real agent, previews a hybrid profile, rejects a bad module pin, and requires failure inside the signed worker with a deliberately missing mount configuration. It checks for zero published ciphertext. The separate field test requires an owner-reviewed SHA, an explicitly approved disposable VM, a dedicated PAG and a genuine mount profile. Follow [the field procedure](AFS_SIGNED_FIELD_R514.md). It exercises a read-only full dump, authenticated streamed decryption, exact recovered length and wrong-key denial. Live server upload, independent restored-volume comparison, incremental recovery and remote writes still require their own evidence. No field evidence or production approval is inferred from hosted tests.

## Italiano

### Risultati verificati e installer

Su r571 entrambi i job Linux del run 50109683800 hanno completato verifica Sigsum, DEB, RPM Rocky 10, ripristino hybrid e classic con la CLI Rust, ciclo del modulo AFS firmato offline, rifiuto delle alterazioni e pulizia. Nel run 50109683783 sono riusciti Ubuntu, Windows e macOS ARM. Su Intel la compilazione delle dipendenze Homebrew ha consumato gli 85 minuti disponibili prima della prova del DMG.

Per ciascuna architettura la CI recupera gli archivi ufficiali indicati sopra, controlla dimensione e SHA-256 e verifica la prova Sigsum di age prima dell’estrazione. Legge soltanto i file previsti in una directory privata e rifiuta duplicati, link o dimensioni anomale. Verifica versione e CPU prima della copia e dopo l’installazione. Il bundle include le licenze dei tre progetti. Restano obbligatori avvio GUI, verifica della firma ad hoc e ripristino con la CLI installata. Restano aperti firma Developer ID, notarizzazione e revisione indipendente della catena di fornitura.

### Operazioni AFS

Usare un profilo per ID, file regolare con un solo collegamento e massimo 32 KiB, accessibile solo al proprietario (0600 su Unix). Se un vecchio profilo è condiviso, prepararne una copia privata con proprietario corretto. Anteprima, autorizzazione e invio si riferiscono agli stessi byte. Anche una variazione degli spazi cambia l’hash. Se il profilo cambia durante l’attesa o prima dell’upload, controllare la nuova approvazione e lo spool cifrato prima di riprovare.

L’agente verifica ID del volume, dimensioni e SHA-256 del file cifrato. Legge l’upload dal descrittore già verificato e lo limita alla lunghezza attesa. Su Unix controlla nuovamente identità e metadati del file. La directory privata e il suo proprietario restano un confine di fiducia. Conferma remota e cancellazione locale non sono un’operazione atomica.

Il comando `multi-backup-agent run --config /private/agent.json --profile read-lab --json true` produce una ricevuta locale con hash, ID del volume, dimensioni e stato dell’invio. Trattarla come informazione riservata. La CI pubblica verifica anteprima e rifiuti dell’agente reale in assenza del mount. La prova opzionale sulla VM dedicata richiede autorizzazione del proprietario, commit verificato, PAG e cella reale. Comprende dump completo, decifratura autenticata in streaming, controllo della lunghezza e rifiuto di una chiave errata. Restano da qualificare upload al server, confronto indipendente del volume ripristinato, incrementali e scritture remote.
