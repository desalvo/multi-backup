# r569 — Linux private age runtime selection (development candidate)

## EN

### Prior actual evidence

r568 Linux candidate workflow 50055486542 failed on both AMD64 and ARM64
while building the Rocky tool image: installed coreutils-single conflicts with
explicit coreutils. Both logs contain successful actual Sigsum verification,
private DEB install, native Rust hybrid and classic recovery, native CLI
restore, reinstall/remove, and unchanged distribution helper. The RPM build
did not start; neither job was green. No cleanup error was printed, but the
primary failure masks cleanup exit status, so r569 adds an explicit scoped
cleanup success marker. Keep coreutils-single and normal DNF dependency and
signature checks; no erasure, skip-broken or signature bypass.

### New candidate scope and trust boundary

Explicit process setting `MULTI_BACKUP_AGE_MODE=private-linux` selects
only `/usr/lib/multi-backup/age/1.4.0/bin/{age,age-keygen}` on native Linux
AMD64 or ARM64. No automatic download, arbitrary environment path, silent
PATH fallback, or global age replacement. If unset, the existing packaged/
distribution helper behavior is unchanged; invalid settings fail. This
setting is a deployment decision, NOT enabled by default by a package.

Before executing either binary, check both ordinary files, every ancestor
directory and the receipt under /usr/share/doc/multi-backup-age-helper/:
root ownership, no symlinks, no group/world writes, no unsafe mode bits,
bounded file sizes, no-follow/nonblocking opens, exact expected architecture,
upstream release/commit, archive and proof pins, Sigsum policy/verifier and
key receipt digest, both SHA-256 digests, exact reported helper version.
Hashing/verification is cached only for the same file identities (including
ctime/mtime, inode, device, mode and length); metadata and ancestor checks
run on every selection. Root/package administrator and upstream-verification
pipeline are the trust boundary. The runtime validates the root-owned receipt
and actual bytes; it does not independently replay Sigsum or prove that
the unsigned local candidate is a signed production package. Root mutation
is outside this non-root threat model. Full transitive license and independent
supply chain review, immutable package release/rollback and signing pending.

Seven direct native process creation sites in archive, chunk store
(including legacy export) and protected vault now share the resolver. Private
vault creation additionally requires a hybrid default; classic recovery
remains explicit and supported by the same selected helper. Desktop/server
core consumers gain the selection for these paths. Signed worker execution
clears its environment and some independent plugins (including AFS agent)
call the global helper; until qualified signed helper-aware workers exist,
strict mode refuses signed module tasks in the central broker before task
lease or provider mutation. This is a deliberate guard, not complete
Desktop/Server/Agent integration. Existing default operation remains unchanged.
Do not enable private mode for production services or the full plugin fleet.

### Acceptance

Native Ubuntu AMD64/ARM64: run the existing actual hybrid/classic and
logical backup tests without private helper on PATH, with a hostile decoy
that must never execute. Check installed strict selection, missing or
non-executable binary, byte tamper, receipt tamper, invalid setting, and
reinstall/removal, plus refusal of signed unqualified worker admission.
Rocky offline RPM container: additionally execute the same-architecture
Ubuntu-built exact-source Rust CLI to archive/verify/extract using installed
RPM, both hybrid and classic, and deny restore after removal. This is
container CLI compatibility, not a Rocky native app build or full application
qualifier. No upload or release. Local Python tests (including actual fixture
DEB layout and mocked proof/Go cleanup) and YAML/Bash syntax only; Rust,
actual distribution container and real proof/restore require CI.

Core and broker inputs are changed; earlier exact-source provider
reconciliation remains historical and must be repeated before relying on
affected roles, no provider status promoted. Existing AgID reviews, historical
Gitleaks, IdP, WARP field runtime, signature/notarization and production gates
remain unresolved.

## IT

r568: le due CI Linux hanno realmente superato Sigsum, il ciclo DEB e il
ripristino Rust ibrido/classico; il build dell'immagine Rocky è fallito per il
conflitto coreutils/coreutils-single prima della costruzione RPM. Nessuna CI
verde dichiarata. Il nuovo Dockerfile mantiene coreutils-single, senza opzioni
che cancellino dipendenze o aggirino le firme. Marker esplicito di pulizia Go.

Modalità privata **esplicita** `MULTI_BACKUP_AGE_MODE=private-linux`:
due percorsi assoluti versionati, controllo di proprietario root, permessi,
assenza di symlink anche negli antenati, dimensione limitata, ricevuta
dell'upstream verificato, pin di release/commit/archivio/Sigsum e SHA-256 di
entrambi i binari, versione esatta. La cache si invalida al cambio di identità
dei file; i metadati vengono verificati ad ogni selezione. Nessuna ricerca
PATH o download in modalità privata. Impostazione assente = comportamento
compatibile precedente, non downgrade dopo un errore in modalità privata.
La ricevuta root-owned è prodotta dal collaudo Sigsum, il runtime non
ripete Sigsum: il root amministratore è fuori dal threat model e la
firma dei pacchetti di produzione resta da completare.

Sette chiamate dirette native del core (archivi, chunk e vault) passano per
il resolver; nuove chiavi vault ibride quando privato, ripristino classico
ancora supportato. Desktop/Server beneficiano dei percorsi core; il broker
rifiuta esplicitamente le operazioni di plugin firmati non ancora qualificati,
poiché i worker cancellano l'ambiente e alcuni moduli usano age di sistema
(anche Agent AFS). Non attivare ancora la modalità nei servizi di produzione:
l'intera integrazione va completata con qualificazione per moduli firmati,
non con un fallback. Nessuna modifica al comportamento predefinito.

CI: collaudo con eseguibili-esca su PATH, restore reale ibrido e classico,
chiave errata, file mancante/non eseguibile, binario o ricevuta alterata,
policy invalida, reinstallazione/rimozione e blocco worker non qualificato.
In Rocky offline anche CLI Rust realmente compilata sulla stessa
architettura Ubuntu, con verifica/ripristino e diniego dopo disinstallazione.
Non è una build nativa Rocky di tutte le app. I test locali Python e i controlli
sintattici non sostituiscono le CI reali. Nessun upload, merge, tag o release.
Evidenze provider precedenti storiche: il core/broker è cambiato e richiede
riconvalida esatta; nessuna promozione dei ruoli. AgID/Gitleaks/IdP/WARP/firme
e gate produzione ancora aperti.
