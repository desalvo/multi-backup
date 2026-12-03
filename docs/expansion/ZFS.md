# OpenZFS — native snapshot send candidate

IT: Profilo privato con provider `zfs`, snapshot dataset@tag, GUID pool e snapshot. `snapshot-stream-backup` verifica le identità prima e dopo `zfs send` full non ricorsivo; byte/SHA indipendenti, stream age, nessuno spool in chiaro; pubblicazione esclusiva solo a processo concluso. B-Out/R-In/R-Out e incrementali ancora da implementare. L'operatore crea snapshot consistenti e conserva GUID/ricevute; nessuna modifica o cancellazione automatica. Accesso amministrativo/delega ZFS esplicita, Linux; supporto altri OS da qualificare.

EN: Private exact dataset snapshot and pool/snapshot GUIDs; full nonrecursive native send, pinned bytes/SHA, age encryption without plaintext spool. Verify identity before/after and process exit before new-file publication. B-Out/R-In/R-Out, incrementals, lifecycle integration pending. Explicit administrative/delegated authority; no automatic deletion.

Lab evidence: CI 47124198148 native-snapshot (zfs) passed genuine ZFS pool, full send and independent receive, content/mode/hardlink plus preserved snapshot GUID. B-In lab only; plugin R-Out still Planned.

## B-Out / R-In candidate

IT: Deposito separato su dataset/subvolume nativo identificato da GUID/UUID e dev/inode della directory privata multi-backup-archives. snapshot-archive-upload autentica age e SHA prima di creare il nuovo file, verifica la rilettura; snapshot-archive-recover verifica byte/SHA e age prima della pubblicazione locale. Nessuna cancellazione, sovrascrittura o receive nativa. Conservare ricevute e hash indipendenti; archivi incompleti richiedono riconciliazione amministrativa. EN: Dedicated native dataset/subvolume and pinned private archive namespace; authenticated create-only ciphertext upload, independent readback and pinned age recovery to a new local file. No native receive or automatic purge.

## R-Out candidate: snapshot-stream-restore

IT: Solo stream full fidato prodotto da B-In, byte/SHA plaintext e ciphertext attestati fuori banda. Prima passata age completa e validazione del tipo/identità del native stream, seconda passata verso receive senza force/rollback. ZFS: pool e parent GUID esatti, parent non montabile, nuovo child restored-* non montato, readonly/canmount=off. Btrfs: filesystem top-level dedicato vuoto, UUID esatto, root-owned 0700, nodev/nosuid/noexec, receive --chroot, UUID ricevuto e readonly verificati; protocollo 1, niente subvolumi multipli o file speciali. Non accettare stream non fidati. Nessuna cancellazione automatica dopo errore. Incrementali non ancora supportati. EN: Trusted full native B-In stream only, independently attested plaintext/ciphertext size/hash, authenticate before receive. ZFS new nonmounted read-only child of pinned nonmountable parent; Btrfs dedicated empty top-level filesystem with chroot receive and received UUID/readonly checks. No force, rollback, automatic cleanup or incremental streams. Field acceptance pending.

Four-role lab evidence: 47130317038 actual full snapshot B-In/B-Out/R-In/R-Out, native receive GUID/UUID, independent contents/mode/hardlink and duplicate rejection. Scope remains bounded and not signed production READY.
