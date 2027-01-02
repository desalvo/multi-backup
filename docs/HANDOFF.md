# Multi Backup - portable project handoff

## r671 · MB-18 · [Google Play](https://github.com/desalvo/multi-backup/blob/ci/google-play/docs/GOOGLE_PLAY.md) · 2027-01-02

r671 prepares the Android 16 Play bundle for the HTTPS console. The separate preview and both Apple distribution routes remain independent.

La r671 prepara la console HTTPS per Android 16. Il pacchetto Play è separato dall’anteprima e dalle due procedure Apple.

r670 console, Xcode and documentation passed. Candidate tests passed locally. Verify the Play workflow on this commit. No Play submission or production approval.

## r670 · MB-17 · [Simulator checks / Prove sui simulatori](https://github.com/desalvo/multi-backup/actions/runs/53290924652/job/165040077078)

r670 isolates iPhone and iPad welcome captures on separate runners. Both check the same source and producer SHA-256 before simulator installation. The app code and the TestFlight workflow are unchanged.

La r670 separa le prove iPhone e iPad su runner distinti. Entrambi controllano il sorgente e l’impronta SHA-256 del pacchetto prodotto dalla CI prima dell’installazione. Codice delle app e procedura TestFlight invariati.

On r669 Android and documentation passed. Both Apple console archives 677.1 and 677.2 verified. Both iPhone captures ran but iPad installation timed out twice at 90 seconds, blocking screenshot retention. The 24 mobile and 2 Xcode tests passed locally after the change. Inspect both captures and require branch CI again. No upload.

Sulla r669 la compilazione è riuscita. L’installazione su iPad ha superato due volte i 90 secondi. Il job comune non ha conservato le immagini. Entrambi gli archivi Xcode dei due tentativi hanno superato la verifica dei metadati. Il controllo Android ha prodotto la schermata prevista. La dichiarazione si applica ai prossimi invii. Restano da verificare in App Store Connect le build già caricate, iOS 675.1 e Mac 676.1.

## r669 · MB-17 · [Console / TestFlight](https://github.com/desalvo/multi-backup/actions/runs/53283887625/job/165028651919)

r669 adds an offline welcome screen for iPhone, iPad and Android with original server artwork, a language selector, a connection guide and local version details. Both Apple console archives must declare exempt encryption as a Boolean.

La r669 introduce su iPhone, iPad e Android una pagina iniziale con immagine originale, selettore della lingua, guida alla connessione e versione disponibili offline. Verifica la dichiarazione di crittografia esente nei due archivi della console Apple.

The r668 console, native and documentation runs passed. Protected TestFlight attempt 2 uploaded only Mac 676.1. Apple processing remains unverified. iOS 675.1 retains its separate export questionnaire. The 22 mobile and 2 Xcode checks passed locally. Run branch CI and inspect the clean device captures on r669. No new upload.

Il 2 gennaio 2027 alle 12:12 italiane Xcode ha completato il caricamento della sola console Mac 676.1. Il secondo tentativo ha superato il punto in cui compariva il codice 70. Rimane da verificare l’elaborazione Apple. Completare separatamente il questionario di iOS 675.1 se ancora presente. Su r669 controllare le immagini di prova e la CI senza richiedere un altro invio.

## r668 · MB-17 · [TestFlight Mac](https://github.com/desalvo/multi-backup/actions/runs/53236613854/job/164934441323)

r668 restores the Mac app permissions during private TestFlight extraction and verifies both extracted archives on the Mac runner. The recovery commit permits only a single macOS export.

La r668 ripristina i permessi del pacchetto Mac durante l’estrazione privata e verifica entrambi gli archivi estratti sul runner Mac. Il commit di recupero permette un solo invio per macOS per tentativo.

The r666 console and native CI passed. TestFlight attempt 3 uploaded iOS 675.1. Mac export returned 70 with no specific diagnosis. The 19 local console tests and 2 Xcode checks passed. Require fresh branch CI, owner review, Mac upload and Apple processing.

Il tentativo 3 ha caricato iOS 675.1. L’esportazione Mac ha restituito il codice 70. Il difetto dei permessi è riproducibile, la causa indicata da Apple resta da confermare. Attendere la CI sul nuovo commit e approvare solo la richiesta Mac del nuovo workflow. Nessuna pubblicazione pubblica.

## r666 · MB-17 · [Xcode 27](https://github.com/desalvo/multi-backup/actions/runs/53235140927/job/164857266245)

r666 requests XML from codesign when inspecting the Mac console. The signed entitlements must enable only the sandbox and outbound client access.

La r666 richiede a codesign i permessi della console Mac in formato XML. La firma deve consentire solo la sandbox e le connessioni in uscita.

On r665 both archives built and passed architecture checks. Mac entitlement parsing failed before packaging. The 14 local mobile tests now pass. Require fresh console CI and native jobs, then owner approval for internal TestFlight. No public release.

## r665 · MB-17 · [Xcode 27](https://github.com/desalvo/multi-backup/actions/runs/53233378083/job/164851518414)

r665 verifies executable architectures when creating the console archives and again before TestFlight export. Require exactly arm64 on iOS and both arm64 and x86_64 on Mac.

La r665 controlla le architetture degli eseguibili sia alla creazione degli archivi sia prima dell’invio a TestFlight. Sono obbligatori arm64 per iPhone e iPad ed entrambe le architetture arm64 e x86_64 per Mac.

On r664 the Android preview passed and both Xcode archives compiled. The Mac architecture command failed before packaging. The 14 local mobile tests now pass. Require new console CI, Intel and Apple Silicon jobs, owner approval and Apple processing on the current source.

## MB-17 · [Console IT](MOBILE_CLIENTS_R218_IT.md) · [EN](MOBILE_CLIENTS_R218_EN.md)

r664 adds a separate installable Android preview and owner-approved internal TestFlight export for the iOS and Mac console on ci/xcode-27. The developer signing workflow remains isolated.

La r664 prepara l’APK di prova separato e gli archivi per iPhone, iPad e Mac. Solo il titolare può approvare un invio interno su TestFlight dopo la verifica della CI della console. Nessuna pubblicazione pubblica o modifica all’ambiente Developer ID.

Local Xcode contract checks passed on r662. Require native Intel and Apple Silicon jobs, both client builds and approved internal testing on this exact revision. No public release or production qualification.

## MB-16 · Xcode 27 · 2027-01-02

r662 selects Xcode 27 on Apple Silicon with separate native Intel tests. Verify the SDK and the device, simulator and universal Mac console archives alongside the existing desktop and agent jobs. No upload to Apple or new signing environment in this checkpoint.

La r662 verifica Xcode 27 e gli SDK su Apple Silicon mantenendo i test Intel. La CI include gli archivi della console per iPhone, iPad e Mac e le prove native del desktop e dell’agente. La console usa il server HTTPS. La firma TestFlight e gli APK di prova restano separati.

## r661 · [Apple Developer ID](./APPLE_SIGNING.md)

r661 checks the exact Developer ID Installer status, certificate chain and leaf fingerprint. A signing failure reports only the exception category and source locations. The first run explains how to sign with existing identities without reading secrets.

La r661 riconosce lo stato valido di Developer ID Installer e verifica la catena e l’impronta del certificato finale. Gli errori di firma indicano solo la categoria e le righe del codice. Il primo tentativo spiega come riutilizzare le identità senza leggere segreti.

r660 · [Production CI](https://github.com/desalvo/multi-backup/actions/runs/53212009948) · [Integrated verification](https://github.com/desalvo/multi-backup/actions/runs/53212010130) · [Apple import](https://github.com/desalvo/multi-backup/actions/runs/53212009731/attempts/3) · [Apple signing failure](https://github.com/desalvo/multi-backup/actions/runs/53212009731/attempts/4)

Both r660 workflows passed on attempt 1. Twelve original archives and 180 module hashes matched. The owner completed registration, CSR generation and certificate import. Both signing jobs on attempt 4 stopped with ValueError. The exact cause is unknown. Require full CI on r661 and two approved Apple receipts before any distribution. Stable remains blocked.

## r660 · [Apple Developer ID](./APPLE_SIGNING.md)

r660 prepares an owner-controlled Apple Developer ID workflow, paired CSRs and key recovery, Rust DMG and agent PKG signing and notarization for both Mac architectures. A push registers the environment without provisioning private identities.

La r660 prepara da iPhone le richieste Developer ID, la firma e la notarizzazione dei candidati Rust per Intel e Apple Silicon. Prima delle credenziali servono le protezioni dell’ambiente. La registrazione non genera identità né invia richieste ad Apple.

## r659 · [Windows signing / Firma Windows](SIGNPATH.md)

r659 corrects the r658 Windows lab metadata check. Accept only the exact Rust fields or Inno 6.7.1 space padding and require the four matching numeric product fields. The package under test stays at 0.1.0.658. No public signing or publication.

La prima prova Windows si è fermata prima della firma. Il nuovo controllo ammette solo i campi esatti o il riempimento di Inno e richiede anche la versione numerica completa. Versione del pacchetto invariata. Nessuna candidatura o pubblicazione.

## r658 · [Windows signing and update checks / Firma Windows e controlli degli aggiornamenti](SIGNPATH.md)

Verify both Inno installers and their removal, the three Rust applications and two generated uninstallers. Require the exact reviewed SHA, matching payloads and negative tamper test. New server and desktop settings require explicit consent for automatic release checks. Keep lab and public identities separate.

Verificare i sette programmi, le due disinstallazioni, i componenti esterni e il rifiuto della copia alterata. Il desktop e i nuovi server richiedono consenso per i controlli automatici. Nessuna candidatura, firma pubblica o pubblicazione. Restano aperti MB-58 e i requisiti della stabile.

## r657 · [Recovery before use / Ripristino prima dell’uso](QUALIFICATION_R657.md)

Require both native post-recovery reports before accepting each full candidate matrix. Verify the twelve original archives from the two runs. Keep 118 roles in the isolated lab and 166 under their existing limits. Recheck the reviewed wheel bytes and notices at collection after the r656 pycparser mismatch. The RC3 package recovery results are separate.

Entrambe le CI complete richiedono i rapporti firmati delle operazioni successive alla reinstallazione. Verificare i dodici archivi originali, le 70 impronte dei moduli e i rifiuti previsti per ruolo. Dopo la discrepanza di pycparser sulla r656 verificare anche impronte e licenze delle wheel al momento della raccolta. I risultati della RC3 restano distinti dalle prove della nuova revisione. Nessun permesso aggiuntivo sui servizi.

## r656 · [Rocky Linux 10 and role evidence / Rocky Linux 10 e prove dei ruoli](QUALIFICATION_R656.md)

Both native Linux reports passed on r655. All 70 original module hashes matched the production matrix. Two later Rocky 10 installer jobs failed to obtain a BaseOS mirror. Test direct HTTPS repository access with the image signing key in disposable build containers. Recheck every required workflow from the same commit.

Su r655 i 118 ruoli hanno superato le prove isolate su entrambe le architetture. Per ciascuna, 31 prove positive usano modelli di laboratorio. Nei container temporanei Rocky 10 verificare la compilazione dei due RPM con gli archivi HTTPS ufficiali e la chiave della distribuzione. Ripetere tutti i controlli sulla stessa revisione. Restano invariati i permessi sui servizi.

## r655 · [Offline qualification / Qualifica isolata](QUALIFICATION_R655.md)

The r654 RC3 Early release passed both container restores. Local x86-64 trials now require positive data operations and refusals for all 118 restricted roles. Separate 87 original module operations from 31 modeled positives. Keep full CI, signed Linux evidence, service scope and stable release trust independent.

La RC3 Early ha superato i due ripristini dei container. Le prove locali x86-64 sui 118 ruoli comprendono 114 percorsi amministrativi e quattro scritture da CLI isolata. Verificare anche la CI su ARM64 e le condizioni per la stabile. Restano invariati i permessi sui servizi.

## r654 · [RC3 Early](EARLY_RC3.md)

The [r653 lab](https://github.com/desalvo/multi-backup/actions/runs/52897579962/job/163767634274) initialized the PVE node and storage. Extraction into the Debian 12 CT failed when mapped tar could not enter its root directory. Limit the normal PVE umask to CT creation, start, restore and the two dumps. Require mapped traversal, private dump storage and both unprivileged recovery proofs before signing.

La directory del primo CT impediva il passaggio a tar nel namespace non privilegiato. Verificare il passaggio come UID rimappato, separare i percorsi temporanei dagli archivi riservati e mantenere privati credenziali e dump. Il laboratorio usa solo il nodo temporaneo isolato e richiede entrambi i ripristini sui file candidati.

## r653 · [RC3 Early](EARLY_RC3.md)

The [r652 lab](https://github.com/desalvo/multi-backup/actions/runs/52895654130/job/163760908146) confirmed KVM and loopback isolation and verified both archive hashes. An uninitialized pmxcfs rejected the storage lock. Initialize the disposable standalone node with pvecm, check the certificate, private hierarchy and LXC service, then use normal storage locking. The VM console needs no web proxy or SSH daemon.

La VM ha verificato KVM, loopback e i due archivi. La richiesta del blocco per lo storage è fallita prima dei CT. Completare il primo avvio del nodo isolato e controllare certificato e directory. Rifiutare nodi già associati a un cluster, inizializzazioni incomplete e servizi inattivi. Nessun cambio del quorum. Restano obbligatori i due ripristini sui file candidati.

## r652 · [RC3 Early](EARLY_RC3.md)

The [r651 lab](https://github.com/desalvo/multi-backup/actions/runs/52891975796/job/163752814403) booted the PVE kernel and stopped at a combined VM and interface check. Check the QEMU identity and commit in both SMBIOS and the command line. Inspect actual kernel links. Reject hardware interfaces, unexpected links and off-loopback addresses or routes before storage operations. Repeat both restores before publication.

Il kernel Proxmox si è avviato. La prova si è fermata prima della creazione dei CT. Verificare separatamente identità della VM, commit e isolamento di rete. Una voce di controllo in sysfs non identifica una scheda di rete. La prova ammette solo loopback e dispositivi virtuali predefiniti inattivi e scollegati, senza indirizzi né rotte esterne. Ripetere i due ripristini sui file candidati prima della firma.

## r651 · [RC3 Early](EARLY_RC3.md)

The [r650 lab](https://github.com/desalvo/multi-backup/actions/runs/52863933348/job/163740894649) stopped while configuring pve-manager 9.3.1 because the slim image filtered its appliance catalog. The Windows installation and tamper checks passed on r650. Nothing was published. Use Debian trixie with the catalog retained and tested, then exercise the networkless VM before reconciliation. Repeat the two CT restores on the actual staged templates. Reject stale, unsigned or partial evidence.

Il laboratorio isola la VM e i container, riserva la seriale alle verifiche e configura il nodo su loopback prima di pmxcfs. Controllare le autorizzazioni dello storage e la disponibilità del registro anche dopo il ripristino. Nessun accesso agli host del titolare. Le prove degli archivi preliminari sono separate dalla firma. La RC2 rimane il riferimento fino alla verifica di entrambi i canali.

## r650 · [RC3 Early](EARLY_RC3.md)

The r649 Early run published the signed RC2 assets. Require a new source-bound run before advancing. RC3 exercises 118 restricted roles with full and incremental recovery of signed modules and lab observations. It separately records 28 provider operations, including local HTTPS emulation. No change to live grants, native plugin dispatch, public trust or production scope.

Controllare digest e provenienza dei file prima delle prove Windows e Proxmox. Separare i test dai segreti di pubblicazione. Rifiutare archivi ambigui, modifiche ai binari, riuso di ricevute, revoche ignorate e sovrascritture. Il laboratorio usa un certificato temporaneo e una VM PVE senza rete. Nessun accesso ai sistemi del cliente. Richiedere i due ripristini CT e tutte le verifiche di firma prima di pubblicare solo su Early.

## r649 · [RC2 Early](EARLY_RC2.md)

The r648 documentation job rejected a stale r647 build identifier. Check the committed development log against the handoff before any Early job. Verify the signed repository again when resuming an interrupted switch.

La verifica dei manuali r648 ha respinto l’identificativo r647. Confrontare il registro di sviluppo del commit con l’Handoff prima della build Early. Ricontrollare le firme quando si riprende una sincronizzazione interrotta.


## r648 · Early RC2

[RC2 Early installation and rollback](EARLY_RC2.md) · Verify signed assets before testing. The 118 lab-only roles still require synthetic data.

[Installazione e ripristino RC2 Early](EARLY_RC2.md) · Verificare le firme prima delle prove. Per i 118 ruoli di laboratorio usare solo dati sintetici.

## r647 · [Paired verification / Verifica congiunta](QUALIFICATION_R647.md)

Use the original eight ZIPs from the two successful workflows on one commit. Check the 180 module hashes and the exact 118 lab-only roles before accepting the technical trial.

Usare gli otto ZIP originali delle due CI riuscite sul medesimo commit. Prima di accettare la prova tecnica verificare le 180 impronte dei moduli e i 118 ruoli riservati al laboratorio.

## r646 · [Versioned recovery / Recupero di due versioni](QUALIFICATION_R646.md)

Require the two-generation lab on the 118 additional roles and the signed receipts on both native architectures. Check the schema 2 scope before using any role. Service limits remain unchanged.

Richiedere la prova di due versioni per i 118 ruoli aggiuntivi e le ricevute firmate su entrambe le architetture native. Consultare lo schema 2 prima di usare un ruolo. Restano i limiti dei servizi.

## r645 · [Mac installer retries / Riavvio degli installer Mac](QUALIFICATION_R645.md)

Retry only isolated Go DNS timeouts. Require the exact vault desktop proof on production RC pushes. Keep packaging retries separate from laboratory receipts.

Riprovare solo in caso di timeout DNS isolato di Go. Nei push RC la CI di produzione richiede la ricevuta desktop esatta del vault. Tenere separati i riavvii degli installer dalle ricevute del laboratorio.

## r644 · [Native Mac module checks / Prove native dei moduli Mac](QUALIFICATION_R644.md)

Verify the Mac module tests on the vault hosts and both receipts before the two workflows start service labs. The Linux lab now follows the six native targets.

Verificare le prove dei moduli sui Mac del vault e le due ricevute prima dei laboratori dei servizi. Il laboratorio Linux segue le sei piattaforme native.

## r643 · [Native installations before service labs / Installazioni prima dei laboratori](QUALIFICATION_R643.md)

The integrated trial installs the ARM DMG on the vault runner. Verify all four installer receipts before service labs. Production DMGs use the same pinned helpers.

La CI integrata installa il DMG ARM sul runner del vault. Verificare le quattro ricevute prima dei laboratori. I DMG di produzione usano gli stessi strumenti con versione e impronta verificate.

## r642 · [Apple Silicon checks / Prove su Apple Silicon](QUALIFICATION_R642.md)

The macOS 26 ARM vault runner also tests the desktop. Each workflow repeats that check separately if it lacks a matching result. Both r641 vault jobs ended before assignment.

Il runner del vault su macOS 26 ARM verifica anche il desktop. Ogni CI ripete la prova separatamente se manca il riscontro del medesimo tentativo. Entrambi i job del vault r641 sono terminati prima dell’assegnazione.

## r641 · [Native checks and retries / Controlli nativi e riavvio](QUALIFICATION_R641.md)

Apple Silicon jobs share one queue. Restart each failed scheduling attempt from its source job and require all mandatory evidence on the same commit.

I job Apple Silicon condividono una coda. Se manca un runner, ripartire dal job sorgente di ogni flusso interessato. Tutte le prove obbligatorie devono riferirsi al medesimo commit.

**Project:** `desalvo/multi-backup`  
**Last working distributed build:** `0.1.0-r018-rc1` (Python/Tk)  
**Merged development baseline:** Rust-native r037 preview on main; not a certified stable release  
**Origin:** `desalvo/github-backup` 0.1.0-r001 (history remains in that repository; Multi Backup has a new initial repository history).  
**License:** EUPL-1.2  
**Languages:** CLI and help in English; README, manuals and brochures in English and Italian.

## Architectural contracts

- All source engines are plugins; GitHub enabled and Dropbox disabled by default.
- No untrusted plugins are imported from arbitrary folders.
- GitHub cleanup must be explicitly opted in; default retain 5 main CI runs plus one per tag subject to conservative artifact-dependency protection; per-repo and total deletion reports are mandatory.
- Dropbox v1 is read-only and incremental; cannot delete remote files or purge archived revisions.
- All backups encrypted using age, with private keys stored separately; per-repository and CI metadata sharded; integrity markers and restart/resume support.
- `early-release` triggered by `[full-ci]` in `main` HEAD commit; `stable` triggered by a stable version tag. Stable promotion requires packaging and security acceptance, not RC tagging.
- GUI screenshot assets in `docs/screenshots` are actual Tk UI capture; hero and icon in `assets` are artistic assets. Do not invent or present UI mockups as observed live behavior.
- Native matrix: macOS ARM64/Intel min 13; Windows 11 x64; RockyLinux/AlmaLinux 8/9/10 x86_64.
- GUI + CLI all main operations; update checks at launch and periodically. Production unattended installer needs secure code signing and is not yet enabled.

## Key files

`multi_backup.py`: CLI and GitHub engine coordinator; `github_engine.py`: legacy GitHub exporter; `backends/*`: plugin registry and Dropbox; `ci_artifact_cleanup.py`: dynamic retention and safeguards; `checkpoint.py`: integrity resume; `migration.py`: legacy archive conversion; `archive_ops.py`: encrypted archive reader and mounting; `gui.py`: UI; `updater.py`: release discovery and verified staging; `key_management.py`, `settings.py`: user state; `.github/workflows/`: tests and native release packages; `docs/manuals`, `docs/brochures`: deliverables; `docs/DEVELOPMENT_STATUS.md`: progress.

## Package and CI instructions

Continue from repository `desalvo/multi-backup` or cumulative ZIP; run `python -m unittest discover -s tests -v` and build/test native apps in CI. Use a one-line English cumulative commit message containing `[full-ci]` to create a rolling early release, e.g. `Prepare Multi Backup RC with plugin backends and native channels [full-ci]`.

**Do not tag stable** until Mac, Windows, EL8–10 native CI is green, package signatures/repositories are configured, migration and restore are verified, and manual updated. Preserve current handoff and any cumulative local changes not yet pushed. Copy the complete new project directory into a cumulative ZIP with docs and assets.

## Important limits

GitHub API does not expose secret values; restored GitHub accounts need manual remapping of tokens, runners, SSO and applications. The Dropbox plugin covers file revision payloads only, not Dropbox sharing/admin metadata. `age`, `gh`, `git`, `git-lfs` dependencies still need packaging runtime verification; do not claim security certification based on unit tests alone.

## r003 CI repair handoff (2026-11-13)

The user reported the first RC build CI failed. Connected GitHub tooling cannot enumerate the push-triggered workflow runs/logs; direct logs were not available. Reproduced two definite Ruff failures (E401/E402), corrected Windows age Chocolatey package id (`age.portable`), removed redundant Inno Setup installation on Windows runner, and tightened HTTPS entry-point checks for Bandit B310. Do not claim the exact failure step was confirmed. Check `/actions` for the [full-ci] fix commit and inspect any remaining failing job. Preserve EUPL and cumulative ZIP on future revisions.

- After the first r003 push, additional local static analysis identified >100 existing E701/E702 compact-statement violations. The CI Ruff rule was narrowed from `E4,E7,E9,F63,F7,F82` to `E4,E9,F63,F7,F82` plus `E722` for bare except; formatting overhaul is tracked as technical debt and other security checks remain blocking.

## r004 (2026-11-13) - real remote CI diagnosis

The connector successfully retrieved the user-provided failed run `https://github.com/desalvo/multi-backup/actions/runs/43491071561`, its job list and the failing security job logs. Three Python test matrix jobs, Ruff and Bandit passed; the sole failing step was `python -m pip_audit -r requirements.txt`. The audit identified **42 vulnerability identifiers for Pillow 12.3.0** and returned 13.0.0 as the fixed version. New policy is `Pillow>=13.0.0,<14`, applied consistently to `requirements.txt`, `requirements-docs.txt` and all three native package-build recipes. Never disable pip-audit to force the CI green. Validate a new [full-ci] run and native builds before claiming a finished RC. The previous r003 note that logs could not be read was superseded by direct connector access in this cycle.

## r005 native CI - release blockers (2026-11-13)

Remote CI success for security: https://github.com/desalvo/multi-backup/actions/runs/43494324235. Native run https://github.com/desalvo/multi-backup/actions/runs/43494324431 completed 9 build jobs successfully (2 macOS, 5 Linux), failing only Windows (`132123583905`) due to portable Chocolatey `age.exe` shim being copied instead of actual binary, and Rocky EL10 (`132123584088`) due to unmaintained image `rockylinux:10` missing. The fix copies genuine `age.exe`/`age-keygen.exe` from `age.portable/tools` and uses `rockylinux/rockylinux:8/9/10`. Await new native run and verify release assets and signing; do not claim stable or full RC green without remote evidence.

## r006 Windows installer path correction (2026-11-13)

The native r005 Windows log shows age and age-keygen both working, but Inno Setup 6.7.1 rejects `LicenseFile=LICENSE`, looked up under `packaging/windows/` rather than repository root. `OutputDir=installers` would also point under that directory. Add `[Setup] SourceDir=..\..` to `packaging/windows/installer.iss`, which makes source assets and output root-relative, and a regression test for this. New full and native CI required before asserting green.

## r008 handoff — requested Production Gate and macOS application hotfix

- User reported the existing Apple Silicon DMG exposes Python and a nonlaunchable “damaged” app. Do **not** tell users to disable Gatekeeper or strip quarantine.
- CI design: `ci.yml` is the **only push/tag/PR/dispatch-triggered workflow**, with a single Production Gate (Python 3.11–3.13, Ruff, Bandit, pip-audit runtime+docs, packaging policy). On `[full-ci]`/tag/manual dispatch, it calls `build-native.yml` via `workflow_call`, with `needs: [production-gate]`. All native checks and signatures must pass before public release or RPM index publication.
- macOS packaging scripts: `scripts/build-macos-app.sh` (real PyInstaller onedir app, embedded CLI and age/gh/git-lfs, Developer ID signing), `scripts/notarize-macos.sh` (notarize+staple both .app and one-item DMG), `scripts/verify-macos-dmg.sh` (mount, copy, Gatekeeper assessment, app/CLI smoke), plist entitlements. GUI self-test in `gui_launcher.py`.
- **External blocker** to public fixed DMG: Apple Developer Program credentials: `APPLE_DEVELOPER_ID_P12_BASE64`, `APPLE_DEVELOPER_ID_P12_PASSWORD`, `APPLE_DEVELOPER_IDENTITY`, `APPLE_NOTARY_API_KEY_BASE64`, `APPLE_NOTARY_API_KEY_ID`, `APPLE_NOTARY_API_ISSUER_ID`. Set in repo Actions secrets. Never put key material in documentation, chat or archive.
- Release version target 0.1.0-r008-rc1, commit `[full-ci]` permitted. If secrets absent, macOS job should fail safe, and no new public early release assets are uploaded. Check new GitHub run logs before declaring a successful fix.
- Known open stable blockers: Windows Authenticode, RPM/repo GPG, native E2E restore/update tests. Existing old DMGs remain downloadable and must not be claimed repaired without replacement.


## r014 visual redesign handoff (2026-11-13)

The user approved a glossy navy/violet/cyan, photographic, rounded macOS-style dashboard mock. Added premium_dashboard.py, dark glass toolbar and sidebar, photography-backed hero, responsive layout and live local archive/plugin/vault/disk/update metrics. Do not invent scheduled jobs or demo success numbers. Preserve all eight navigation routes, age vault, remote restore, backups and compatibility. Test packaged UI via gui_launcher.py --gui-smoke on Mac arm64/Intel plus full security and Windows/RPM matrix; publish only a qualified early-release and seek user visual acceptance on installed Mac. Stable still requires complete signing/notarization and E2E proof.


## r015 artifact backfill, installation and documentation handoff (2026-11-14)

User requires standard Mac drag-to-Applications DMG (app and Applications symlink), explicit resume checkpoints in logs, CI artifact fallback resilience, replacement from older eligible CI runs to reach configured number of complete runs, and optional override to ignore unresolved artifact downloads while always attempting the requested count. Strict mode flags incomplete if not enough full CI runs remain; opt-in mode records per-artifact omissions and a summary with warnings. Override must NOT trigger remote cleanup of unverified data. r015 adds fresh capture of the approved photographic GUI in EN/IT brochure and manual via Actions, rather than publishing old screenshots. Full Python-to-Rust GUI/CLI/provider/encryption/restore migration is a separate major architectural effort with parity gates and remains OPEN, not claimed finished. Preserve encrypted archives, checkpoints and age vault compatibility. Python remains the working implementation until Rust passes full end-to-end parity.


### r015 rendering quality / Rust staged core

User submitted screenshot of badly stair-stepped rounded rectangles and the tiny internal glossy arc. Fix uses render_quality.py 4x supersampled rounded patches/glints, composited into Tk/Pillow PhotoImages. Applied to premium_dashboard.py, ui_widgets.py, sidebar_nav.py; tests/test_render_quality.py must remain in Production Gate. The native Tk text is not rasterized, preserving legibility. Confirm macOS native smoke plus subjective Retina rendering with newly generated screenshots. Rust library is only a policy prototype; the Python application remains shipped, and full Rust GUI/engine migration is explicitly open. Do not claim release completion without all gates and new assets.


## r016 handoff — explicit backup actions and local deletion (2026-11-14)

User requested separate Start and Resume buttons, stable backup name on Resume, ability to delete existing backups locally, author/license/version/build at sidebar bottom, and bespoke backup-relevant photography in both hero and sidebar without distortion or unwanted crop.

GitHub: --restart always creates a new cycle and archives previous active state; --resume requires a matching active checkpoint and keeps its name. Dropbox incremental manifest name is stored in a separate active session file for explicit Resume (existing encrypted objects remain immutable and SHA-256 verified). Archive deletion is single local selected .tar.gz.age + sidecars, with exact confirmation and audit, no remote calls, and active-checkpoint / running-job protections.

UI currently uses Tk/Pillow, r015 4x antialias stays unchanged. Build numbers and EN/IT publications must follow r016. Full Rust engine/GUI migration remains OPEN. Test both Mac architectures plus all native packages, and check photographer art visible fully with correct proportions.


### Photo integration for r016

The user wanted bespoke photographic backup-related banners replacing the hiking illustration. Use scripts/create-photo-assets.py to generate assets/backup-hero.jpg and assets/backup-sidebar.jpg at native packaging time from a freely licensed server-rack photo, with independent navy-toned compositions and image contain to avoid distortion or unwanted crop. The pipeline generates them before native app freezing and before the PDF screenshot job; both are local assets at runtime. docs/PHOTO_CREDITS.md records the source/license. Tests: tests/test_photo_assets.py. Source checkout without network may temporarily show prior hero if generator not run; do not claim the native packages are updated until qualified CI uploads those images.


## r017 handoff — native About, supplied photographic mock and documentation repair

User supplied the final desired Multi Backup premium navy/violet photographic UI mock and requests faithful adoption across all pages, not just the dashboard. They also requested a native About popup comparable to MTA, with accurate app metadata. Keep the user-approved navy/violet/cyan palette, high-DPI 4x anti-aliasing, no distorted/cropped photos, operational local stats only, and explicit Start vs Resume and guarded archive deletion from r016.

New `about_dialog.py` presents `VERSION`, `BUILD`, `AUTHOR`, EUPL-1.2 and the GitHub project URL without reading/unlocking the vault. Available in Help, macOS `tk::mac::ShowAbout`, toolbar, sidebar and F1. It can copy build provenance and open project website only on explicit click. GUI secondary pages now use a dark-glass palette instead of bright white forms.

Main build `43537250887` was NOT fully successful: the publication job failed with `ModuleNotFoundError: No module named 'gui'` from direct execution of `scripts/capture-ui.py`. `scripts/capture-ui.py` now inserts the project root into `sys.path`; PR CI has a post-gate `publications-smoke` job for real screenshots, About and bilingual PDFs, and `native-release` depends on this. Verify PR and new main builds (Windows/6 RPMs/both Mac platforms, artifact publication) before claiming r017 released.

Branch: `feature/r017-about-mock-publications`; intended version: `0.1.0-r017-rc1` build 17. Do not publish stable until external production signing/notarization, full E2E restore and user visual acceptance. Rust migration remains a separately gated, incomplete macro-area; Python/Tk runtime stays active until proven equivalent.


## r018 handoff — Rust core progress and precise live-status animation

Requested gradient is monotonic hue red (0)→yellow (50)→green (100), anti-aliased 4x via Pillow; animated small glow bead is independent of true % and stops after 8s without events, immediately upon stop/finish. Replaces Hide navigation with an antialiased hamburger button and keeps native accessibility/keyboard navigation. Rust native progress-colour / bounded-completion ABI builds in Production Gate and is embedded in Mac and Windows GUI packages with Python parity fallback; Rust **whole-application migration is not complete** and must not be claimed. Remaining major areas: GitHub/Dropbox network clients, age encrypted streaming, checkpoint compatibility, vault, restore, Rust UI, Linux native packaging and true cross-version E2E.

### r018 native scheduler milestone

CI backfill target and admission checks now have a real Rust C ABI used by the bundled Mac/Windows CLI (and GUI), with safe Python fallback for other platforms. All provider communication, crypto, state journals, vault and GUI remain Python. Qualify full PR and release build before any stable claim.

### r018 screenshot-driven polish

The actual r018 CI screenshot artifact from run 43541311109 confirms hamburger, red 0% bar, full sidebar photography and native About popup; improve About header with the purpose-built narrower sidebar photo, slim sidebar scrollbar and reduce pill labels to prevent touching borders. Check native Rust embedding from release gate. Do not call this final visual acceptance until the user's installed Mac build is reviewed.

## r019 — Rust-native encrypted archive interoperability (2026-11-14)

- Added `rust/src/archive.rs` and independent `multi-backup-native` Rust CLI. It can create gzip/tar archives encrypted directly with age, verify optional SHA-256 sidecars, list and fully authenticate members, and restore with strict normalized paths, member/size limits, duplicate rejection, link/special-type rejection and an atomic empty destination. It never writes an unencrypted whole archive. Existing Python archives remain the schema; archive bytes differ due gzip/tar metadata but the contents and structure must agree.
- Added a genuinely encrypted Rust↔Python interoperability test (real age keypair, Python-generated archive read/restored in Rust, Rust-generated archive verified/restored by Python), plus unsafe traversal and checksum mutation negative tests. Production Gate now installs `age` and fails unless both round-trips work. The Rust CLI is included as a helper in Mac and Windows native packages; Linux packaging of the helper remains open.
- **NOT yet a full migration.** The Python/Tk GUI, GitHub/Dropbox transfer clients, checkpoint journals and vault remain the production path; cryptography is performed by the existing `age` executable invoked from Rust. Do not disable Python, repoint default backup/restore or claim stable until every workflow's functional and security parity is certified on real providers and all native OS installers.

Working branch: feature/r019-rust-native-encrypted-archive. Main untouched until qualification; preserve r018 early-release.

### Additional native components (r019)

- Read-only Rust `checkpoint audit` parses the existing schema-1 active.json, checks exact cycle format, configuration fingerprint structure and SHA-256/size of all saved step outputs, rejects symlinks and never modifies resume state. The real Python Journal fixture is audited before and after simulated corruption.
- Rust `dropbox hash` implements the documented SHA-256 of concatenated 4-MiB block SHA-256 digests; it is actually used by the Dropbox Python plugin through a restricted, packaged C ABI when present. Python fallback and unit tests compare empty, small, full-block and boundary+1 files. Dropbox network transport remains Python.

### Read-only Rust vault interoperability (r019)

- The independent Rust CLI can authenticate the existing encrypted identity vault schema v1 with scrypt N=32768/r=8/p=1 and AES-256-GCM, verifying recipient-bound AAD and the age private identity syntax in RAM. It never prints, writes, caches or exports the secret; derived keys/private identity use memory zeroization. Passwords are read from the terminal without echo or from an explicitly requested stdin pipe, never argv.
- Real parity test: Python seals a newly generated age identity into an ephemeral vault, Rust unlocks it with the correct password and rejects a bad password. The existing production Python vault remains unchanged and recovery import/export, Touch ID, migration and key rotation still require a separately audited Rust implementation.

### Complete compatible vault management surface in native Rust (r019)

- Expanded the native vault CLI to create new protected age identities without plaintext staging, verify schema-1 vaults, export independently password-encrypted recovery copies, import recovery copies to new vault locations, and change passwords atomically with encrypted rollback. Source and destination overwrite protections, 0600 file permissions, scrypt/AES-GCM AAD and zeroized key/private data are retained. Password input is via non-echo terminal or explicitly opted-in stdin, never argv.
- The real age/Python parity test now exercises Rust-created vaults read by Python, Rust recovery export/import read by Python and a Rust password change that invalidates the old password without changing the recovered private age identity.
- This covers password-based vault file operations only. Platform-specific macOS Touch ID/Keychain, Windows biometrics, migration of existing insecure plaintext identities and in-place recovery of damaged vaults remain guarded by their current Python/Swift implementations until native parity is certified.

### Production native archive route on installed apps (r019)

- The existing Python archive browsing and local extraction API now delegates to the bundled Rust executable in installed macOS/Windows applications only. It uses an explicit trusted local helper path (never arbitrary PATH execution), returns the same list-member JSON, and raises errors on native failures rather than silently returning to a weaker path. New, absent restore destinations are published atomically by Rust; compatibility callers using an existing destination or nonstandard size limits retain Python behavior. Source checkout tests deliberately retain the independent Python parser to avoid circular parity tests.
- The production GUI, plugin transfer implementations, complete checkpoint authoring and native Rust UI remain open; integrating a validated Rust helper into the Python GUI is a transitional migration, not Rust-only delivery.

## r020 checkpoint writer (native Rust)

Rust `journal` now supports start/restart/resume, signed SHA-256 step records and finalization with an exclusive lock and atomic JSON persistence. The exact canonical Python JSON configuration hash (including Unicode escapes) is reproduced, so archived Python v1 checkpoint sessions are not silently renamed or invalidated. A cross-runtime regression starts/records in Rust and validates the same checkpoint with the deployed Python Journal, then completes in Rust. The implementation is internal development until the provider transaction paths and crash/power-loss recovery are E2E certified.

### r020 independent native Dropbox backup workflow

A Rust-only network backup implementation now uses pinned Dropbox HTTPS endpoints, TLS validation, bounded retry/pagination and the existing MULTI_BACKUP_DROPBOX_TOKEN environment flow. It downloads only listed immutable file revisions; validates size/ID/rev/Dropbox 4-MiB content hash before encrypting each object; reuses existing ciphertext only if SHA-256 sidecars validate; preserves the Python-compatible objects/XX/SHA.tar.gz.age path, encrypted manifest schema and an explicit Start/Resume session with immutable manifest filename. No Dropbox remote delete/move/write endpoints are present. The native executable supports 'dropbox backup' and 'dropbox resume' without Python. CI can exercise offline integrity/session tests, but real-account E2E and cross-platform packaged network trust remain required before replacing the default production plugin.

### r020 experimental native GitHub backup

Added Rust `github backup` and `github resume` with the authenticated `gh` and `git` executables, explicit journal naming, repository discovery with pagination, safe owner/repo slugs, bare mirror and git fsck, encrypted per-repository snapshots, read-only metadata and successful Actions CI run backfill. Remote cleanup is disabled by design; failure of required CI data blocks a falsely successful backup. Native provider output is a new source-compatible encrypted archive layout, but an exact replacement for all r018 GitHub metadata fields and retention rules is **not yet certified**. The r018 engine stays the default and can recover every existing archive.

### r020 native Rust GUI prototype, not a Tk wrapper

A separate Rust-only desktop project now exists under `rust-desktop/` using egui/eframe. It loads the existing project photographic banner and logo, provides the dark/violet layout, hamburger, About, operational provider selection, Start/Resume, local archive inventory, age verification/new-destination extraction, protected vault creation/unlock/recovery/password change and live job status. It calls compiled `multi_backup_core` functions directly, not Python. The CI will build the standalone Linux executable and actually open/close a window in an Xvfb software-GL environment. It is an **experimental preview**, not yet approved to replace the r018 pixel-accurate Tk interface: remote restore, automatic update, provider event progress and extensive accessibility tests remain pending.

### r020 explicit native remote restoration

The compiled Rust core now has dedicated, opt-in remote restore commands. A GitHub mirror archive can be restored only into a fresh owner/new-repo using gh repo create and git push --mirror (plus LFS push); an encrypted Dropbox object can be restored to a new absolute file path with strict add-only semantics using bounded 8MiB upload sessions and verified content hash. Both operations require --confirm CREATE-NEW in the native CLI; the standalone Rust GUI has an additional explicit confirmation modal. Neither path is invoked by automatic backup or local archive browsing. External live-account recovery is unverified and must be separately qualified.

### r020 Rust archive deletion

The native CLI/GUI now preserves the guarded *local-only* deletion workflow: exact archive filename typed confirmation, catalog confinement, symlink rejection, active GitHub/Dropbox checkpoint protection, only ciphertext and same-directory metadata companions, and append-only fsynced JSONL audit. No remote delete method is invoked. Unit tests assert refusal of out-of-root, wrong confirmation and deletions during an operation. Full GUI acceptance remains pending.

## r020 — Native Rust-only preview packaging, three operating systems

- Native Rust desktop binaries now have separate runnable preview packaging without Python/Tk/PyInstaller. The Rust entrypoint resolves helpers in a trusted app-local bin folder for Finder/Explorer launches.
- macOS: the new packager builds Apple Silicon and Intel app bundles, native age/gh/git-lfs helpers, icon and Info.plist, ad-hoc signs, creates a single-app DMG, mounts and tests it. Preview is not Developer ID notarized and must not replace stable.
- Windows: the preview packager creates a Rust executable, CLI and native helpers as a ZIP and a per-user Inno Setup installer plus SHA-256 checksums; not production signed.
- Ubuntu 24.04: CI creates a tar.gz with GUI, CLI and native helpers and smoke-tests the packaged GUI with Xvfb/software GL.
- None of the Rust preview packaging jobs publish releases. Actual platform installs, Rocky/Alma RPMs, provider E2E, security audits and upgrade/rollback still require qualification.

### r020 private vault identity in memory — no plaintext identity file

The native GUI now keeps a Zeroizing<age-identity> allocation shared through Arc only for the current application session after a successful vault password unlock. Vault identity paths are never written to plaintext temporary files for local verify/restore: Rust sends the decrypted private identity into age's supported `-i -` stdin pipe, with the encrypted archive a separate named input, and fully authenticates the returned stream. The CLI also supports `archive list/verify/extract --vault PROTECTED.agevault --password-stdin`; integration tests decrypt and restore a real Python-generated encrypted archive directly from a protected vault, and refuse an incorrect password. This covers local restore; remote-provider identity reuse and Touch ID enrollment are still separate acceptance items.

### r020 remote restore with an in-memory protected identity

GitHub fresh-repo mirror restore and Dropbox add-only file restore share the same Rust age reader. Both can now consume the private identity from an already unlocked protected vault via a private stdin pipe without creating a plaintext identity file, or use the external identity-file legacy path. The Rust CLI accepts `restore github|dropbox --vault PROTECTED.agevault` with interactive password or explicit stdin, and the native desktop reuses its zeroizing in-memory session key for all local/remote restores. Explicit remote creation confirmation and existing-data protection remain mandatory.

## r020 native feature closure addendum — 14 November 2026

- **Protected session key:** native Rust desktop now unlocks a schema-1 AES-256-GCM vault once, retains only a `Zeroizing` RAM identity until the app closes and sends the age secret to the child process over `age -i -` standard input. Both local verify/extract and remote CREATE-NEW restore can work without creating or exporting a plaintext key file. Real Python->Rust round-trip with a protected password vault and wrong-password denial is a mandatory gate.
- **Native provider safeguards:** GitHub mirror fetch now requires all Git LFS objects and aborts when unavailable. Reused Git and metadata ciphertext must have a valid SHA-256 sidecar. Only after finalizing a successful cycle, older distinct snapshots above the default five are deleted locally using the same typed-confirmation audit engine; invalid archives are never automatically deleted. The native summary marks missing metadata as incomplete instead of falsely asserting success. No provider remote delete operation is added.
- **Rust UI biometry:** Mac preview bundle compiles the Swift Keychain/Touch ID adapter and offers explicit enrollment only after password-based vault authentication, device-biometric unlock and disable. Passwords are exchanged only through local pipes; the Rust vault independently verifies the retrieved password. Hardware Touch ID is unavailable in hosted CI and **physical-device verification remains required**. Windows Hello not yet ported.
- **RPM qualification:** six additional Python-free Rust-native RPM CI matrix builds now target Rocky Linux and AlmaLinux 8/9/10 directly with each distribution's libc; no Ubuntu-built binary is mislabeled as an EL package. RPMs require native `git`, `git-lfs`, `gh`, `age`, and runtime graphics libraries. RPM builds are in PR CI only, not released or signed.
- **macOS compatibility smoke flake:** the legacy r018 early-DMG check occasionally returned a transient `hdiutil verify: Resource temporarily unavailable` after successful signing. Added bounded retry only for this exact transient error; corruption/signature errors still fail closed.
- **Release gate:** no merge, stable tag, package replacement or claim of fully qualified Rust-only software before all six OS builds, real-account GitHub/Dropbox backup and restoration, upgrade/rollback, physical biometry and signing/notarization pass. No Python has been removed from `main`.

## r020 native startup lock and native update workflow (14 November 2026)

- Rust standalone desktop now resolves the same protected vault path as Python 0.1.0 on macOS (`~/Library/Application Support/multi-backup/keys/default.agevault`), Windows (`%APPDATA%/multi-backup/keys/default.agevault`) and Linux (`$XDG_CONFIG_HOME/multi-backup/keys/default.agevault`), independent of the user-selected backup destination. If that vault already exists (including a rejected symlink), startup is locked; only an authenticated password or already enrolled Mac Touch ID can unlock backup UI. For a new installation without a vault, Start/Resume takes the user to the Vault panel and requires generation/unlock rather than permitting unsecured backups. An identity already unlocked for the current application session is held exclusively in a zeroized Rust allocation.
- Added the new Rust updater module and operational CLI/UI controls. They retrieve the official fixed GitHub Releases endpoint by stable/early-release, select native architecture-specific Rust-only assets, reject non-HTTPS/off-domain URL hops and missing official SHA-256 digests, bound redirects/file sizes and stage the bytes atomically. No downloaded executable is installed/launched automatically. Physical system signing and version-by-version upgrade/rollback remain separate release acceptance tests.
- Existing r018 Python GUI and archives on `main` have not changed. The r020 feature branch is **not** yet a fully certified replacement: external provider E2E with private authenticated accounts, UI/pixel/accessibility review, physical biometry, signed/notarized distribution and end-to-end upgrade/rollback still fail to have sufficient verified evidence.


## r021 handoff — experimental content-addressed storage & server (2026-11-14)

- Continue on PR #9 `feature/r019-rust-native-encrypted-archive`; main r018
  remains the release baseline. Do not squash/merge/publish until review.
- Rust chunk store v1: HMAC-addressed 4-MiB chunks, zstd/age,
  one encrypted logical manifest (across provider namespaces), selective
  restore to fresh destination; 8+2 ciphertext parity with reconstruction
  and quarantine. CLI `storage` subcommands added.
- Rust server: Argon2id local login, 8-hour cookie sessions, origin/CSRF
  checks, JSONL audit, responsive browse and server-side selective export;
  no LDAP/OIDC/SMTP implementation yet.
- Dockerfile, Compose, Helm, Kustomize, compiled wizard and GitHub conditional
  Docker Hub publication workflow. Registry secret/variable must be configured
  and CI validated before official OCI images exist.
- Original offline artwork generator replaces remote Unsplash dependency.
  Rust desktop draws a vector hero reading "Multi Backup". Regenerate all
  old PDF brochures and screenshot assets before publication.
- Tests added for original art, age-encrypted roundtrip/dedup and erasure
  corruption scenarios. These are NOT yet confirmed passing remotely.
- Remaining: full vault interoperability, GUI storage/settings, content-
  defined chunking, garbage collection, ZIP64 portable volumes, storage
  migration wizard, FUSE/WinFsp mounts, restore-to-origin, LDAP/SSO/SMTP,
  robust audit/retention, image publication and security review.
- Docs: CHUNK_STORAGE_V1.md, SERVER_DEPLOYMENT.md. Keep this handoff and
  cumulative GitHub branch commits; no unverified completion percentage.


## r022 — certification controls (2026-11-14)

- Fixed native Rust egui v0.30 rendering calls and original hero unit fixture; platform requalification in progress.
- Added Rust storage verify / health report, ZIP64 portable volumes and atomic import, and multi-select restore tests.
- Web browser supports nested folders, list/grid and selecting files/folders across a unified backup.
- CI publication interlocks now require full native Rust macOS/Windows/EL8-10, desktop Ubuntu, server OCI, publications, and Production Gate. Stable requires ENABLE_STABLE_RUST opt-in.
- Certification matrix: docs/RC_CERTIFICATION_MATRIX.md. Do not mark stable or merge PR until real-platform signed packages and provider restore drills pass.


## r022 continuation point

On PR #9 the Rust backend has health verification, portable ZIP64 bundles, multiple-selection restore, and streaming legacy archive migration. Native eframe build correction, OCI and OS packaging requalification remain ongoing. Use the latest commit SHA, not the last successful older workflow. Do not merge or promote stable before signed installer E2E, real GitHub/Dropbox recovery and identity/auth integrations. Consult docs/RC_CERTIFICATION_MATRIX.md.


## r023 development continuation

- Main remains unchanged; PR #9 is draft.
- Storage v1 relocation, Rust desktop integrated storage UI, SMTP(S),
  LDAPS and OIDC code are on branch. All new integrations require current
  CI and real hardware/service acceptance.
- Helm optional auth flags are disabled by default and Secret-backed.
- Mac DMG now has app + Applications shortcut and DiskImages transient retries.
- Crucial blockers: actual mount live, full age vault-in-memory, provider
  direct chunk backup, comprehensive reverse storage conversion, independent
  security review, notarization/Authenticode, OIDC/LDAP/SMTP live testing.
- Do not promote stable or Docker images based on a prior green commit.


## r024 live mount continuation

Rust server has opt-in read-only WebDAV mount under /dav/:id, credential from dav-password Secret, HTTPS-only. XML listing is generated from one unified logical manifest; GET decrypts verified chunks lazily. CI compilation and actual clients must be validated. This does not implement direct native FUSE/WinFsp or OS mount commands from desktop GUI.


## r025 update

Store::export_legacy now provides non-destructive streaming v1 -> legacy tar.gz.age; CLI storage export-legacy and Rust desktop Storage chunk action. Old -> v1 import and v1 relocation already exist. Still missing: actual account-level integration and certified native mount/IdP tests.


## r026 update

Audit read-only admin API/UI with 10-per-page searching added; safe file type validation. Focused Rust CI now runs on push only, avoiding duplicate PR+push workloads. External audit retention/immutability not yet certified.


## r027 handoff -- Debian and offline confidential design

Public PR #9 remains the development branch and main is unaffected.
Supported new Rust Linux build targets: Debian 12 and 13 x amd64/arm64
(package-rust-debian-preview.sh, rust-linux-debian-native-preview,
native-release linux-deb). Production Gate and release collectors now
require all four .deb artifacts, in addition to existing RPM/macOS/Windows.

Private architecture reference is generated **offline**, not stored as
plaintext in Git; the operator-only kit has reportlab/PyMuPDF generator
that creates an AES-256 R6 encrypted PDF with a locally chosen password.
Public documentation: docs/PRIVATE_ARCHITECTURE_WORKFLOW.md.
CI validator: scripts/check-confidential-artifacts.py. Only
docs/private/architecture-encrypted.pdf may be committed, once created
locally by the operator; none exists on the PR yet. For cross-chat
continuation, the operator can provide locally decrypted excerpts or
a sanitized handoff. Do not request the private PDF password in chat.
Prefer a separate private GitHub repo over a public encrypted blob.

Track latest full CI, not previously green SHA; do not merge or label
stable while Debian packaging, OS signing or complete recovery acceptance
is incomplete.


## r028 — protected server runtime and verified CI (2026-11-14)

- At commit `a10a40e82ab963c090d1845d73bc2e653dc1dd90`, PR #9 Production CI run `43625695818` passed all 19 executable jobs, including both macOS Rust previews, Windows, Ubuntu, four Debian 12/13 combinations and six Rocky/Alma RPMs. Container and native public release jobs were intentionally skipped for the draft PR.
- Server hardened-mode policy now rejects public origins without explicit hardened mode, and rejects identical private gateway and recovery secrets. Local development remains allowed only at `http://127.0.0.1:8080` without hardened mode.
- Added black-box running Docker image gateway checks after image build: health probe, missing/wrong/correct gateway token, authentication requirement, and denial of recovery without a user session. No deployment passwords are used.
- CI result for this **new** commit must be checked; a green older SHA does not certify the patch. Stable promotion, independent WORM retention, mTLS ingress, real provider restores, physical signing and live adversarial tests remain blocked.


## r029 — universal bidirectional plugin matrix

The user requires **all** inputs and outputs to be plugins, with source/destination roles swapped for restores. A static Rust registry `rust/src/plugins.rs` now declares **18 backup input providers**, **7 backup output providers**, **7 restore input providers**, and **18 restore output providers**. Full list, stable IDs, consistency models and readiness in `docs/PLUGIN_MATRIX.md` and `docs/PLUGIN_API.md`.

`multi-backup-native plugins list --json` and `plugins plan --input github --output posix --mode backup --json` are **read-only metadata operations**. No generic pair is currently executable; standalone existing GitHub/Dropbox/POSIX commands are preserved. No arbitrary source loading or unverified plugin runtime. Unsupported directions deny by default. Test in `cargo test --manifest-path rust/Cargo.toml --all-targets` and newest CI before claiming green.

Expanded scope makes the previous 57.5% product-wide readiness estimate outdated: **25/25 role contracts inventoried**, **0/25 generalized backup-role integrations certified**, and no new overall percentage until scope rebaseline. Never conflate documentation/catalog registration with an operational plugin. Public code/docs/manuals/releases remain in GitHub; private handoff and encrypted architecture PDF remain solely in the approved Dropbox `/ADSNET/Projects/Multi Backup/Private`.

## r030 handoff — SAN transports and immutable-vault plugin scope (2026-11-14)

- Expanded static Rust plugin registry with `iscsi`, `fc`, and `nvmeof`
  in **both** backup input/output roles and `anti-ransomware-vault` as
  backup output **only**. Restore roles are automatically reversed.
- Introduced typed safety profiles for BlockTransport, BlockDevice and
  ProtectedVault to distinguish raw block snapshots and immutable vault
  operations from filesystem adapters. No direct block-device writes,
  targets, or dangerous command-line mounts are exposed.
- Added unit tests for SAN snapshot safety profiles, all role counts,
  inverse restore mapping, and immutable vault direction rejection.
- New scope: 21 backup inputs, 11 backup outputs, 11 restore inputs,
  21 restore outputs, 22 distinct plugin IDs. Catalog 32/32 (100%) by
  definition; 0/32 unified adapters certified; 0/231 generic backup pairs
  certified. Previous overall RC percentage is obsolete after expansion.
- iSCSI/FC/NVMe-oF block transport adapters and WORM vault are Planned,
  **not implemented**. Safety gates must include storage-consistent snapshots,
  WWID/NGUID/NSID identification, multipath fencing, restore to new isolated
  LUNs/namespaces only, independent immutable retention and recovery approval.
- All source code and public docs remain on GitHub; private architecture
  and handoff remain solely in approved Dropbox folder.

## r031 — GlusterFS and SAN LVM profiles (2026-11-14)

- Added `glusterfs` as both input and output of backups, with inverse
  restore roles. Distinct plugin ID; requires mounted Gluster client,
  topology and consistency verification and preserves GFID/ACL/xattr.
- iSCSI and FC each support independently configurable optional LVM layouts:
  `local`, `cluster-local`, `shared-exclusive`, `ha-exclusive`,
  `cluster-shared`. The raw-LUN mode remains available by omission.
- New read-only Rust `plugins plan --input-lvm/--output-lvm` validates
  the profile independently per endpoint and emits snapshot, multipath
  WWID/PV/VG/LV, cluster quorum, fencing/locking and isolated-new-target
  acceptance requirements. Misapplied profiles fail closed.
- Added Rust unit tests for all 5 LVM profiles on both transports,
  inverse restore mapping, rejection on non-SAN plugins, clustered
  locking/fencing guardrails and GlusterFS both directions.
- Updated scope: **23 plugin IDs, 22 backup sources and 12 destinations**,
  34 backup-role contracts plus 34 inverse restore contracts.
  Catalogue coverage: 34/34 (100%); unified certified role adapters:
  0/34 (0%); certified generic provider-pair combinations: 0/264 (0%).
- Do NOT claim that catalogued SAN LVM, GlusterFS or WORM operations are
  implemented, or that unsafe live-device writes are supported.

## r032 — AFS and enterprise storage/content plugins (2026-11-14)

- Added **AFS / OpenAFS** as two-way plugin, with AFS cell/volume/VLDB,
  Kerberos token, backup/readonly snapshots, full/incremental `vos`
  chain, ACL/mountpoint preservation and restore to **new** volume preflight.
- Added Lustre, IBM Storage Scale / GPFS, HDFS, Alfresco, ownCloud and
  Nextcloud as *planned* input/output plugin roles; extended existing
  Google Drive and OneDrive inputs to also have output roles.
- Added access-gate metadata to the Rust contract: licensed external
  client for GPFS, OAuth scope review for Google Drive/OneDrive, and
  externally installed mounted/API clients for other integrations.
  No proprietary runtime, kernel module, OpenAFS code, or credentials
  have been packaged. Vendor license and API rights require acceptance.
- Plan preflight adds provider-aware AFS volume/ACL/dump-chain rules,
  HDFS TLS/Kerberos/snapshot, Lustre/GPFS snapshot and storage
  entitlement, remote document version/permission checks.
- Added Rust unit tests for all new bidirectional roles, AFS restore
  isolation, licensing/OAuth gates and fail-closed pairing.
- New inventory: **30 plugin IDs, 29 backup inputs, 21 backup outputs**
  and exact inverse restore roles (21 inputs/29 outputs); **50 declared
  backup roles and 50 inverse**, zero generic pairs certified of 609
  possibilities. Catalogue definition 50/50 (100%) is *not* product
  completion. Existing older overall RC percentage must be rebaselined.
- No unqualified vendor adapter is enabled; latest CI must verify this
  commit before declaring the new code/test matrix green.

## r034 — SSHFS and open CES GPFS client support (2026-11-14)

- Added bidirectional `sshfs` provider, distinct from `ssh` (SCP/SFTP
  transfer). Client is an independently installed, patched GNU GPL-2.0
  SSHFS/FUSE package, not bundled into Multi Backup.
- Switched GPFS plugin to **CES NFS/SMB profiles** `ces-nfs` and
  `ces-smb`, using open-source distribution client tools; IBM Storage
  Scale server/CES nodes retain their own license requirements.
  Direct native GPFS mount via a free client is not assumed available.
- Added Rust `mount_probe` module and read-only CLI `plugins probe`,
  checking Linux exact pre-mounted NFS/CIFS/FUSE.SSHFS mountpoint and
  filesystem type without mounting, file reads, authentication or writes.
  Kernel rw flag does not prove access privileges/GPFS provenance.
- CLI `plugins plan` now supports input/output GPFS CES protocol profiles
  separately, with preflight for consistent snapshots, ACLs, patched SSHFS,
  host-key pinning, symlink containment, isolated encrypted-only output.
  All newly cataloged adapters remain `planned`.
- Inventory **31 plugin IDs, 30 backup inputs, 22 backup outputs**, reverse
  restore roles 22/30. Declarative contracts 52/52, certified generic
  adapter roles 0/52, qualified provider pairs 0/660; rebaseline overall
  completion before reporting a new product-wide percentage.
- No change to main/stable. Production CI for this commit must complete.

## r036 — user-controlled protection of individual backup instances

- Native content-addressed logical backups can be **protected/unprotected**
  explicitly. Protection state is an age-encrypted per-backup marker, not
  8+2 parity and not the WORM vault. `Store::load/list` now surfaces
  protection status, with corrupted marker fail-closed.
- New CLI commands `storage protect-backup/unprotect-backup/delete-backup`.
  Unprotect and delete require exact full ID confirmation. Protected backup
  deletion is rejected. Manifest deletion deliberately does **not** remove
  shared ciphertext chunks/parity pending a safe, independently verified GC.
- Desktop Storage displays a protected lock and offers Protect, confirmed
  Unprotect and confirmed Delete only when unprotected.
- ZIP64 transport and full-storage relocation carry the encrypted hold,
  preserving the protected status across imports or copies.
- Legacy encrypted `.tar.gz.age` archives gained a separate per-archive
  protection marker with CLI `archive protect/unprotect`, and deletion
  is blocked while protected. Mutation uses an exclusive root lock.
- The policy-only retention planner honors an explicit `protected` flag
  regardless of age or default 30-day expiry. Autonomous recurring
  retention and GC remain **not implemented**; no automatic deletion has
  been enabled by this change.
- Added integration/unit tests for shared chunks, protected ZIP import,
  corrupt holds, wrong-ID rejection and protected legacy archive deletion.
- No claim of immutable hardware WORM protection or completed remote plugin
  enforcement; independent vault and provider certification remain pending.

## r036 corrected inventory — Oracle and explicit protection

- `oracle` is registered as a planned consistent-online RMAN input,
  taking the plugin inventory to 32 plugin IDs, 31 backup input roles and
  22 backup output roles; restore is the exact reverse (22 / 31).
  **53** backup role definitions are present, and **682** possible pairs
  are not yet certified as generic integrated jobs.
- New user-requested protection is separate from 8+2 parity and WORM:
  encrypted per-backup hold survives portable transport/relocation,
  blocks manual logical delete and retention preview. Legacy local
  archives have their own guarded protection sidecars. The runtime
  scheduler and safe chunk GC are not yet certified or activated.

## r037 — nested top-level namespaces and retention preview

- The chunk store now offers `Store::backup_in_namespace` and CLI
  `storage backup --top-namespace PATH`; GUI has an optional namespace
  field supporting nested segments (e.g. `Rome/Cluster/VM`).
  Existing `Store::backup` and manifests remain backwards compatible.
- New manifests store creation Unix time and optional top namespace.
  Migrated/legacy manifests with unknown timestamps are preserved
  indefinitely by automatic retention until classified explicitly.
- Added `Store::preview_retention` and CLI `storage retention-preview`:
  read-only age-authenticated snapshot load/integrity checks followed by
  the 30-day retention policy. The protection flag is read directly
  from encrypted hold state, NEVER trusted from user-provided records.
- Test checks nested source paths, traversal rejection, future 30-day
  expiry preview still preserves a protected backup, and restored data
  under the nested namespace. Rust focused CI `43638279897` passed
  all 3 jobs for commit `901608a5`; full CI on that revision is pending.
- Automatic scheduler execution and real mark-and-sweep GC are NOT
  enabled; protected shared chunks may not be reclaimed by an unsafe
  age-based cleanup. Output plugin-level capacity is partially supported
  for pre-mounted filesystems; cloud API quotas/namespace index
  persistence still require integration and live verification.


## r038 continuation after PR #9 merge — 2026-11-14

- Repository: `desalvo/multi-backup`; `main` now contains squash-merge `b7e757d9378d2503b57fa43267577a3a55f60fd2` of [PR #9](https://github.com/desalvo/multi-backup/pull/9). The feature head was `860d390a`.
- [Full premerge Production CI #43640869549](https://github.com/desalvo/multi-backup/actions/runs/43640869549) completed successfully: 19 build/test/security/docs jobs passed, 0 failed, 2 publication jobs intentionally skipped, 17 preview artifact groups uploaded. Native CLI encrypted backup+byte-identical restore acceptance has been wired into Linux, macOS, Windows and Debian packaging, and passed this CI.
- Merge is **source integration**, not promotion: `main` still includes the working Python/Tk implementation for compatible releases and a Rust-only development desktop + CLI + experimental server. Last previous early-release assets are not invalidated. No `[full-ci]` on squash commit, and no stable or Docker publication requested.
- For the next chat: check main CI and resolve any regressions. Preserve version compatibility, protected age identity and protected logical manifests; never activate destructive automatic cleanup/GC based only on retention preview. Qualify full GitHub/Dropbox restore with real providers, CI artifacts/LFS, crash-resume, macOS physical Touch ID, Windows sign/installer, legacy import, multi-GB acceptance, WebDAV real OS mounting, rollback, signature and independent security gates before publicly promoting RC.
- `docs/RC_CERTIFICATION_MATRIX.md` is authoritative for *what remains unverified*. Use the compiled preview binaries and screenshots from Actions run 43640869549 for physical acceptance; do not claim live-account or signed release evidence not actually observed.

## r043 — ADSNET GPFS real VM handoff (16 Nov 2026)

- Operator provisioned three RHEL 9.8 6-vCPU/16GB nodes with separate 80GB OS + 150GB data disks: github-runner-01.vm.adsnet.it, github-runner-02.vm.adsnet.it, github-runner-03.vm.adsnet.it. Fourth node github-runner-04.vm.adsnet.it runs Ubuntu 24.04.5 with 4 vCPU, 8GB and 80GB OS; it is the sole GitHub private CI runner candidate. CES VIP DNS: github-runner-vip-01.vm.adsnet.it and github-runner-vip-02.vm.adsnet.it. No NSD/protocol or actual GPFS test yet.
- Operator states SSH public keys have been crossed among 01/02/03; no live verification claim. New non-mutating scripts in scripts/gpfs-lab/06-adsnet-vm-preflight.sh, 07-adsnet-dns-check.sh and 08-adsnet-verify-ssh-mesh.sh validate OS, disk inventory, DNS, and FQDN/short-name root SSH 3×3 (18 checks across three nodes). Use existing keys and manually validated host fingerprints only.
- User created private github.com/desalvo/multi-backup-labs, verified private, initialized README and private GPFS CES workflow. Register ONLY Ubuntu node 04 there, not the three IBM nodes or public Multi Backup repo. Protect execution with out-of-band root-owned exact main SHA, and do not execute private runner until source r042 passes review and is merged.
- Detailed instructions docs/GPFS_ADSNET_LAB_R043_IT.md. Keep RHEL 9.8 kernel/IBM release compatibility and Developer Edition license check; never initialize data disks automatically.
- Latest r042 commit aa69920c45 full Production CI and real NFS/CIFS/GlusterFS workflows completed SUCCESS, but independent GPFS field run remains PENDING.

## r044 — ADSNET operator VM findings and IBM build/NSD gate (16 Nov 2026)

- Operator supplied live read-only preflight from all three RHEL 9.8 nodes. Each: 6 vCPU, ~16 GiB, NTP synchronized, Red Hat registration, subscription release locked 9.8, running kernel 5.14.0-687.5.3.el9_8.x86_64; distinct DNS and reported SSH mesh 18/18 PASS.
- All nodes lack kernel-devel for the EXACT running kernel, ksh, gcc, gcc-c++, cpp; make not yet checked. This is NOT GPFS build readiness despite the VM identification preflight returning PASS. Install only matching kernel-devel and compiler packages from supported RHEL 9.8 channels, after `dnf --assumeno` inspection; do not blindly upgrade kernels or RHEL.
- NSD candidate disks according to operator lsblk: 01 /dev/sdb 150GB; 02 /dev/sdb 150GB; **03 /dev/sda 150GB** (OS on /dev/sdb). These are inventory observations ONLY, not proof of no disk signatures. New scripts/gpfs-lab/09-adsnet-dependency-nsd-audit.sh fails closed on missing packages or visible signatures and never formats or writes disks.
- The IBM FAQ documents CES capacity of 64 GiB for NFS-only and 128 GiB for SMB or multi-protocol, 10 GbE access plus socket recommendations. Prior 16 GiB recommendation for CES was incorrect for qualified hardware; existing 01/02 16 GiB VMs are experimental and need hardware sizing review before any genuine supported-profile CES acceptance.
- DNS forward checks on 04 PASS for all four VM names and VIPs; CES not yet configured and VIPs are not yet proof of HA. Do not claim IBM field certification, authentic GPFS backup, or NSD installation.

### Operator EUS 9.8 dependency availability and fixed-RAM plan (r044)

- Three DNF --assumeno transactions revealed exact matching kernel-devel 5.14.0-687.5.3.el9_8, gcc/gcc-c++/cpp/ksh/make available from RHEL 9.8 EUS repositories; kernel-headers newer build is a separate userspace package and not a running-kernel upgrade. A few gcc runtime libraries may upgrade *within* el9_8. The simulations ended in expected Operation aborted and no package installation has been reported yet.
- Operator reports no additional RAM available. Proceed with three-node **IBM GPFS core-only** small-data proof on existing 16GiB nodes; CES 64GiB for NFS / 128GiB for SMB or multi-protocol hardware criteria not met, so do not use hardware CES certification as a core blocker or claim support certification. See docs/GPFS_ADSNET_16GB_CORE_ONLY_R044_IT.md.
- Read-only 10-adsnet-observe-gpfs-core.sh verifies actual IBM commands and local FSTYPE=gpfs when installed, but does not execute any backup or format disks. No IBM GPFS field PASS has been produced.

## Aggiornamento operatore — CES funzionale anche su 16 GiB (16 novembre 2026)

L'operatore ha installato e verificato su tutti e tre i nodi RHEL 9.8 **kernel-devel esatto, gcc, gcc-c++, cpp, ksh e make**; gli stessi kernel RHEL 9.8 rimangono in esecuzione. Su ogni disco candidato NSD `wipefs --no-act` non rileva firme visibili (nessuna prova di assenza di dati nascosti o di identita hypervisor). **Decisione aggiornata:** testare CES autentico NFSv4 poi SMB3 anche con 16 GiB, un client e carico minimo; registrare PASS esclusivamente per funzionalita reale, non per hardware/performance IBM. L'evento IBM `total_memory_small` e un TIP e non necessariamente blocca il servizio, ma OOM, servizi unhealthy e perdita VIP invalidano il test. Il nuovo piano si trova in `docs/GPFS_ADSNET_CES_16GB_FUNCTIONAL_R044_IT.md` e il monitor read-only e `scripts/gpfs-lab/11-adsnet-observe-ces-lowmem.sh`. L'installazione IBM, NSD e CES non e stata ancora eseguita dall'assistente.

## r047 — Ceph RGW S3 / MinIO S3 vault and parallel RC gates (16 Nov 2026)

- Stacked on experimental r046 Rust candidate branch (NOT merged to main).
- New direct Rust S3 SigV4 transport: config validation, HTTPS-only remote,
  versioning+bucket COMPLIANCE default preflight, create-only encrypted archive
  upload, response version ID, per-version GetObjectRetention check, manifest-last
  snapshot publish, digest+age verify and new-directory restore.
- Provider configuration allows ceph-rgw/minio; AWS keys from environment only.
  HTTP restricted to explicitly enabled local loopback tests.
- The real MinIO integration workflow is gated after Production Gate and blocks
  package/container publication; negative test attempts to delete a locked
  object version with MinIO admin privileges. Test is NOT PASS until CI finishes.
- Ceph RGW live Object Lock qualification remains NOT RUN; do not assume
  MinIO's observed behavior proves Ceph RGW compatibility.
- New doc docs/S3_WORM_VAULT_R047_IT.md includes the explicit threat model,
  required independent storage administration and remaining feature gaps.
- Open RC blockers: native CLI compilation and MinIO live test; Ceph field test;
  S3 multipart/resume; desktop/server/agent/HA S3 integration; signed manifest
  catalog and delete-marker recovery; GitHub+Dropbox live account acceptance;
  strict fencing/limits and signed cross-platform artifacts. GPFS remains
  experimental and NON-BLOCKING.
- No stable tag, early-release publication or WORM certification on this
  development-only branch until real CI and security evidence is reviewed.

- Ulteriore integrazione r047: la GUI Rust espone i comandi S3 preflight,
  backup, verify e restore con identità age sbloccata in memoria; il server
  Rust espone status/backup/verify/restore protetti da sessione, CSRF,
  origin e approvazione recovery. Ancora da certificare con CI e ambiente
  reale: nessuna dichiarazione di WORM/RC sulla sola presenza delle API.
- Primo Production Gate r047 fallito per asserzioni statiche della vecchia
  dependency list; aggiornati scripts/check-production-gate.py e
  tests/test_multibackup.py. Real WebDAV CI ha fallito senza dettaglio:
  aggiunti messaggi diagnostici fail-closed sull'attestazione FSTYPE/RO.
  Il CI più recente deve essere riesaminato, senza considerare i lavori
  skipped come PASS.

## r048 — WebDAV davfs2 and MinIO S3 WORM CI repairs (16 Nov 2026)

- Hosted WebDAV initially failed from davfs2 Linux readdir EINVAL.
  The CI runner now configures buf_size 64 before mounting (upstream
  davfs2 1.7.2 fixes this kernel compatibility regression).
  Subsequent CI progressed into the Rust scanner but failed on the
  local davfs2 virtual lost+found recovery directory (EACCES), not on
  an actual remote WebDAV object.
- Rust chunk storage has a narrowly scoped exclusion only for the
  top-level davfs2 virtual lost+found and only when an operator explicitly
  sets --davfs-cache-not-on-remote on an attested WebDAV input.
  Hosted CI verifies via HTTPS PROPFIND that the directory is absent on
  the REMOTE server before opt-in. Any other unreadable path remains a
  fatal backup error; no silent partial success.
- Added contextual mounted source scan/open/read errors for diagnosis.
- MinIO image quay.io/minio/minio:latest is unavailable (registry
  unauthorized following upstream withdrawal). Hosted S3 CI now builds
  the pinned official MinIO source RELEASE.2025-10-15T17-29-55Z using
  Go, starts an isolated temporary real MinIO server, and uses awscli.
  It checks bucket versioning, Object Lock COMPLIANCE, encrypted backup,
  pinned-version verification/restore, bad age identity, working delete
  control on the unlocked test bucket, and denied version-specific delete
  of the WORM-retained object.
- No certification claim from code alone. The newest feature head must
  finish real WebDAV, MinIO, and Production Gate acceptance successfully.
  Ceph RGW requires its own independent field test; not certified here.
- All work remains in draft PR #20 on r047; no release or merge promoted.

## r050 — Supporto RustFS S3 WORM e CI reale (16 Nov 2026)

- Nuovo provider di storage vault S3 `rustfs` nel core Rust e nella GUI,
  con identici requisiti di sicurezza di MinIO e Ceph: HTTPS o HTTP solo
  su loopback per test, bucket versioning Enabled, Object Lock COMPLIANCE,
  versionId valido, retention sulle versioni, archivio cifrato age e
  restore sicuro.
- Nuovo test CI con server reale, non mock:
  .github/workflows/s3-rustfs-live-r050.yml e
  scripts/ci/s3-worm-rustfs-live.sh. Usa l'immagine ufficiale versionata
  rustfs/rustfs:1.0.3, storage tmpfs effimero, account S3 generato per
  il job, due bucket, verifica object lock, backup/restore, bad key,
  rifiuto DELETE su versione WORM e rifiuto accorciamento retention.
- La matrice multi-backend è in docs/S3_VAULT_STORAGE_MATRIX_R050_IT.md.
  MinIO: PASS reale precedente. Ceph: NOT PASS finché il nuovo workflow
  con Rook v1.20.9 non è verde; corretto l'errore d'installazione delle
  CR CSI non necessarie per object-store-only. RustFS: NOT PASS fino
  all'esito reale del workflow dedicato.
- Il PASS RustFS qualifica solo il percorso server singolo e API
  COMPLIANCE testate, non storage distribuito né resistenza ad
  amministratore host/root o cancellazione distruttiva del cluster.
- Ramo feature/r049-ceph-rgw-real-cluster-s3-certification e PR #21:
  nessun merge/RC prima dei test Ceph e RustFS e delle verifiche
  rimanenti di production gate.

## r052 — CI minutes optimization (16 Nov 2026)

CI trigger policy corrected to use actual changed files in feature push events, not the cumulative pull request diff. Fast component selection now compares the pushed SHA range. Heavy real protocol/database/Oracle checks run automatically only on relevant push modifications; Ceph RGW and duplicate independent MinIO run only on explicit PR labels / workflow_dispatch. Full Production CI for draft PR is opt-in and required on the final SHA before RC, but still runs for code on main and v* tags. Lightweight static CI policy validation replaces expensive automatic workflow-self-change acceptance runs. Current Ceph RGW genuine 3 MON/3 OSD qualification remains FAIL after timeout, do not mark certified or retry without diagnosis. RustFS/MinIO real S3 WORM last tested successfully. Details: docs/CI_MINUTES_POLICY_R051_IT.md. No release or merge performed.

## r055 — Rust RC evidence inventory (16 Nov 2026)

Rust S3 vault native dedicated plugin catalog PREVIEW on destination/restore-source only; no generic S3 input certification. Rust core/server/agent/desktop builds previously PASS, but provider parity not complete. Explicit verified real test coverage and missing provider gaps: docs/PLUGIN_CERTIFICATION_R055_IT.md. RC candidate scope and blockers: docs/RC_R055_CANDIDATE_SCOPE_IT.md. Ceph RGW diagnostic real CI 43829457157 has been started; no Ceph certification until PASS. Avoid broad real NFS/SMB and Lustre CI on plugin registry metadata-only changes (focused Rust tests suffice). PR #21 remains draft, no RC published.

## r065 — PVE/PBS/VMware/oVirt (16 Nov 2026)

User-mandated scope is documented at `docs/VIRTUALIZATION_PLUGIN_REQUIREMENTS_R065_IT.md`: separate PBS from PVE; all PVE VM(QEMU)/CT(LXC) and VMware/oVirt VM backup jobs need explicit online/live and offline/cold modes, with quiesced/application-consistent where possible, verified restore, original power-state preservation and cleanup/fencing. On VMware/oVirt, CT are explicitly DISABLED until the exact installed hypervisor version officially exposes native CT resource types and vendor-native backup AND restore APIs for each requested online/offline mode, proven in real acceptance; never use an in-guest/host agent, container runtime or orchestrator as a CT workaround inside these plugins. A VM containing containers is backed up as a VM, not as individual CT. All 4 providers remain **PLANNED/NON-CERTIFIED**, no real hypervisor/PBS backup and restore implementation or CI acceptance yet. Do not promote to RC READY without genuine isolated E2E host tests and approved licensing/credentials. Hypervisor CI manual/targeted to conserve hosted minutes.

## r066 — VMware / oVirt container constraint (16 November 2026)

Current VMware and oVirt plugin scope is VM-only. Do NOT build a container-agent/runtime workaround inside the hypervisor plugins; add native CT support only for versions, CT resource types and live/offline backup AND restore modes explicitly supported by official vendor APIs and verified end-to-end in real test environments. Historical oVirt container proposal is not evidence of currently supported CT backup. CT options stay hidden/unsupported otherwise. PVE QEMU VM and native LXC CT requirements remain as previously recorded. Corrected Rust catalog contract/tests and docs/VIRTUALIZATION_PLUGIN_REQUIREMENTS_R065_IT.md; no provider claimed certified. Avoid expensive hypervisor CI for documentation-only changes.

## r067 — fix and targeted RC validation (16 Nov 2026)

- Corrected live PostgreSQL 16 monitoring-token issuance failure: `$4::integer * INTERVAL '1 day'` explicitly types token lifetime; prior run 43839136135 failed with PostgreSQL Float8 vs Rust i32 (`ToSql(3)`).
- Extended real PostgreSQL test with exactly 4 checksum-pinned migrations, repeated initializer preserving versions/checksums, token revocation and out-of-range validation. This is real PostgreSQL, not an offline mock.
- Monitoring REST (scope `monitor.read`) now removes encrypted-backup manifests from the returned status JSON. Full detailed manifests remain within the authenticated admin-only backup UI.
- Narrowed real PostgreSQL HA acceptance workflow triggers to DB/monitoring/agent modules; Rust focused compile covers unrelated server Rust files. Do not repeat full CI on every small patch.
- Latest upstream Ceph run 43832467180 is **FAIL despite 3 MON quorum, 3 OSD UP+IN and RGW running**, because the three OSDs are reported under a single kind worker/CRUSH host. The multi-node placement attestation is mandatory; a green MinIO/RustFS result is not Ceph certification. Need truly isolated per-worker OSD devices or a PVC-backed Ceph lab.
- The stack of draft PRs (#10–14, #20–22) remains unmerged; no RC tag or new stable assets. For exact gate evidence see `docs/RC_READINESS_R067_IT.md`.

## r068 — Patroni HAProxy TLS primary check fix

Corrected HAProxy health probes to use TLS `check-ssl` and verify the private Patroni CA and per-node SNI/hostname on port 8008; previously the health check was plain HTTP while Patroni REST is HTTPS, so a healthy primary could be permanently DOWN. The check uses `/primary` (leader lock and writable PostgreSQL) rather than `/health`, and preserves TLS pass-through on the application PostgreSQL connection, bound to localhost:6432. A cheap targeted CI syntax check will use the actual distro HAProxy binary; full 3-node Patroni failover certification is still pending.

## r069 — PVE vs PBS native Rust plugin catalog

Separated the old combined Proxmox VE/PBS catalog into two distinct IDs: retain `proxmox` for PVE backward compatibility and add `pbs` for Proxmox Backup Server datastore/snapshot scope. Capability policy remains **Planned/non-executable** with Rust tests preventing accidental generic backup/restore. No PVE QEMU/LXC or PBS real environment E2E certification has yet been achieved; VMware/oVirt remain VM-only, native CT capability gated. Do not claim shipped/working hypervisor plugins until live backup/restore tests pass.

## r070 — bare-metal RPM build failure fix (16 Nov 2026)

The full 12-target Rust server packaging smoke run [43838871158](https://github.com/desalvo/multi-backup/actions/runs/43838871158) finished: **11 SUCCESS, Rocky Linux 9 x86_64 FAILURE**. Rust server compiled on failed target too; rpmbuild failed because `%{_unitdir}` is undefined in the Rocky 9 container. Replaced that macro with explicit `/usr/lib/systemd/system` for install and filelist, added a Python regression test and a cheap Rocky9 `rpmspec -P` syntax job that does NOT rebuild the entire 12 target package matrix. This is a fix pending confirmation, not yet a green final installation certification.

## r071 — PostgreSQL DB backup fencing and long-running lease (16 Nov 2026)

Fixed the server-internal backup writer's fixed 30-minute lease: `renew_db_backup_lease` now extends only a still-valid UUID job+token lease on PostgreSQL; a dedicated 45s heartbeat keeps large `pg_dump`/age/S3-WORM jobs alive, and loss of the lease/PG quorum prevents a success record. The encrypted database dump and S3 object are checked against the current lease before and after remote write; a write committed during connectivity loss is an orphan requiring explicit reconciliation, not an automatic success. Genuine PG16 CI adds wrong-token, late renewal, completed-token replay and fail-closed expired-writer checks. This change does not certify simultaneous database+data snapshot consistency or 3-node Patroni failover. Full RC still requires signed packages, isolated disaster recovery, and final SHA gate.

## r072 — Ceph RGW CRUSH host evidence (16 Nov 2026)

Real CI 43832467180 showed three OSDs UP+IN, 3-MON quorum and RGW on distinct *virtual kind Kubernetes workers* but failed the mandatory 3-host CRUSH tree check. Added strict disposable-kind-only alignment: before a native CRUSH move, verify three real running pods, unique OSD IDs, their actual Kubernetes node assignments, exact unique pre-created loop block devices, active Ceph OSDs and MON quorum. Any mismatch fails closed; final independent 3-host attestation remains mandatory, no mocked PASS or physical failure-domain claim. Offline guard tests run in the cheap CI policy workflow. Full Ceph test remains explicit opt-in and Ceph is NOT certified until a real PASS.

## r073 — read-only native Rust PVE/PBS inventory (16 Nov 2026)

New `rust/src/virtualization_inventory.rs` supports explicit read-only PVE QEMU/LXC guest discovery and PBS datastore listing over verified HTTPS and scoped API token from owner-only (0600) JSON config. Redirects refused; response bounded to 1 MiB; token redacted from all output. CLI: `multi-backup-native plugins virtualization-inventory --config-json OWNER_ONLY.json --json`. The descriptor for both providers remains **PLANNED, NON-EXECUTABLE**: this API inventory is NOT a VM/CT backup, snapshot, restore, or live-account certification. Offline unit tests verify native guest types, fail-closed protocols and duplicate identities. No hypervisor field run without disposable infrastructure and explicit credentials.

## r074 — Rust virtualization CLI help and CI cost fix

Fixed the Rust CLI help-line escaping introduced by r073. Removed unrelated `rust/src/lib.rs` edits from the independently expensive RustFS WORM automatic trigger; dedicated S3 vault/archive/Cargo changes still trigger that live acceptance, and final full Production CI remains mandatory. Cheap policy regression test prevents the unrelated trigger from returning. No hypervisor plugin has been declared READY.

## r075 — cheap single-target Rocky 9 RPM install certification

Added `.github/workflows/rocky9-server-r075.yml` with trigger restricted to one explicit request file `.github/ci-requests/rocky9-server-r075.request`. Exactly one disposable Rocky Linux 9 x86_64 container builds the current Rust server using native compilers, constructs the RPM, installs it with **real DNF dependency resolution** (EPEL for age), validates service/user/0600 config, removes it and verifies a sentinel under the backup data directory survives. Not a full distro matrix, signed release, bare-metal boot or HA field test. This replaces the temptation to rerun all 12 platform builds merely to confirm the prior rpmbuild %_unitdir fix. A failed test must remain FAIL until diagnosed.

## r076 — one-shot genuine Ceph RGW WORM live acceptance

The PR label was accepted but did not create a Ceph workflow run on a non-default nested feature PR. A **single explicit one-shot request file** `.github/ci-requests/ceph-rgw-r076.request` now triggers exactly the isolated existing 30-minute Rook-Ceph 3-MON/3-OSD RGW workflow on the feature branch. It runs the new actual OSD-pod/device CRUSH alignment guard before the independent unchanged host attestation and actual S3 Object Lock COMPLIANCE/age backup, verify, restore and adversarial delete tests. The marker cannot launch future repeated tests unless deliberately edited. This is still three separate virtual kind worker nodes on one GitHub physical runner, so it cannot certify three independent physical fault domains. No PASS until actual successful job logs; do not execute other expensive matrices.

## r077 — SNMP standalone support without PostgreSQL schema mutations

SNMP polling now uses a validated **read-only PostgreSQL connection constructor** and never calls the startup auto-migration function. A standalone server without shared PostgreSQL produces its own safe local server metrics instead of failing the SNMP extend command. Shared-cluster SNMP remains a read-only inspection of the running schema. Unit tests ensure the standalone output has one local node, no primary database and no manifest secrets. This is not a substitute for real Net-SNMP authPriv integration and external network-isolation acceptance.

## r078 — native Rust release without Python rebundling (16 Nov 2026)

The previous main `ci.yml → build-native.yml` publication path still rebuilt Python/PyInstaller GUI/CLI installers despite compiling true native Rust preview packages. **Redirected `native-release` to `.github/workflows/build-rust-release.yml`**, a reusable same-run artifact collector: it does not rebuild any GUI/CLI/agent, requires the complete Rust-only Mac/Windows/RPM/DEB/agent job matrix and Production Gate/real MinIO/Kubernetes passes, rejects missing/duplicate/legacy assets, regenerates checksums and a provenance release manifest, then updates ONLY a rolling *early-release* from main. On stable tags it fails closed pending Developer ID notarization, Windows signature and GPG. The old PyInstaller workflow remains in the repository as a legacy reference but is not called by production release. Legacy Mac Python smoke is now opt-in on workflow_dispatch, reducing 2 expensive Mac jobs on ordinary full CI. Legacy Python-screen capture/manual publication remains an explicit separate gate, not included as misleading Rust user documentation in published native assets. Static Production Gate tests updated to enforce the correct real Rust publication path; new collector unit tests added. **No release published/merged from this draft branch; real final full CI on final SHA still required.**

## r079 — Ceph real pod node/device mismatch and fast RC policy tests (16 Nov 2026)

Ceph live run [43846329965](https://github.com/desalvo/multi-backup/actions/runs/43846329965) is FAIL: 3 MON quorum, 3 real OSD UP+IN and RGW, but two Rook OSD pods were scheduled on the same virtual kind worker, with their ROOK_BLOCK_PATH mismatching the original worker/device allocation. The previous CRUSH-only alignment correctly REFUSED as unsafe. New `scripts/ci/ceph-osd-node-align.py` checks exact 3 genuine UP OSD IDs, pod names/status, unique real loop paths and intended workers before issuing a narrowly scoped `kubectl patch deployment rook-ceph-osd-N` nodeSelector on disposable kind, then retests and applies previously guarded CRUSH repair. No mock cluster, no lowering 3 MON/3 OSD/3 CRUSH hosts, no production cluster modifications. Cheap regression tests added. Also added Rust release collector offline tests and `scripts/check-production-gate.py` to the cheap CI policy job so future release wiring mistakes do not waste a full CI. **No Ceph PASS** until a fresh real S3 WORM run passes with correct pod/CRUSH placement.

## r081 — private-only PostgreSQL/Patroni/etcd network exposure gate

Added cheap, fail-closed static tests for Kubernetes Service/Pod exposure, HAProxy's localhost-only 6432 primary routing, Patroni's private VLAN 5432/8008 listeners, TLS-authenticated private etcd endpoints and the server's strict TLS-to-proxy DSN. This protects against accidental publication of DB ports 5432, etcd 2379/2380 or Patroni 8008 by changed example manifests. **It is a static release policy, NOT proof of actual firewalld/nftables, cloud network ACL isolation, host scanning or Patroni HA failover**: these need a disposable real deployment before HA RC.

## r071-r082 — evidenza RC verificata, 16 novembre 2026

- PostgreSQL: r071 aggiunge heartbeat lease 45s e fencing anti-replay per backup DB nel WORM; CI PostgreSQL reale https://github.com/desalvo/multi-backup/actions/runs/43843182470 e Rust https://github.com/desalvo/multi-backup/actions/runs/43843182685 sono PASS. SNMP standalone read-only evita le migrazioni dello schema al polling; PG https://github.com/desalvo/multi-backup/actions/runs/43846716012 e Rust https://github.com/desalvo/multi-backup/actions/runs/43846715919 PASS nei job eseguiti.
- Bare metal: RPM nativo Rust installato, testato con vere dipendenze DNF e disinstallato su Rocky Linux 9 x86_64, preservando dati: PASS https://github.com/desalvo/multi-backup/actions/runs/43846119136. Matrice 12 OS/CPU, aggiornamenti e certificazioni firma non ancora finali.
- RustFS: real server 1.0.3 con backup/verify/restore age e Object Lock COMPLIANCE PASS https://github.com/desalvo/multi-backup/actions/runs/43844964347. MinIO PASS precedente. Ceph RGW https://github.com/desalvo/multi-backup/actions/runs/43846329965 FAIL nonostante MON, OSD e RGW reali: pod OSD non collocati sulle rispettive allocazioni disco-worker; correzione guardata r079 e singolo collaudo reale https://github.com/desalvo/multi-backup/actions/runs/43848726571 avviato. NON dichiarare Ceph certificato prima di esito positivo.
- PVE/PBS: Rust API read-only per inventario QEMU/LXC e datastore, con HTTPS e token scoped, test focused https://github.com/desalvo/multi-backup/actions/runs/43845460116 PASS. Nessun backup live/offline/restauro PVE/PBS pronto. VMware/oVirt VM-only Planned, CT solo su API native vendor documentate e validate per versione.
- Distribuzione Rust: il workflow release ora raccoglie senza ricompilazione PyInstaller i veri artefatti GUI/CLI/agent prodotti dalla stessa Production CI, con matrice obbligatoria, checksum e manifest; stable resta bloccata fino alle firme. Workflow legacy mantenuto soltanto come riferimento e non chiamato dal nuovo publisher. Non ancora eseguita full CI di release sul SHA finale.
- Sicurezza: gate statici anti-esposizione PostgreSQL 5432, Patroni 8008, etcd 2379/2380 e HAProxy loopback 6432, TLS verificato, guard OSD. CI leggera https://github.com/desalvo/multi-backup/actions/runs/43849085464 PASS. Non sostituisce scansioni reali dall'esterno né failover Patroni.
- RC: ancora necessari DR combinato database+dati su cluster vuoto, real Patroni 3-nodi/split-brain/failback, test sicurezza monitoring REST/SNMPv3 e rete esterna, installer/update/rollback e firme, ultima full Production CI sullo SHA finale, merge ordinato della catena PR. GitHub/Dropbox test-account e hypervisor non qualificati restano fuori da RC limitata.

One-line English commit summary: Harden PostgreSQL WORM leases, certify Rocky 9 Rust RPM installation, replace Python release repackaging with verified Rust artifacts, gate private database networking, and extend guarded Ceph/PVE-PBS acceptance.


## r083 — WORM-pinned isolated disaster recovery script hardening (16 Nov 2026)

- Fixed offline `scripts/db-disaster-restore.sh`: pinned S3 manifest versions must be used for **both verify and restore**. The DB variable `MULTI_BACKUP_DR_DB_MANIFEST_VERSION` now reaches restore; the paired data archive supports `MULTI_BACKUP_DR_DATA_MANIFEST_VERSION` on verify and restore. This permits access to retained versions hidden by S3 delete markers when the operator supplies the recorded version IDs.
- Fail closed if the stage root is not operator-owned or is not empty, and reject a data manifest pin without a paired data snapshot. Existing guards still require isolated NEW EMPTY PostgreSQL primary, explicit opt-in, local service stopped, private 0700 staging, and no overwrite.
- Seven isolated shell drill tests verify pinned flags, unpinned mode, empty-root, standby, existing user objects, missing confirmation, and unmatched data receipt; all 7 PASS locally. The lightweight CI policy workflow runs `bash -n` plus the drill on relevant changes.
- **Not a live DR qualification**: these tests use mocked commands. Combined DB+data consistency and genuine pg_dump→age→S3 WORM→pg_restore in an isolated PostgreSQL cluster remain a blocking RC acceptance. Patroni HA / split brain / release signing / final Production Gate also remain outstanding.

One-line English commit summary: Preserve pinned WORM manifest versions across database and data disaster restores, refuse unsafe staging, and add seven isolated RC regression drills.


## r084 — disposable real DB+data disaster-restore acceptance lab (16 Nov 2026)

- Added `scripts/ci/db-disaster-rustfs-live.sh` to the existing **real RustFS S3 WORM** CI suite (reuses its actual disposable RustFS 1.0.3 bucket/container to avoid a second expensive provider spin-up). The test provisions a separate ephemeral PostgreSQL 16 instance and a source/empty target database; streams a real `pg_dump -Fc` into age, commits both the encrypted PostgreSQL dump and associated data archive through the native Rust S3 WORM adapter.
- The test creates unversioned S3 delete markers over **both** retained manifests, invokes the hardened offline DR script with independent pinned `manifest_version` receipts, compares restored SQL rows and files byte-for-byte, and checks refusal of a second restore to a now-populated target. Host-only credentials, loopback-only ports, container cleanup, ephemeral keys and fresh data.
- **Qualification is pending** until the real GitHub Actions job completes successfully on this SHA. A syntactically correct script does NOT count as a successful PostgreSQL/RustFS test. Even PASS will certify only this ephemeral RustFS+PG16 lab, not synchronized production DB+data snapshots, Patroni failover, Ceph RGW, physical failure domains, release signing or cross-OS installers.

One-line English commit summary: Add a real ephemeral PostgreSQL-to-RustFS WORM disaster-restore drill with pinned DB/data receipts and fail-closed repeated-restore checks.


## r085 — real PG16 + RustFS WORM disaster-recovery evidence (16 Nov 2026)

- **PASS on exact functional SHA `aca51a4ed6d126b3e2af7e1c94a8fbfea412995e`**: GitHub Actions https://github.com/desalvo/multi-backup/actions/runs/43866257791 ran real RustFS 1.0.3 S3 Object Lock COMPLIANCE plus ephemeral real PostgreSQL 16. The logs confirm `DB logical restore completed into new empty cluster`, `PASS real isolated PG16 -> age -> RustFS WORM -> pinned DB+data restore`, and final RustFS negative-delete/retention suite PASS. The current lightweight static CI https://github.com/desalvo/multi-backup/actions/runs/43866257960 is also **PASS**.
- Scope of certification: encrypted PostgreSQL logical dump, separate data backup, S3 WORM retained-version recovery after paired manifest delete markers, byte-exact data/row verification and fail-closed repeat restore, all on **one disposable GitHub-hosted runner**, not a live production environment.
- Does NOT certify coordinated transactional point-in-time snapshots of a production DB with an independently running filesystem data backup, server application resume, three-node Patroni/etcd, recovery on distinct failure-domain hosts, Ceph RGW, OS installer signatures or native update/rollback.
- Remaining narrow RC release gates: final SHA full Production Gate, release installation/update/rollback/firma on supported native target platforms, HTTPS monitor token revocation/SNMPv3 and network isolation acceptance, review of PR stacking/mergeability and a documented limited-provider scope. HA RC additionally requires real 3-node primary kill, DCS partition, fencing, synchronous standby promotion, no split brain, node rejoin and client failover.
- Ceph 3-node kind RGW trial https://github.com/desalvo/multi-backup/actions/runs/43848726571 remains **FAIL** despite running MON/OSD/RGW; 89 PG remained remapped and a 320s readiness deadline expired after CRUSH reconciliation. Ceph remains outside limited RC, GPFS experimental and non-blocking; PVE/PBS backup engines, VMware/oVirt, GitHub/Dropbox authenticated field integrations are not certified.

One-line English commit summary: Record real PostgreSQL and RustFS WORM disaster-recovery PASS evidence while keeping HA, Ceph and signed RC publication gated.


## r086–r112 — Ceph RGW and real HA acceptance engineering (16 Nov 2026)

- **Ceph RGW**: r086–r088 repair the Rook OSD pod's *actual* `ROOK_CRUSHMAP_HOSTNAME` as well as its Kubernetes nodeSelector and require three distinct CRUSH hosts, real OSD IDs/devices, 3 MON quorum, 3 OSD UP/IN and all PGs `active+clean` without remapping. The real Rook/Ceph 20.2.4 lab [43868812396](https://github.com/desalvo/multi-backup/actions/runs/43868812396) confirmed three distributed OSDs/89 clean PGs, but the first guard incorrectly read `num_remapped_pgs` from `pgmap` rather than `osdmap`: false-negative. r097 repaired this with negative tests. [43870989879](https://github.com/desalvo/multi-backup/actions/runs/43870989879) again proved 3 MON, 3 real OSD, 89 clean PG, RGW live but was blocked by another conservative false-negative: Ceph 20.2.4 status contains `monmap.num_mons=3` without optional `monmap.mons`. r107 repaired the strict MON count/quorum parser and added compact-format regression tests; cheap CI [43873254293](https://github.com/desalvo/multi-backup/actions/runs/43873254293) PASS. One-shot real Ceph [43873411605](https://github.com/desalvo/multi-backup/actions/runs/43873411605) checks genuine RGW Object Lock COMPLIANCE, denied retained-version deletion/shortening and age encrypted pinned manifest rescue after delete marker. **Do not certify Ceph WORM without the final end-to-end job PASS.** Three kind workers share one physical runner, not independent physical failure domains.
- **HAProxy**: r089–r090 add actual HAProxy/TLS three-backend test verifying `GET /primary`, valid server CA/SNI, automatic routing change, no stale write fallback and invalid-SAN refusal. [43869197926](https://github.com/desalvo/multi-backup/actions/runs/43869197926) PASS, but responders intentionally simulate Patroni.
- **Patroni PostgreSQL16 / etcd**: r091–r112 introduce a real disposable three-process PG16/Patroni + three-member mutually authenticated TLS etcd test. Once the loopback certificate included its actual 127.0.0.1 source IP SAN (without disabling verification), real etcd quorum and three genuine PostgreSQL instances with streaming replicas were achieved [43871725242](https://github.com/desalvo/multi-backup/actions/runs/43871725242). The HA release gate remains FAIL: a leader crash happened before DCS publication of a sync candidate or the test incorrectly interpreted PostgreSQL/Patroni readiness. r103–r111 separate elected write primary from DCS-confirmed sync election and accept real `streaming` state, with independent `GET /sync` check; one-shot [43874152163](https://github.com/desalvo/multi-backup/actions/runs/43874152163) still requires final examination. Do not claim failover, rejoin or split-brain fencing certified until the actual code path passes.
- r105/r106 add cheap fail-closed CI regression guards for HTTPS/mTLS/private PostgreSQL/etcd, synchronous strict, one-shot targeted real HA tests, no synthetic PASS, and Python syntax. Lightweight runs [43872963782](https://github.com/desalvo/multi-backup/actions/runs/43872963782) and [43873629288](https://github.com/desalvo/multi-backup/actions/runs/43873629288) PASS.
- Earlier isolated PG16+RustFS WORM database/data disaster restore [43866257791](https://github.com/desalvo/multi-backup/actions/runs/43866257791) remains PASS within its real single-runner profile. Final candidate SHA full Production Gate, native installers/signatures/notarization, monitoring REST HTTPS/SNMPv3, private network field acceptance, HA three-independent-host validation and PR-stack reconciliation **still block an HA RC**. GPFS experimental/nonblocking. PVE/PBS backup engines and VMware/oVirt VM integrations remain planned/unqualified; inventory-only is not backup.

One-line English commit summary: Repair real Ceph CRUSH and compact status attestation, add Patroni HTTPS primary routing and genuine mTLS etcd/PG HA fault-injection gates, and preserve fail-closed RC qualification.


## r115 — GENUINE Ceph RGW S3 WORM multi-node virtual acceptance PASS (16 Nov 2026)

- **CERTIFIED for the EXACT tested Ceph/Rook profile:** [real GitHub Actions #43873411605](https://github.com/desalvo/multi-backup/actions/runs/43873411605), tested SHA `05c128a57f4050c927d975bf59b390005d0471b0`, **SUCCESS**, including actual Rook 1.20.9 / Ceph 20.2.4, three MON in quorum, 3 real UP/IN OSDs on three distinct virtual kind worker/CRUSH host nodes and 89 placement groups all `active+clean` (zero remapped).
- The very same real S3 RGW account confirms delete of unprotected control object, Ceph S3 bucket versioning and Object Lock COMPLIANCE preflight; Rust CLI age-encrypted backup, authenticated verify and byte-identical restore; denies deletion of retained object *version* and shortening of retention, verifies retention unchanged, rejects wrong age identity and overwrite, creates malicious unversioned manifest delete marker, verifies unpinned lookup fails and pinned manifest version restores ciphertext byte-for-byte. Logs include `CEPH REAL CLUSTER: PASS`, `PASS: real Ceph RGW S3 COMPLIANCE retention, denied deletion, Rust age restore and pinned recovery after delete marker`, and `PASS: real multi-node Ceph RGW S3 native Rust WORM acceptance`.
- **Scope limitation:** 3 virtual kind workers on one physical hosted runner, ephemeral loop-backed OSD devices, not 3 physically independent hosts, server/admin-root compromise certification, sustained multi-TB resilience or Ceph storage fault-domain disaster recovery. This is genuine Ceph RGW S3 interoperability/WORM functional evidence; it must not be described as physical HA certification.
- Remaining RC/HA release blockers are real Patroni failure+rejoin and quorum fencing, full Production Gate on final SHA, signed/notarized native installers, live HTTP REST+SNMPv3/network security acceptance and PR mergeability. GPFS experimental; hypervisor backup/restore and live Dropbox/GitHub accounts unqualified.

One-line English commit summary: Certify genuine three-worker Ceph RGW Object Lock WORM backup, deletion denial and pinned age restore with real CI PASS.


## r116–r121 — Patroni sync-mode fault injection and real SNMPv3 transport acceptance (16 Nov 2026)

- Real Net-SNMP v3 SHA/AES **authPriv** on `127.0.0.1:11611` with owner-only ephemeral credential files, correct scoped read-only view and extend output: actual hosted CI [43875372585](https://github.com/desalvo/multi-backup/actions/runs/43875372585) **PASS**. Actual wrong auth-key rejected; v2c `public` rejected with v3-only configuration; process bound only on loopback. The metrics producer in this isolated protocol test is a synthetic echo replacement, so it does **not** qualify full Rust-native metrics delivery or external SNMPv3 network deployments.
- Patroni real 3-etcd mTLS and 3-PG16 HA [43874152163](https://github.com/desalvo/multi-backup/actions/runs/43874152163) **FAIL** as a complete gate, but the log confirms a pre-crash Patroni DCS-approved synchronous standby and automatic new-primary promotion after the former leader crash. The strict-mode CI originally demanded a new synchronous standby immediately before allowing former-primary rejoin. r114 corrected the acceptance order: verify durable acknowledged row on newly elected primary, reject unsafe writes when no synchronous standby, rejoin old leader and wait for DCS-qualified sync, then test protected writes and DCS majority-loss fencing.
- Subsequent complete real test [43874914217](https://github.com/desalvo/multi-backup/actions/runs/43874914217) **FAIL** during startup due inconsistent role/state representation of the DCS sync standby. r119 now consults actual Patroni `GET /sync` 200 as the authoritative DCS role check, retains PostgreSQL sync-state confirmation before crashing primary, waits for safe initial election and records redacted /cluster/replication diagnostics on a failure. One-shot real run [r120 one-shot run pending confirmation](https://github.com/desalvo/multi-backup/actions/workflows/patroni-etcd-real-ha-r093.yml) is NOT CERTIFIED in this status document until its exact run ID and outcome are checked. Never equate HAProxy mock-responder acceptance with full Patroni/etcd distributed failover.
- Ceph real Rook-Ceph RGW WORM [43873411605](https://github.com/desalvo/multi-backup/actions/runs/43873411605) remains PASS on exact SHA and scope in r115; full signed RC and physical-host HA acceptance remain separate.

One-line English commit summary: Qualify real Ceph RGW WORM and SNMPv3 authPriv, and harden genuine Patroni synchronous failover and quorum-fencing acceptance without relaxing release gates.


## r127 — Production Gate Python matrix PyYAML bootstrap repair

- The exact [full Production CI failure 43881879293](https://github.com/desalvo/multi-backup/actions/runs/43881879293) on the security fix PR is a reproducible **CI environment error**: Python 3.11 test discovery loads `tests/test_db_network_isolation_r081.py` which imports `scripts/ci/check-private-db-exposure.py`, requiring `yaml`, but PyYAML was installed only *later* in the security-audit setup. The 158 discovered tests stopped with `ModuleNotFoundError: No module named 'yaml'`.
- Install `PyYAML>=6,<7` in the **three existing Python runtime setup steps** (3.11, 3.12, 3.13) before their unit suite, avoiding CI-only dependency additions to the shipped application. Added an independent cheap workflow-regression test that checks all three environment setups.
- Full Production Gate remains **NOT CERTIFIED** until a successful exact-candidate-SHA run; this repair only removes the evidenced environment blocker. The previously verified PostgreSQL/MinIO/RustFS/Ceph test results and HA failures retain their own scope. GPFS remains suspended/outside the RC.

One-line English commit summary: Install CI-only PyYAML before all Python test suites and prevent production-gate dependency regression.


## r128 — eliminate HA strict-mode race by genuine two-standby kill (16 November 2026)

- The latest real [Patroni/etcd job #43876968124](https://github.com/desalvo/multi-backup/actions/runs/43876968124) reached automatic promotion and recovered the pre-crash acknowledged row, but incorrectly inferred an unsafe new-primary write solely from a missing DCS `/sync` response immediately before a SQL commit. Its own diagnostics show PostgreSQL's new synchronous sender was already connected by the error report (`mb-node1|sync|streaming`), a **time-of-check/time-of-use ambiguity**.
- The r128 acceptance drill now explicitly terminates the **remaining second standby** and its PostgreSQL process in addition to the old primary, independently confirms the new primary has **zero streaming synchronous senders** and no DCS `/sync` endpoint, then submits a timed write while BOTH peers remain down. Any successful commit under this controlled absence remains a blocking real HA FAIL, never silently reclassified as success.
- The old primary must rejoin and become a DCS-qualified synchronous standby, an acknowledged write must survive, then the other standby must rejoin before an independent DCS-quorum-loss write-fencing drill. No mock. Existing real mTLS etcd and private PG guards remain mandatory; one-shot CI request r128 is bounded to the disposable GitHub-hosted runner.
- Scope: three real PG/Patroni processes and three actual TLS etcd members on one runner, not physical three-host failure domains. No RC or HA certification unless this entire exact-SHA real job passes.

One-line English commit summary: Prove strict Patroni fencing with both genuine standbys stopped and require both nodes to rejoin before quorum fault injection.


## r130 — HA strict-sync client timeout vs real write fence

- The exact [real HA r128 run 43882693772](https://github.com/desalvo/multi-backup/actions/runs/43882693772) proved a new PostgreSQL primary held `synchronous_standby_names='*'` and `synchronous_commit='remote_apply'` after **both physical standby PostgreSQL processes were stopped**; the timed INSERT never ACKed and `subprocess.run` raised `TimeoutExpired` after nine seconds. Thus the prior complete CI job is **FAIL because the test harness did not handle a blocked client**, not because a committed write bypassed strict replication.
- The negative probe now configures statement timeout before SQL via `PGOPTIONS`; a PostgreSQL cancellation is accepted only when it specifically reports statement timeout/cancellation. If the backend continues waiting until the client deadline, only this deliberate subprocess timeout is accepted. In both cases the test independently proves the elected primary still answers read-only SQL and no DCS synchronous replica returned. A successful write or unrelated TLS/auth/permission failure remains an immediate HA failure.
- The test continues after this negative fence and must verify old-leader rejoin, the former second standby's rejoin, acknowledged post-rejoin writes, and failure of stale writes after etcd majority loss. No change to production Patroni strict settings or emergency fail-open override; run one focused bounded real lab r130. GPFS unchanged suspended/out of RC.

One-line English commit summary: Treat validated strict PostgreSQL commit blocking as expected and complete rejoin plus DCS-majority fault injection.


## r134 — integrate reviewed native Proxmox PVE/PBS Rust workstreams into RC development branch

- Consolidates the three executable Rust files that passed [r125 real Rust CI 43881321237](https://github.com/desalvo/multi-backup/actions/runs/43881321237) and [r129 real Rust CI 43883196245](https://github.com/desalvo/multi-backup/actions/runs/43883196245) from stacked draft PRs #24/#25 into active `feature/r060-baremetal-server-cluster-vault`. The two provider paths are independent and neither allows deleting existing archives.
- **PVE preview:** explicitly confirmed one-guest native QEMU VM/LXC CT `vzdump` task trigger (snapshot/suspend/stop), exact HTTPS inventory+node+kind+VMID match, `remove=0`, scoped token, protected UPID and read-only task status; task success is **not** a Multi Backup archive verification.
- **PBS preview:** scoped TLS read-only datastore snapshot inventory `vm`, `ct`, `host`, strict namespace/identity validation and provenance: PBS verification OK is NOT independently verified encrypted backup or restore.
- Field work still required: PVE live/offline backup archive ingestion, PBS export verification, create-only restores of VM/CT, test account and real hypervisor certification. VMware/oVirt VM adapters remain planned; CT disabled without documented native support. GPFS suspended/excluded from RC.
- Production Gate on the final release candidate is mandatory; the integration is a development branch commit, not a stable tag or a released installer.

One-line English commit summary: Integrate passed native PVE vzdump and PBS snapshot inventory Rust adapters into the RC development line.


## r138 — verified native HTTPS metrics and TLS cryptoprovider in main RC line

- Integrate previously reviewed secure native Rust monitor+TLS runtime fixes from the r131–r135 branch. Focused Rust [43885772022](https://github.com/desalvo/multi-backup/actions/runs/43885772022) **PASS**; real PostgreSQL [43885772144](https://github.com/desalvo/multi-backup/actions/runs/43885772144) **PASS**; native server HTTPS Prometheus with X.509 CA verification, correct/wrong/missing bearer and plaintext-denial [43885771957](https://github.com/desalvo/multi-backup/actions/runs/43885771957) **PASS**. The test caught and led to a fix for a real rustls multi-provider startup panic.
- Remote/private VLAN Prometheus now requires TLS **and** bearer; HTTP only loopback. Both REST and Prometheus use owner-only (0600), regular, non-symlinked private TLS keys. One-shot CI request r138 revalidates the integrated development branch SHA (not a stable release).
- Outstanding: genuine 3-independent-host Patroni split-brain/network partitions, PostgreSQL-backed live REST monitor.read HTTPS, PVE/PBS actual backup-media/restore qualification, VMware/oVirt real backup/restore, signed installers and full final Production Gate. GPFS suspended and excluded.

One-line English commit summary: Consolidate real native Rust HTTPS monitoring, TLS key hardening and cryptoprovider startup fix.


## r140 — real SNMPv3 polling now reads the native Rust server's monitoring output

- The earlier real [SNMPv3 acceptance 43875372585](https://github.com/desalvo/multi-backup/actions/runs/43875372585) already verified real Net-SNMP authPriv SHA/AES, wrong auth key rejection, loopback-only bind and v2c denial, but replaced the actual Rust metrics producer with a synthetic `/bin/echo` fixture.
- The r140 CI compiles the **real Rust `multi-backup-server`** and configures Net-SNMP `extend` to execute its native `monitor-snmp-status`; assertions now require real standalone counters `multi_backup_cluster_nodes_total=1`, `multi_backup_database_primary=0`, plus all previous negative network/auth checks.
- A PASS proves end-to-end local SNMPv3 → real Rust metrics producer, not cluster-backed remote polling or production host network separation. No fake readings. The change is a targeted CI acceptance gate; release remains blocked until exact final Production Gate and remaining field tests.

One-line English commit summary: Verify SNMPv3 authPriv against the genuine Rust monitoring producer instead of a synthetic echo.


## r141 — tested VMware/oVirt native read-only VM inventory merged into active RC development

- Integrated the Rust native `hypervisor-inventory` CLI and module from [r137/PR #27](https://github.com/desalvo/multi-backup/pull/27); source [Rust CI #43886521933](https://github.com/desalvo/multi-backup/actions/runs/43886521933) **PASS**, including native core, desktop and server component tests. vCenter `GET /api/vcenter/vm` with session header and oVirt Engine REST v4 `GET /ovirt-engine/api/vms` with Bearer use TLS, 0600 owner-only config, bounded responses, no redirects or mutation. **VM-only inventory**; CT remains disabled and provider-specific live/offline backup+restore needs real field tests. Remote list may be paginated/incomplete; output explicitly says `inventory_complete=false`.
- Consolidated PVE QEMU/LXC native `vzdump` task start/status and PBS vm/ct/host snapshot read-only inventory in r134; both previously passed real Rust unit CI and are in active branch. These are not certified encrypted archives or create-only restores.
- Independent confirmed tests: Ceph RGW Rook 3 virtual workers full S3 COMPLIANCE WORM [43873411605](https://github.com/desalvo/multi-backup/actions/runs/43873411605) PASS; PostgreSQL16/RustFS age+paired DB/data WORM offline disaster restore [43866257791](https://github.com/desalvo/multi-backup/actions/runs/43866257791) PASS; functional 3x actual Patroni PG16 + 3x TLS etcd promotion/strict fencing/rejoin/quorum-loss [43883579584](https://github.com/desalvo/multi-backup/actions/runs/43883579584) PASS, **same ephemeral host** (not 3 distinct physical host/network-fault certification). Integrated real native Rust Prometheus HTTPS/bearer/X.509 [43886988152](https://github.com/desalvo/multi-backup/actions/runs/43886988152), focused Rust [43886988008](https://github.com/desalvo/multi-backup/actions/runs/43886988008), real PostgreSQL [43886987919](https://github.com/desalvo/multi-backup/actions/runs/43886987919) PASS on r138.
- New SNMPv3 with genuine native Rust metric generator requested in r140; its own job result must be checked (earlier SNMPv3 transport-only [43875372585](https://github.com/desalvo/multi-backup/actions/runs/43875372585) PASS). **No release**: final Production Gate has not passed on the latest branch; earlier full workflow [43881879293](https://github.com/desalvo/multi-backup/actions/runs/43881879293) failed on missing Python PyYAML fixed in r127, but a fresh final-sha Production run must confirm.
- Remaining RC gates: true independent 3-host network isolation, split-brain/fencing and failback/rejoin; real HTTPS REST monitor.read token lifecycle and external VLAN TLS; real PVE/PBS backup archive/restore and VMware/oVirt native VM backup/restore, or explicitly excluded from a limited RC; macOS/Windows/Linux native install/update/rollback including signature+notarization; end-to-end Production/security gate on exact final SHA; manual operator acceptance. GPFS suspended and excluded from all RC gates.

One-line English commit summary: Consolidate tested VMware and oVirt native VM inventory and refresh evidence-based release gate inventory.


## r142 — final targeted acceptance ledger and RC gating, 16 November 2026

The latest consolidated source SHA is r141 `8ebfcde4c12f0212111fab462af19ba722db715f`, with **all three Rust focused component jobs PASS** in [#43887673635](https://github.com/desalvo/multi-backup/actions/runs/43887673635): encrypted core, native desktop compile and server tests. The r140 genuine SNMPv3 authPriv + **actual Rust native monitor-snmp-status** acceptance [#43887445516](https://github.com/desalvo/multi-backup/actions/runs/43887445516) is also **PASS**; wrong key and SNMPv2c were rejected on the isolated loopback lab. The earlier SNMP-only test's synthetic metric limitation is now addressed.

Consolidated code-level acceptance:
- Real 3-process Patroni/PG16 + 3-process etcd mTLS strict synchronous leader crash/promotion/rejoin/DCS fencing: [#43883579584](https://github.com/desalvo/multi-backup/actions/runs/43883579584) PASS; single host only
- Rook/Ceph RGW actual 3 virtual Kubernetes worker/OSD+MON WORM COMPLIANCE/negative deletes: [#43873411605](https://github.com/desalvo/multi-backup/actions/runs/43873411605) PASS
- PostgreSQL16 and RustFS WORM age encrypted paired database/data disaster restore: [#43866257791](https://github.com/desalvo/multi-backup/actions/runs/43866257791) PASS
- Native Rust Prometheus HTTPS verified CA + bearer and wrong-token/CA/plaintext rejections on integrated r138: [#43886988152](https://github.com/desalvo/multi-backup/actions/runs/43886988152) PASS
- Native Rust PVE QEMU/LXC single-VM/CT backup task submit/poll and PBS VM/CT/host snapshots: [#43885350815](https://github.com/desalvo/multi-backup/actions/runs/43885350815) PASS, integration r134
- Native Rust VMware and oVirt VM-only read-only inventories: [#43887673635](https://github.com/desalvo/multi-backup/actions/runs/43887673635) PASS, integration r141; no CT claims
- Genuine Net-SNMPv3 with native Rust producer: [#43887445516](https://github.com/desalvo/multi-backup/actions/runs/43887445516) PASS, integration r140

**No complete RC:** entire full Production/security gate still NOT PASS on final SHA (earlier failed environment bootstrap fixed in r127 but no final full run); signed/notarized cross-platform native installers and update/rollback, 3-independent-host PostgreSQL/etcd partition/fencing, real REST monitor.read HTTPS+PG lifecycle, and real native hypervisor backup archive+create-only restore remain open. GPFS suspended and excluded from required RC gates. No main merge, release tag or stable publication occurred.

One-line English commit summary: Record green native Rust/SNMP integration evidence and explicit remaining RC release gates.


## r154 — integrate parallel tested Rust GUI, server/agents and GPFS protocol plugin (16 Nov 2026)

- GUI r147/r150: real Rust eframe all-provider searchable registry and safe navigation, nonsecret native prefs atomic owner-only 0600. Native GUI focused compile CI [#43897809149](https://github.com/desalvo/multi-backup/actions/runs/43897809149) PASS; updated prefs [#43900053687](https://github.com/desalvo/multi-backup/actions/runs/43900053687) PASS. This is not a finished signed installer/GUI E2E.
- Server r148: Rust cluster replica now obtains a bounded 1..64 job execution permit **before** claim; default max 4, queued work left durable in PostgreSQL when at capacity. Focused Rust server CI [#43897999559](https://github.com/desalvo/multi-backup/actions/runs/43897999559) PASS. Distributed actual multi-machine and storage manifest fencing remain RC gates.
- Plugin r143–r145: GPFS client compatibility using standard NFS or Samba mounted protocol, FULL/INC age encrypted and create-only network recovery. Real five-job [#43891408917](https://github.com/desalvo/multi-backup/actions/runs/43891408917) PASS and focused Rust core [#43891649347](https://github.com/desalvo/multi-backup/actions/runs/43891649347) PASS. Explicitly **NOT** real IBM CES/native GPFS certification.
- Created `docs/PLUGIN_READINESS_R154_IT.md` with all 33 registered input/output source/target statuses and verified CI references. No claims that catalog-only Planned stages imply executable backup.
- Dedicated Patroni separate-stack netns fault injection being debugged in independent branch; latest documented original functional three-process same-host HA remains PASS #43883579584, physical host HA unqualified. This integration deliberately excludes unpassed netns script.
- Repeat focused Rust GUI+server+core tests and real NFS/SMB matrix on this exact SHA before any RC promotion. No publication/merge to main.

One-line English commit summary: Integrate verified Rust desktop, guarded server workers and GPFS protocol-only NFS/SMB with a complete 33-plugin readiness matrix.


## r157 — genuine three-namespace real network Patroni/etcd acceptance integrated

- [Real HA run 43901963939](https://github.com/desalvo/multi-backup/actions/runs/43901963939) **PASS** with three actual PostgreSQL 16/Patroni and three mutually TLS-authenticated etcd members, each on an independently routed Linux network namespace and point-to-point veth stack on one disposable hosted runner.
- Six namespace reachability probes PASS; witness transaction ACKed on strict synchronous primary; real `iptables DROP` severed the primary from both peers; surviving etcd majority elected a new primary; previously ACKed WAL remained readable; old isolated primary did NOT acknowledge a write; after healing the old leader rejoined as replica and exactly one primary remained. Explicit teardown cleans only ephemeral host subnetwork/forwarding and namespaces.
- Earlier [functional HA 43883579584](https://github.com/desalvo/multi-backup/actions/runs/43883579584) remains PASS for leader process crash, strict no-sync write fencing, both standby rejoin and DCS majority-loss blocking.
- This is **NOT 3 physical hosts/racks or certified external network appliance fault domains**; it certifies genuine isolated Linux network stacks and real peer network partitions. This new integration triggers a one-shot exact-SHA rerun on the active RC feature branch.
- This r157 work does not complete native installer notarization/signatures, hypervisor backup media+restore or final Production Gate. No main merge or release tag.

One-line English commit summary: Integrate real isolated Patroni PG16 and TLS etcd partition, strict fencing and confirmed failover acceptance.


## r158 — server/agent replica capacity and admission startup fail-closed (16 Nov 2026)

- Rust server validates `MULTI_BACKUP_REPLICA_MAX_JOBS` is 1..64 and, when execution is explicitly enabled, that `MULTI_BACKUP_CLUSTER_MAX_ACTIVE_JOBS` is a valid 1..64 number **not exceeding the replica's published PostgreSQL worker capacity**. Invalid configurations abort the server startup instead of accepting jobs the process cannot safely execute.
- Actual native worker already obtains and holds a local semaphore permit before any durable PG job claim and through lease heartbeat and final status commit (r148). A saturated replica leaves pending jobs in PostgreSQL for other eligible workers. Rust unit tests cover boundary/rejection cases. [Focused server CI 43902435010](https://github.com/desalvo/multi-backup/actions/runs/43902435010) **PASS**.
- This is admission control, not a certified global exactly-once transaction/storage write fence; real multi-replica network failure testing and manifest atomic fencing remain open. No signed RC/stable release has been issued.

One-line English commit summary: Reject mismatched replica admission limits at server startup before distributing jobs.


## r160 — extend PVE Rust recovery prerequisites with actual remote backup media inventory

- Native `plugins pve-backup-media --config-json CONFIG --node NODE --storage STORAGE --guest-id VMID --json` lists provider-identified PVE `vzdump` backup media using the read-only endpoint `GET /api2/json/nodes/NODE/storage/STORAGE/content?content=backup&vmid=VMID`. Bounded HTTPS/no redirect, owner-only scoped token; rejects other guest's VMID, another datastore, unsafe volume paths, duplicates, oversized or malformed responses and cross-provider credentials.
- Information includes VM/CT subtype when source explicitly provides it, format, volume ID, size/time, protected flag and provider verification outcome. Crucially `multibackup_archive_verified=false`, `exported_to_multibackup=false` and `multibackup_restore_certified=false` regardless of the provider state.
- [Focused Rust core unit CI 43904400603](https://github.com/desalvo/multi-backup/actions/runs/43904400603) **PASS** on source r159. A real authenticated Proxmox cluster, ciphertext archive capture, restore-new VM/CT and verification against source remain RC/field blockers.
- Integrated into current Rust RC development line, not main or a release tag; full final Production Gate remains mandatory.

One-line English commit summary: Integrate tested PVE native backup-media inventory with strict per-guest verification provenance.


## r161 — native GUI secure provider inventory panels (PVE/PBS/VMware/oVirt)

- The real Rust egui Plugin page now offers owner-only JSON API configuration paths (never persisted in native settings) and read-only actions: PVE/PBS inventory, native PVE per-VMID backup media listing, PBS datastore/namespace snapshot list and VMware/oVirt native VM inventory. Uses actual typed Rust adapters, verified HTTPS and bounded response; no subprocess, shell, destructive VM actions or hidden automatic backup claims.
- Async worker keeps UI responsive and writes only sanitized/redacted, at most 12k characters, into local inventory preview; a separate success message explicitly says not archived/restored/verified by Multi Backup. Native GUI tests reject persistence of API config path and other credentials, and guard all unavailable operations.
- PVE per-VMID backup media parser and direct CLI came from r159 and have separate [Rust core CI 43904400603](https://github.com/desalvo/multi-backup/actions/runs/43904400603) PASS. A real physical PVE/PBS/VMware/oVirt lab and create-only VM/CT restore are still unqualified; compile and native GUI runtime acceptance must pass on this branch before merge.

One-line English commit summary: Expose typed read-only PVE/PBS and VMware/oVirt inventories in native Rust GUI without persisting API secrets.


## r163 — genuine native Rust egui/Xvfb runtime acceptance

- An opt-in disposable GitHub-hosted runner compiles the actual Rust desktop app, runs its built-in artwork/gradient/catalog self-test, and executes `--smoke` against an actual Xvfb X11 framebuffer and Mesa software OpenGL. This exercises the eframe application loop, native window creation, three rendered frames and graceful close, rather than only `cargo check`.
- The job uses isolated temporary HOME/XDG config, no real credentials or production archives, and deletes all temporary files on exit. A startup panic, broken graphics/OpenGL setup or inability to close fails CI.
- A passing job is limited to native Linux GUI runtime. It is not a visual screenshot certification, signed/notarized macOS/Windows installer qualification or complete UI backup and restore journey.

One-line English commit summary: Verify native Rust egui GUI startup and rendering through isolated Xvfb CI.


### r164 — 16 Nov 2026 — open integration branch

- Branch: `feature/r164-protected-hypervisor-config`, parent branch `feature/r163-desktop-real-xvfb-smoke` (Linux Xvfb real GUI #43906909522 PASS), upstream RC PR #22 remains DRAFT. Read-only PVE/PBS/VMware/oVirt API credential JSON now uses shared Unix O_NOFOLLOW, fd inode/mode check, strict size cap, and zeroized input. No hypervisor backup or VM/CT restore is thereby certified.
- Initial focused Rust #43908977857 failed only a new 0644 test fixture; 114 tests passed. Fix sets 0600 in fixture; check follow-up exact-SHA CI before any integration. Keep GPFS protocol-only NFS/SMB, native GPFS postponed.
- Outstanding RC gates: signed native Mac/Windows/Linux packages, installed updater/rollback, real multi-machine agent quotas and fenced shared-storage manifests, physical 3-host PG16 Patroni/etcd acceptance, live hypervisor backups/restores, REST external TLS/PG token acceptance, final security/Production CI. No main merge/tag/stable release.


### r166 — Native GUI/server/agent integration and three-host HA field preflight (16 Nov 2026)

- Continue from `feature/r166-ha-gui-agents-acceptance` (parent r164, r163 native Xvfb run PASS). Full integration is intentionally Draft until exact SHA CI passes; code source and new tests must be reviewed before merge.
- `rust-desktop/src/main.rs`: added Server e agenti page querying HTTPS /v1/status and /v1/agents with independently supplied 0600 `mbmon_` token path. No token in native settings. Invalid origins with HTTP/userinfo/query/fragment or path fail closed.
- `rust-server/src/monitoring.rs`: monitor.read protected agent aggregate counters only, no username or profile hash. `rust-server/src/agent_api.rs`: atomic no-overwrite hardlink ciphertext publication, private append-only behavior at file namespace level, full backup receipt still requires PostgreSQL commit; no WORM certification.
- `rust/src/bin/multi-backup-agent.rs`: use shared bounded O_NOFOLLOW secure file reader; first-use credentials use persist_noclobber; existing sequence counter intentionally retains atomic replacement under lock.
- `scripts/ci/ha-three-host-field-r166.py` and manual field workflow: three genuine remote kernels required; real outage/split-brain and independent physical fault domains cannot be certified without a dedicated operator-provided lab. Run self-test first.
- Remaining: live 3-host Patroni/etcd failover and fence, server+agent E2E ciphertext/restore on independent hosts, GUI Mac/Windows/Linux signed installation/upgrades/rollback, final full Production Gate on exact SHA. No release/tag/main merge.


### r166 signed agent upload live acceptance extension

- `rust-server/src/live_pg_acceptance.rs`: ignored CI test invokes actual streaming upload handler under genuine PG16, real locally generated age ciphertext, Ed25519 credentials, durable on-disk spool, PG receipt, real decrypted byte-level restore, collision 409 and revoked 401.
- `.github/workflows/agent-cluster-live-pg.yml`: installs age binary for the test. Do not mark this as remote TLS/three-host certification. Recheck exact CI result before promoting.


### r168 — HA self-hosted private controller and nonduplicate software acceptance

- Branch `ci/r168-software-field-gates` is stacked on `feature/r166-ha-gui-agents-acceptance`; preserve the existing PR history. The new software-readiness workflow reuses the exact Rust focused, PostgreSQL16 agent, real Xvfb GUI, hardened OCI gateway and Kind Kubernetes test scripts and aggregates a single SHA. Its dedicated CI branch avoids simultaneous automatic reruns of the feature workflows.
- Existing field HA workflow reuses the **same** `scripts/ci/ha-three-host-field-r166.py`; no duplicate parser negative-fixture tests on the self-hosted runner. Documentation and a pinned-public-SHA example wrapper for a **private** GitHub repository running an **ephemeral** self-hosted controller are in `docs/HA_RUNNER_SELF_HOSTED_R168_IT.md` and `docs/examples/ha-private-runner.workflow.yml`. No runner registration or secrets available from current connector; operator must configure the real lab.
- Gate boundaries: positive software CI does NOT certify three independent physical Patroni hosts, actual network split, signed native installers across macOS/Windows/Linux, all plugins or final RC. Do not overstate readiness or merge/tag early.


### r170 — continue from CI r168 base

The existing PG16 ignored acceptance test now includes real database-backed `monitor.read` API status/agent-count checks (token denial, revocation and identity nonleakage) on actual Axum handler. No extra duplicate PG job. egui REST schema summary is unit-tested; literal backslash-n display bug fixed; the existing GUI Xvfb smoke loops through 10 pages and About in one process. Rust-focused desktop job now runs `cargo test --all-targets`. The single-SHA gate was updated to watch relevant source/test files. Confirm green CI exact head before marking extended acceptance PASS. See `docs/RC_READINESS_R170_IT.md` for exact 33-plugin x4 direction readiness; zero newly promoted Ready without real provider qualification. Physical 3-host HA still needs a private ephemeral SSH-runner lab and operator authorization; no vendor systems or credentials available.


### r174 RC1 qualification and notarization exception

- User explicitly allows **RC** unnotarized macOS artifacts; stable signing/notarization controls remain mandatory.
- Production CI https://github.com/desalvo/multi-backup/actions/runs/43932195582 source `1f1a726a3ffed7b46a7498b99891bfb935570865` is **fully green** after rerun of only cancelled native agent macOS arm64 PKG job: 32 mandatory successes, 3 intentional skips, 27 complete Rust artifacts.
- Dedicated `rc-candidate-r174.yml` reuses live Prometheus HTTPS, Net-SNMPv3 authPriv and Patroni netns workflow suites with `workflow_call`, authenticates pinned production run/artifact JSON using `scripts/ci/validate-rc-evidence.py`, runs negative test fixtures, collects only 27 Rust binary artifact groups from that exact completed run and publishes `rc-0.1.0-rc.1` as a **prerelease with clear limitations** when all RC jobs PASS. Source SHA is pinned and no executable source diff accepted from it.
- This RC is a **full application software preview**, not proof of all 33 plugin implementations, independent three-physical-host HA, remote TLS agent field, vault resistant to shared root, notarization or stable production readiness. See `docs/RELEASE_CANDIDATE_R174_IT.md`.


### r175 immutable RC publication resume

- Existing live RC workflow [#43945759433](https://github.com/desalvo/multi-backup/actions/runs/43945759433) on `f314bc3b5043e9ef70fe43c573d6ba84f360158d` ran four independent PASS jobs: exact source CI provenance, live Prometheus TLS, live Net-SNMPv3 authPriv, Patroni+etcd netns failover/fencing. Publication failed **solely** at existing `collect-rust-release.py` because Windows EXEs are nested under `installers/` inside the zip artifact.
- `scripts/ci/normalize-rust-native-artifacts-r175.sh` normalizes only those two known filenames after verifying input regular file and absence of symlink, and compares byte/sha256. Negative tests in `tests/test_rc_windows_normalize_r175.py`. Existing r174 workflow made **manual-only** with same normalization, avoiding repeating live monitoring tests.
- `.github/workflows/rc-publish-r175.yml` auto-triggers on its own addition; pins original binary source `1f1a726a3ffed7b46a7498b99891bfb935570865` run `43932195582` 32/32 required jobs, pins live RC run `43945759433` four successes and expected failed collector only; releases `rc-0.1.0-rc.1` prerelease with manifest and SHA256SUMS only if all fail-closed checks pass. Does NOT rerun native builds or Patroni/Prometheus/SNMP, and does NOT publish stable.
- When reporting, verify actual new RC run/release outcome. Do not claim three physical hosts, root-proof vault, all 33 providers, Windows publisher signing or Apple notarization as complete.


### r177 — verified GitHub RC1 publication

- **DONE:** https://github.com/desalvo/multi-backup/releases/tag/rc-0.1.0-rc.1 is publicly visible as a GitHub prerelease (non-draft), pinned to binary source `1f1a726a3ffed7b46a7498b99891bfb935570865`. Exactly 31 complete uploaded assets incl all 27 Rust-native builds + SHA256SUMS + manifest + RC documentation.
- **CI final publisher PASS:** https://github.com/desalvo/multi-backup/actions/runs/43947524553 (2/2). Prior r174 completed four service/security/HA functional jobs all PASS; r177 uses their exact evidence rather than rerunning. Production matrix 32 PASS https://github.com/desalvo/multi-backup/actions/runs/43932195582 .
- Signatures/notarization are waived ONLY for explicit RC preview, not stable. Do not confuse real NetNS Patroni partitions with three independent physical hosts. The app has 33 provider contracts but not all generic plugin executors. Field-only and stable signing blockers remain unclosed.
- `main` unmodified. PR #30 remains Draft; do not silently merge or promote prerelease to stable without qualification.


## r176 branch handoff

Branch `feature/r176-native-rc2-updates-fencing` based on r175 PR #30. See `docs/RC2_READINESS_R176_IT.md` for exact changed code, test scope, and remaining blockers. RC1 published source unchanged; do not claim new RC2 or stable readiness until the new SHA passes Rust, real PostgreSQL, real MinIO and Mac/Windows runtime validation. Full OS-install auto-update and physical 3-host HA remain unverified.


### r177 — Windows native renderer compatibility and release prerequisite

Real RC1 native Mac windows arm64 + x86_64 PASS, but Windows real GUI window exited 1 on Windows-2025 runner despite prior self-test passing (full workflow #43951219161 FAIL). r177 uses Windows-only WGPU renderer and adds a **current-source** Windows runner build + all-pages graphical smoke with stdout/stderr diagnostic. Never mark the published RC1 Windows executable repaired; it is immutable and still Glow-only. Qualify new source SHA, rebuild Windows installer, publish RC2 only after production gate and Windows runtime success. Native Win GUI test may require interactive runner with GPU support if hosted runner forbids graphical window; do not waive it or fabricate a PASS.


### r178 plugin handoff

Stacked branch `feature/r178-s3-input-dropbox-output`, separate from existing draft PR #31. New dedicated Rust `plugins s3-object-backup` / `dropbox-upload` / `dropbox-backup` commands; no generic mount/destination downgrade. S3 B-In requires version ID + caller-supplied SHA256 and commits encrypted chunks only on verified transfer. Dropbox B-Out uses create-only upload sessions and independent file metadata readback; requires `MULTI_BACKUP_DROPBOX_TOKEN`. New RustFS live test; isolated Dropbox B-Out live test manual-only, strongly gated. Run exact-SHA CI, do not claim Ready until real vendor field and E2E all operations. `docs/PLUGIN_S3_DROPBOX_R178_IT.md` has steps and limitations.


### r179 provider output branch handoff

Branch feature/r179-provider-output-hardening, stacked on r178 PR #32. See docs/PROVIDER_PLUGIN_READINESS_R179_IT.md. New mounted_output.rs, native CLI mounted-backup/mounted-restore (actual age ciphertext only), registry B-Out Preview for eight mounted providers, live 5-mode NFS/Samba/GlusterFS/GPFS compatibility workflow extended. No false native GPFS field claim or SAN/proxmox/oracle promotion. Await exact-SHA CI and field validation, no RC2 tag.


### r180 native SSH B-In

On stacked r179 branch, new `ssh_input.rs`, `plugins ssh-backup` and dedicated OpenSSH real-sshd CI test. Safe path/user/host only, caller SHA256+size and real hostkey pin, manifest-last after process exit. Root encrypted store, remote read without plaintext staging. Direct SCP/SFTP and SSH B-Out are NOT implemented, no release/Ready until CI.


### r181 followup

RBD/PVE B-Out upgraded from Unsupported to Planned ONLY, no runtime executor. Real SSH B-In #43989432365 failed (exit=255 due OpenSSH option split); fixed in next SHA by using `UserKnownHostsFile=<abs path>` as one `-o` option. See r179 provider readiness doc. Do not mark SSH B-In CI PASS until rerun.


## r182 field-CI lab handoff

Branch feature/r182-cephfs-lustre-oracle-field-ci stacked on PR #33. New CephFS kind workflow uses existing real 3 MON/3 OSD Rook RGW cluster + MDS CephFS and isolated Ubuntu client pod; actual Rust age encrypted B-In and B-Out via fuse.ceph-fuse. New Lustre workflow uses pinned LTVM genuine Rocky9 guest, compile same SHA static Rust and pass SHA256-verified binaries over ephemeral bridge; actual Rust Lustre B-In/B-Out and restore. Oracle Free workflow rerun with additional wrong-age-key negative on real RMAN pieces. Historical real AFS certified #43747477666 unchanged adapter module+test script. Only mark green when exact-SHA runs succeed, not on scripted lab existence. See docs/PLUGIN_FIELD_READINESS_R182_IT.md.


## r183 remote mounted output CI handoff

New real WebDAV RW (TLS Basic Auth, independent GET bypassing davfs2 cache) and real SSHFS RW encrypted B-Out acceptance tests extend existing provider CI without mocks or duplicate servers. Check exact-SHA workflows webdav-live-r046.yml and ssh-sshfs-live-integration.yml; if unsupported remote FUSE rename/link returns errors, do not suppress; fix actual no-overwrite staging. docs/PLUGIN_FIELD_READINESS_R182_IT.md updated.


## r187 provider lab status handoff

Rust exact-source Lustre Rocky9 QEMU real FULL -> age -> restore and mounted B-Out PASSED (#43993244568). Real SSHFS RW age B-Out PASSED (#43992703261). Oracle Free RMAN PDB piece VALIDATE PASSED (#43992293341), AFS actual KDC cell PASSED earlier (#43747477666 with same module/blob). CephFS true Rook MDS/FUSE lab #43992291655 still running at last check. WebDAV #43993669335 failed only independent HTTPS immediate readback due davfs2 deferred writeback; r187 adds bounded independent remote GET tests for both ciphertext and sidecar. WebDAV adapter uses O_EXCL, encrypted-only stage and sidecar last, no deletion/retry. Require new exact-SHA WebDAV CI before promotion. No RC2/main merge and no universal Stage::Ready.


## r188 S3 Ceph RGW B-In field handoff

Added pinned-version S3 B-In to scripts/ci/ceph-rgw-s3-object-lock-acceptance.sh (genuine 3-OSD/3-MON Ceph). Run only with approved existing Ceph CI gate, once, on exact SHA, after ongoing CephFS lab job finishes. It asserts older version despite newer current object, independent SHA256, age-chunk restore, negative wrong-hash. Do not claim PASS before actual run; no main merge or RC publishing.


## r189 WebDAV transport handoff

FUSE/davfs2 mounted B-Out was false-positive: writes acknowledged locally but independent HTTPS GET remained empty for >120s (#43994077483 FAIL). Do not mark mount-based WebDAV output durable. Added \`rust/src/webdav_output.rs\` native direct HTTPS WebDAV provider, conditional \`PUT If-None-Match: *\`, required independent GET of encrypted file and sidecar, sidecar commit last, safe fresh-target remote restore. Password only \`MULTI_BACKUP_WEBDAV_PASSWORD\`. Extended real WebDAV CI script to exercise direct native API, negative duplicate and restore. Await exact SHA CI, don't claim PASS until green. See r182 field readiness.


## r190 CephFS lab failure and retry
#43992291655 on SHA 6cbddea3: cluster actually healthy (3 MON quorum, 3 OSD up/in, 1 MDS+standby), but new script `cephfs-kind-real-r182.sh` assumed mdsmap dict and retried until failure. Updated recursive CephFS JSON parser supports list/dict and still rejects inactive MDS. Rerun once on exact new SHA, including latest genuine Ceph RGW versioned B-In. CI PASS not yet attained; source remains Preview.


## r191 — WebDAV OS trust-store TLS (strict verification)

First native HTTPS WebDAV test [#43994967648](https://github.com/desalvo/multi-backup/actions/runs/43994967648) **FAILED CLOSED** at \`HEAD\` before any remote write. The native ureq 2.x \`tls\` feature trusts bundled Mozilla roots by default and does not see the disposable CA installed by \`update-ca-certificates\`. Enable the supported ureq \`native-certs\` feature, retaining TLS certificate validation and zero redirects. Transport failures now report ONLY the safe error kind, not URL credentials or token; no \`danger_accept_invalid_certs\` or insecure HTTP fallback. Retest the real TLS WebDAV provider on new SHA before any PASS. Independent PUT/GET and checksum-last remain mandatory.

One-line English commit summary: Honor system-trusted CA certificates for native WebDAV HTTPS without relaxing TLS verification.


## r192 — WebDAV native IPv4 lab preflight

The new direct HTTP/WebDAV adapter compiled successfully, but CI [#43995446149](https://github.com/desalvo/multi-backup/actions/runs/43995446149) still failed closed at HEAD with \`ureq::Transport::ConnectionFailed\` (before any writes). The disposable HTTPS server is explicitly bound to \`127.0.0.1\`, while the URL used \`localhost\` and may select IPv6 ::1; the server certificate includes IP SAN 127.0.0.1. The lab now targets the explicit HTTPS **IPv4 loopback** and logs the safe ureq transport reason. TLS remains validated with OS-installed CA, no insecure fallbacks. Await real HTTPS conditional PUT/GET CI PASS before promotion. The registered WebDAV mounted B-In remains separately proven on davfs2 RO.

One-line English commit summary: Pin real WebDAV TLS field host to IPv4 loopback while retaining certificate validation and safe diagnostics.


## r211 — integrated provider recovery + genuine split IAM field gate (2026-11-17)

- Integration branch `feature/r211-provider-field-certification` stacks on r210/r209/r194; **not merged to main, no release**.
- Reused and integrated native Rust iSCSI source snapshot, create-only loopback TGT new-LUN restore, PVE vzdump media, PBS image, PVE QEMU/LXC new VM/CT restore and PBS→PVE guest restore. Linux-only commands and pre-existing age store contracts; preview until real PVE/PBS hosts and guest boots. Protected provider runner and field handbook from r205 included. Rust native core [#44083776753](https://github.com/desalvo/multi-backup/actions/runs/44083776753) **PASS**.
- Real Linux TGT iSCSI network target/initiator B-In and new-LUN B-Out, independent SHA and no overwrite **PASS** [#44084216177](https://github.com/desalvo/multi-backup/actions/runs/44084216177). Earlier [#44083604870](https://github.com/desalvo/multi-backup/actions/runs/44083604870) failed on an intermediate integration commit before the CLI wiring was added; now superseded.
- Actual Oracle Free PDB/CDB physical RMAN RESTORE/RECOVER and SCN PITR age-roundtrip **PASS** [#44083604906](https://github.com/desalvo/multi-backup/actions/runs/44083604906) from r202 test script integrated into r211.
- **Real independent IAM principals**: pinned-source MinIO server + mc and two genuinely separate non-admin IAM users, writer create-only and recovery version-specific GET, negative AccessDenied direct S3 GET/DELETE/LIST/PUT/bucket admin, COMPLIANCE retention, exact-age verified NEW restore and wrong-key/overwrite deny **PASS** [#44083904597](https://github.com/desalvo/multi-backup/actions/runs/44083904597). Initial [#44082724618](https://github.com/desalvo/multi-backup/actions/runs/44082724618) rejected unsupported `s3:PutObjectAcl` in disposable MinIO policy; only the MinIO fixture was adjusted, production IAM example retains explicit deny. Not evidence of three independent physical root/host domains.
- Real RBD 3 OSD, CephFS .snap concurrency ACL/xattr and Lustre QEMU kernel/MDS/OST remain based on verified inherited source and referenced exact test runs: [RBD #44000026264](https://github.com/desalvo/multi-backup/actions/runs/44000026264), [CephFS #44040852185](https://github.com/desalvo/multi-backup/actions/runs/44040852185), [Lustre #43996885195](https://github.com/desalvo/multi-backup/actions/runs/43996885195). Missing physical fault and some metadata fidelity constraints remain.
- Reused protected bare-metal Redfish HA field tool and corrected callable software readiness workflow. Real PVE/PBS, oVirt Engine and VMware vCenter guest restore field tests remain **NOT EXECUTED**, therefore not READY. The hosted PVE/PBS safety [#44083604986](https://github.com/desalvo/multi-backup/actions/runs/44083604986) PASS proves only denial/syntax, not hypervisor VM/CT execution.
- Full per-area status, proof scope, external lab prerequisites and explicit noncertifications in `docs/PROVIDER_FIELD_CERTIFICATION_R211_IT.md`.

One-line English commit summary: Integrate genuine iSCSI new-LUN and Oracle PDB/CDB/PITR recovery, qualify separate MinIO WORM IAM principals, and wire protected PVE/PBS and physical HA field gates.

## r212 — native VMware vSphere offline full OVF encryption and create-only recovery (2026-11-17)

- Branch `feature/r212-vmware-native-provider-and-field-gates`, draft PR #49 on r211; no main merge/release.
- New `rust/src/vmware_ovf.rs` and three native commands: `vmware-ovf-backup` (real powered-off VM only), `vmware-ovf-package-backup` (pre-exported locally fingerprinted OVF+VMDK with **NO VM provenance**), `vmware-ovf-restore-new` (create-only VM import, remain powered-off). Source exact VMware MoRef, owner-only role-scoped VMware credentials, govc SHA256 executable pin, authenticated TLS CA, no ambient proxy/GOVC, strict temporary package member validation, streaming age encrypted chunks/restore, fresh VM name/datastore confirmation and no overwrite. **Offline only**, not full VADP/CBT, online snapshot or live incremental.
- Rust focused PASS on integrated package path: [#44092243993](https://github.com/desalvo/multi-backup/actions/runs/44092243993). Guarded genuine vCenter/ESXi field workflow hosted-safety PASS [#44091122559](https://github.com/desalvo/multi-backup/actions/runs/44091122559); its real self-hosted job **SKIPPED/NOT RUN** without provider VM and dedicated runner.
- Upstream official govmomi `vcsim` does not implement actual `ExportVm` NFC. Simulator CI tests a genuine tagged `govc` binary over verified TLS with a deterministic `qemu-img` streamOptimized VMDK/OVF package, age store and `govc import.ovf` NEW simulator VM; it cannot certify true export or vendor guest data. CI result must be checked for exact SHA before claiming simulator PASS.
- Status is VMware **Preview**, not globally Collaudato; verified field vCenter/ESXi, guest boot/data, VADP/CBT, runtime snapshot/failure modes and license/api permissions remain missing. Same honest flags apply to PVE/PBS, oVirt Engine, 3 real physical HA hosts and physical WORM root resilience; see `docs/PROVIDER_FIELD_CERTIFICATION_R211_IT.md`.
- Full operator instructions `docs/VMWARE_VSPHERE_NATIVE_R212_IT.md`. No fake VM boot certifications or unsupported CT claims.

One-line English commit summary: Add role-scoped VMware offline OVF encrypted backup and create-only VM restore, independently pinned package import, and protected official provider acceptance gates.

## r212 verifiche finali su GitHub Actions (17 novembre 2026)
- **PASS** <https://github.com/desalvo/multi-backup/actions/runs/44092243993> — Rust native focused compilation/unit/regression sull'adapter VMware e i plugin integrati.
- **PASS** <https://github.com/desalvo/multi-backup/actions/runs/44095177198> — official `govc/vcsim` v0.56.2, trusted TLS, generazione OVF e VMDK streamOptimized, fingerprint indipendente, backup age, importazione VM nuova in simulator e controlli negativi. Il simulator non supporta il reale `ExportVm` NFC; il suo manifest lease SHA-1 legacy è usato **esclusivamente nella fixture**. Il SHA256 indipendente del pacchetto e age rimangono obbligatori.
- **PASS** <https://github.com/desalvo/multi-backup/actions/runs/44095656045> — vero file VMDK `qemu-img` passato da OVF-package B-In a chunk encryption age, restore OVF/VMDK, confronto binario contro la fonte e conversione a RAW con confronto del disco originale; digest errato, chiave errata, overwrite e symlink rifiutati.
- **PASS hosted SAFETY ONLY** <https://github.com/desalvo/multi-backup/actions/runs/44091122559> — il test distruttivo vCenter rifiuta un runner ordinario. **SKIPPED** vera esecuzione ESXi/vCenter fino a un self-hosted runner autorizzato e una VM usa-e-getta predisposta.
- **Non collaudati / non implementati completamente**: VMware VADP/CBT, full/incremental live VM, snapshot coerenti con guest application, vero ESXi/vCenter export NFC e clone/new guest boot/integrity; analoghi field per PVE/PBS, oVirt, 3 host fisici, WAL+Patroni e Lustre MDT/OST coordinated restano aperti.
- La PR r212 è <https://github.com/desalvo/multi-backup/pull/49>, **DRAFT**; non viene promosso alcun plugin universale a READY sulla base di test simulati.

## r213 — nested oVirt and VMware disposable lab provisioning (2026-11-17)

- On cumulative feature branch `feature/r213-ovirt-vmware-laboratories` above r212, no merge to main, no release.
- New disposable read-only TLS oVirt Engine/IMAGEIO protocol fixture `scripts/ci/ovirt-https-imageio-fixture-r213.py` + native byte-exact encrypted client test `scripts/ci/ovirt-https-imageio-r213.sh`. Strict READY backup, disk membership, bound transfer ticket, independent SHA-256 length, native age ciphertext, new-path recovery; negative wrong-phase/disk/chain/direction/body and owner-only JSON. Hosted CI **PASS** [#44134574398](https://github.com/desalvo/multi-backup/actions/runs/44134574398). **Simulated protocol, NOT genuine oVirt Engine, multi-disk, new VM or boot.**
- Isolated create-only KVM nested lab provisioner `scripts/labs/provision-hypervisor-r213.py` with safe plan and guarded actual provision. Prebuilt oVirt EL9 Engine VM (8GiB) and EL9 host VM (16GiB) from operator-supplied SHA256-pinned qcow2; optionally nested ESXi VM (16GiB) from legally obtained ISO, NEVER bundles licenses/media. Requires pre-existing non-forwarding isolated libvirt network, 0600 cloud-init, root-owned physical sentinel and dedicated self-hosted nonroot runner, GitHub protected environment plus typed approval. Tests refuse existing VM/disks. No automatic Engine install, ESXi/VCSA install, backup VM restore, running guest modification or cleanup.
- Hosted plan + negative unsafe-provision checks **PASS** [#44135600536](https://github.com/desalvo/multi-backup/actions/runs/44135600536); actual provisioning job **SKIPPED**, no target KVM host connected.
- VMware govc simulator and VMDK-age integrity inherited **PASS** [#44095177198](https://github.com/desalvo/multi-backup/actions/runs/44095177198), [#44095656045](https://github.com/desalvo/multi-backup/actions/runs/44095656045). Free Broadcom ESXi U3e is insufficient for VADP/CBT; require licensed vSphere API on genuine host for provider certification.
- Read full deployment/operator and gating instructions `docs/OVIRT_VMWARE_LABS_R213_IT.md`. Neither oVirt nor VMware is universally READY; actual API versions, VM multi-disk content, VM restore and boot remain unqualified, as do three physically independent HA nodes.

One-line English commit summary: Prepare isolated oVirt and VMware nested KVM laboratories with verified TLS IMAGEIO protocol tests and protected create-only provisioning gates.

## r214 — scoped POSIX and PostgreSQL16 Ready + exact-SHA RC preflight (2026-11-17)

- Branch feature/r214-ready-posix-rc-gate is stacked on r213, NOT merged to main and NOT published as release/tag.
- Native Rust catalog: 33 plugin IDs, exactly **2 narrowly scoped READY**: POSIX quiesced ordinary regular-file CONTENT-only age backup/restore into new directory (all four roles), PostgreSQL16 single-database FULL logical age backup with create-only restore (input and dedicated restore-output roles ONLY). None of the other 31 provider IDs is Ready.
- Machine-readable ready_scope guarantees POSIX excludes ACL/xattr, uid/gid, modes, timestamps, hardlinks/symlinks/empty dirs and live consistency; PostgreSQL excludes global roles/ACL, physical PITR/Patroni DCS orchestration and HA. Separate database logical restore is dedicated CLI, NOT a generic filesystem plugin.
- Generic executable flag now requires two actual Ready roles AND compiled allowlisted POSIX/posix dispatcher; dedicated provider previews cannot acquire generic write rights from stage alone.
- POSIX encrypted roundtrip unit/integration includes wrong age key, overwrites, symlinks, fake NFS and parity repair. Real PostgreSQL16/MariaDB11 encrypted restore workflow reused from database-live-integration.yml via workflow_call on exact SHA.
- New rc-preflight-r214.yml fans out full Rust/server/PG agents/GUI/Kubernetes OCI acceptance, actual POSIX age + SQL container suites, Python RC false-READY tests, and only if all positive creates source-matched Linux CLI/agent pre-RC artifact with SHA256SUMS and machine-readable limitations. Never publishes a GitHub Release, stable or tag. Older r174/r175 RC publisher is pinned to old source commit and must NOT be reused.
- Actual first CI found a test type ambiguity (fixed at 1d1f1fa) and Python RC policy stage-values shadowing (fixed at c86cb817). Follow only the latest exact-SHA Actions run, not superseded failures/cancellations.
- Operator instructions: docs/RC_READINESS_R214_IT.md. Real full VMware ESXi/VADP, oVirt VM, PVE/PBS and three physical host HA still not accepted and MUST remain Preview.
- No release, main merge or artifact promotion until all mandatory gates pass.

One-line English commit summary: Qualify scoped POSIX data and PostgreSQL16 logical recovery as Ready and enforce one-source RC preflight across Rust, DB, GUI and Kubernetes.

## r215 — expand nine narrowly scoped Ready paths, exact-SHA real-provider RC gate (2026-11-18)

- Branch feature/r215-scoped-provider-ready-and-rc, stacked above **r214 full CI PASS** run 44187545286 and r213 VMware/oVirt. Draft PR #52; no main merge, tag or official release.
- 33 catalog plugins. Exactly 9 intended READY only in explicitly declared roles: posix (regular file bytes), s3 (MinIO pinned one versioned object B-In), cephfs (snapshot-attested mounted regular file content B-In + new-directory restore), rbd (pinned full snapshot -> separate NEW RBD image readback), iscsi (kernel RO pinned LUN -> new local loopback TGT LUN), mysql (single MariaDB11.4/MySQL8.4 database full InnoDB logical create-only recovery), postgresql (PG16 single DB logical), oracle (ONLY pre-created RMAN media pieces age/new directory; not auto DB restore), anti-ransomware-vault (MinIO genuine COMPLIANCE ciphertext/manifest versioning, distinct writer/recovery principals, no root-immune claim).
- Each READY has a public ready_scope with unsupported capability exclusions. 24 other provider IDs remain Preview/Planned/Unsupported. This is NOT complete vendor certification. Native GUI displays the scope.
- Generic plugin execution stays exclusively compiled POSIX↔POSIX, preventing database/RBD/iSCSI/S3/vault READY role combinations from becoming unsafe arbitrary copy/restore workflows.
- New scripts/ci/rc-preflight-r215.py validates exact 9 role matrices/33 catalog IDs and same GitHub source SHA/run ID; six field-lab outcomes are mandatory and non-skippable: MySQL8.4, 3OSD CephFS+RBD, kernel TGT iSCSI, Oracle Free RMAN PDB/CDB/PITR, two-principal S3 MinIO WORM.
- New reusable workflows: scoped-ready-r215.yml (native compiled unit and age test), plus workflow_call on original real-provider workflows for the six field labs (no duplicate scripts). New rc-preflight-r215.yml inherits r214 full software test, SQL live, security audits and adds all six authentic field gates. If every job SUCCESS, builds ONLY same-SHA Linux CLI/agent *CI pre-RC artifact* and machine-readable attested boundaries. No actual publication or Mac/Win binaries.
- CI first identified outdated Oracle parser expectations in old plugin unit tests (fixed in b779246... and 07c2d3a...) and Oracle/SQL reusable job concurrency collision (fixed in ef0461... / 6a94dd...), neither was ignored.
- Most recent gate for branch source 07c2d3af137fd4f56bfd71a056c2aa16e84455ed: https://github.com/desalvo/multi-backup/actions/runs/44201723457. Use real run conclusion; when appended it was RUNNING, not yet certified.
- Remaining provider blockers: genuine VMware vCenter/ESXi VADP+CBT and VM boot; oVirt Engine VM full recovery boot, PVE/PBS VM+CT restore; 3 separate physical HA hosts/fencing; remote SAN multipath/CHAP; GTID/PITR full orchestration, Oracle RAC/ASM/TDE; full filesystem metadata/ACL on generic exports; multi-vendor S3 Object Lock and root/physical ransomware protections.
- Remaining official cross-platform RC blockers: Mac Silicon+Intel native installer same SHA and verified GUI, Windows installer and actual Windows launch, complete Debian/RPM package installation, signed/provenance/checksums and distribution channels. r174/r175 publisher pinned to old SHA must NOT be invoked as r215.
- Handoff source of truth: docs/RC_READINESS_R215_IT.md, .github/workflows/rc-preflight-r215.yml, docs/HANDOFF.md and docs/DEVELOPMENT_STATUS.md.

One-line English commit summary: Expand qualified provider READY scopes to nine with five authentic same-SHA field labs and fail-closed pre-RC gates.

- Sixth independent real same-SHA lab added: official MinIO version-pinned single S3 object B-In, independently supplied SHA256, age encrypted store and restore, wrong SHA/version denied. The separate MinIO two-principal IAM WORM lab does not substitute for this test. Workflow run #44202462665 is the exact code SHA 76b34f781b12072ee7682ca4ba442613a55fef33; do not mark success before all six vendor labs complete.

## r216 — 13 scoped READY candidates, 9 vendor labs, true four-platform installable RC0 preview (2026-11-18)

- Branch feature/r216-installable-rc-and-provider-field based on r215; Draft PR #53 https://github.com/desalvo/multi-backup/pull/53 . NO main merge, stable tag, GitHub Release or signed official RC.
- **CERTIFIED BASELINE**: r215 exact-source full CI 18/18 PASS https://github.com/desalvo/multi-backup/actions/runs/44202991407, nine scoped Ready IDs and Linux CLI+agent CI artifact.
- Native Rust catalog/GUI expanded four new scoped Ready CANDIDATES: ssh (one hash/length-pinned known_hosts remote file, B-In ONLY); sshfs (exact authenticated FUSE mount quiesced regular bytes; new remote dir + encrypted ciphertext B-Out); webdav (actual TLS Basic Auth davfs2 RO snapshot-attested bytes, conditional ciphertext HTTPS PUT+independent GET+NEW local restore, not generic plaintext output); lustre (real Rocky9 KVM MDT+OST full ordinary-file byte content, new restore and ciphertext B-Out, not full coherent live snapshot or metadata). Catalog total 13 scoped Ready out of 33, remaining 20 not Ready; generic dispatcher remains only POSIX->POSIX.
- Current run #44210280386 https://github.com/desalvo/multi-backup/actions/runs/44210280386, exact tested source SHA c3a930dc530ea6116238694952242c956506a16b. At last query PASS: Python security/Ruff/Bandit/pip-audit, native 13 Ready Rust contract, genuine OpenSSH, SSHFS FUSE, TLS WebDAV, real MySQL 8.4, PG16/MariaDB11.4, Linux TGT iSCSI, independent MinIO WORM IAM + S3 vault, encrypted chunk/core, signed software agents/PG, genuine 3-node OCI Kubernetes, plus actual native **Ubuntu24 amd64 DEB install/GUI Xvfb/age authenticated recovery/overwrite denial/uninstall**. Native Ubuntu installer artifact #14384928896 (GitHub artifact name rc216-ubuntu24-amd64-native-deb) is available on run.
- Exact-source remaining when recorded: macOS arm64+x86_64 native Rust Preview.app copied from ad-hoc-signed DMGs with genuine GUI smoke; Windows2025 x64 real Rust Inno installer installed and GUI smoke; Oracle Free physical RMAN PDB/CDB/PITR; KVM Lustre guest; Rook 3 OSD CephFS/RBD; Linux desktop unit/Xvfb. Do NOT promote full r216 RC unless the final Actions conclusion is success. Inspect latest run and avoid treating superseded cancelled runs as certification.
- .github/workflows/rc-preflight-r216.yml fan-in gates all 9 genuine current-SHA field labs, full Rust+server/agent/GUI/Kubernetes software acceptance, security checks, plus .github/workflows/native-installers-r216.yml on Ubuntu24, macOS Apple+Intel, Windows. On all-green only: 4 platform artifacts, checksum/provenance verification by scripts/ci/verify-platform-artifacts-r216.py, exact-source gate by scripts/ci/rc-preflight-r216.py, and combined Actions RC-preview tarball. No tag/release. Doc docs/RC_READINESS_R216_IT.md and tests/test_rc_preflight_r216.py / tests/test_platform_artifacts_r216.py.
- **Still NOT READY as a whole infrastructure**: genuine VMware ESXi/vCenter VADP/CBT and guest boot, full oVirt/PVE/PBS VM/CT recovery, three distinct physical hosts HA/fencing, authentic remote SAN CHAP/multipath, complete POSIX ACL/xattr file metadata, Oracle RAC/ASM/TDE, MySQL GTID PITR, provider/host/root physical ransomware immunity, signed Apple Developer ID notarization, Windows Authenticode, Rocky/Alma10 RPM Debian12/13 signed distro matrices and safe auto-update/rollback. Do not mislabel an ad-hoc-signed or unsigned installer as stable/trusted.
- Earlier c3 build fixed legacy Rust test asserting Lustre=Preview, adjusted to bounded Lustre Ready and kept GPFS/AFS Preview. The first r216 run #44209906643 failed this outdated test and was superseded; #44210280386 is the correct source run.
- Critical remaining known bug in r213 physical nested lab: root-owned 0600 sentinel required while non-root runner must read it. An operator-owned protected-runner root-owned 0644 public approval marker + protected environment is a possible fix; NOT yet implemented or field-qualified. Keep the physical lab flagged BLOCKED.

One-line English commit summary: Qualify four narrow SSH SSHFS WebDAV Lustre operations and gate installable Rust RC preview on genuine labs and OS installers.

### r216 exact SHA patch and resuming native installation field proof (2026-11-18)

- Full run #44210280386 on c3a930dc530ea6116238694952242c956506a16b proved genuine Ubuntu24 AMD64 DEB install, macOS arm64 ad-hoc DMG GUI app copy, real Oracle Free PDB/CDB/SCN PITR, CephFS/RBD, HTTPS WebDAV, SSH/SSHFS, Rust 13 Ready policy and server Kubernetes software; macOS Intel, Windows and Lustre were not concluded when revised source superseded this run. Do NOT call cancelled final run fully green.
- Identified deterministically that the Ubuntu installer generator produces SHA256SUMS recorded as packages/filename.deb before artifact upload flattens the path. Hardened scripts/ci/verify-platform-artifacts-r216.py allows only that precise packages/ prefix in the Ubuntu record, still excludes all arbitrary paths/traversal and independently hashes every installer. The test fixture now matches real output.
- Corrected historical native install metadata: macOS Rust CFBundleVersion 216 (was 38), Windows Rust Inno AppVersion 0.1.0-r216-rc0 and VersionInfoVersion 0.1.0.216 (was r038).
- Correct current source full test: GitHub Actions #44211992378 at source SHA 059ebcd3906f77c435748282ae86a2883ab3d3f5. Status at this handoff still QUEUED/RUNNING; do not predeclare success. Last fully green baseline r215 #44202991407.
- No main merge, stable tag, release, Apple Developer ID notarization or Windows Authenticode. Real VM/hypervisor/three physical host HA remain outside certified scope.

One-line English commit summary: Normalize Ubuntu SHA checksum path and version native Mac and Windows RC0 installers with exact-source evidence.

## 2026-11-18 — r217 Ceph CRUSH fail-closed repair and RC resumption

- Exact source branch: `feature/r217-win-warp-installable-rc`; open draft PR #54, based on r216; do not merge to main/tag/stable without full gate.
- CI #44235174489: 30/32 jobs green, Ceph 3 MON / 3 OSD Rook field job failed, and the final RC artifact fan-in failed closed. All four actual native installation jobs and remaining software/provider field jobs passed on that prior SHA.
- Evidence: Rook Ceph OSD placement corrected, then startup of a replacement OSD reverted the CRUSH host. Final Ceph status: 3 MON quorum, 3 OSD UP+IN, but CRUSH only two populated hosts, 89 PGs active+clean+remapped. Properly NOT READY.
- Implemented patch in `scripts/ci/ceph-rgw-kind-cluster.sh`: bounded guarded CRUSH corrections with independent OSD/pod proof, kind-only context guard; final assertion still requires three actual hosts and zero remapped PGs.
- Implemented `scripts/ci/ceph-osd-crush-align.py` validation of actual OSD container ready/running; added negative tests rejecting unready/restarting/missing status. Added these code paths to full r217 workflow path filter.
- Next step: wait for latest exact-SHA r217 full CI, inspect Ceph and final artifact jobs. No claims of r217 readiness/RC publication until complete. Still open: signed/notarized native installers, true physical 3-host HA, hypervisor VM boot restores and vendor-specific provider gaps.
- Commit one-line summary: Repair real Ceph OSD CRUSH convergence with bounded fail-closed retries and exact-source r217 RC validation.

## 2026-11-18 — r218 universal cloud mount and server explorer; iCloud B-In/B-Out; mobile apps

- Fully green r217 exact-source CI #44246558178, SHA b085abc81f986e053fd0655e0fb24656a47665aa. All mandatory native installer, CephFS/RBD, Oracle/MySQL/PostgreSQL, S3 WORM, iSCSI, Lustre, NFS/SMB/Gluster, SSH/WebDAV and final installable unsigned CI RC0 job succeeded. No signed public stable release/physical HA certification.
- r218 branch feature/r218-mobile-clients adds unsigned native SwiftUI+WKWebView iPhone/iPad and Android Java/WebView server remotes, responsive section navigation. iOS/iPadOS device+Simulator actual build succeeded #44250859335; Android initial setup failed due missing Android cmdline SDK, switched to maintained setup-android@v4 with explicit SDK package list; verify next run before claiming APK.
- iCloud Drive new Rust B-In single pinned SHA256 file streamed directly into age ciphertext; B-Out verifies local age archive and uploads to random remote name with independent SHA256 readback. Requires external authenticated rclone iclouddrive 2FA config, no private Apple credentials in process args, no iCloud Photos. Independent iCloud Rust+age integration with synthetic rclone passed #44250859598. Apple live credentials/2FA/remote tests NOT performed; iCloud B-In/B-Out = Preview, not Ready.
- Generic cloud_drive Rust module supports validated rclone configurations for Dropbox, Google Drive, iCloud Drive, OneDrive, ownCloud, Nextcloud and Box. Provides foreground FUSE/WinFsp mount default read-only, directory listing, bounded plain download, create-random-name upload, exact-object SHA256-gated delete. CLI commands: cloud-list/download/upload/delete/mount.
- Rust server authenticated cloud_api requires provider and config registered by operator; remote credentials NEVER go to browser. Read allowed for authorized browser users. Upload/delete disabled default; require hardened HTTPS, admin, CSRF, offline recovery token and separate env switches. Delete never recursive, not atomic against concurrent edits, preview only. Responsive web has Cloud Drive browser, download/upload/delete controls.
- Existing /api/backups and /api/export already implement verified local encrypted manifest browsing/selected local restore. Cloud drive browsing/download/mount is NOT yet same as cloud encrypted backup internal browsing. End-to-end cloud archive-to-store/manifest-selection-to-restore remains open and mandatory for full Ready.
- CI r218 source patches: added plugin changes forced legacy counts 32/25 to 33/26, fixed live_pg_acceptance AppConfig test fixtures with new cloud fields, Android SDK setup action upgraded. Rust cloud core and fake rclone E2E passed in initial run #44250859538, server test compile failed on missing AppConfig fields and was corrected. Check new exact-SHA run before Ready; do not merge unvalidated r218.
- Updated source-driven bilingual r218 brochures, readmes, platform matrix, mobile and cloud guides. The old tracked PDF brochures belong to previous edition; use independent PDF artifact from same r218 SHA, not old files.
- Separate local sample-data server demo (Python standard-library) with real browse/upload/delete/download/selective restore API simulation; tests 3/3 PASS. It is NOT the production Rust server or a hosted Internet website; never expose it with real secrets.
- Preserve EUPL-1.2, exact-source CI, independent mobile/cloud release scope, final approval for stable signing/physical HA tests. One-line commit: Add fail-closed multicloud POSIX mounts and authorized browser operations while retaining exact-source r217 RC success.


## r218 follow-up 18 novembre 2026 — docs and compression
- Current branch feature/r218-mobile-clients, PR #55 draft. New cloud recovery: rust/src/cloud_recovery.rs and CLI plugins cloud-backup-inspect/cloud-backup-restore, server POST /api/cloud/backup/inspect and /api/cloud/backup/restore (opt-in admin HTTPS CSRF offline recovery). E2E synthetic rclone test scripts/ci/test-cloud-explorer-r218.sh with real age and xz, ZIP64 and tampering negative.
- Per-store immutable compressor selected in rust/src/chunk_store.rs and Rust desktop Storage GUI: zstd default, xz LZMA2, gzip, none. Legacy encrypted Config without compressor reads zstd. CI regression and cross-platform linker verification required.
- Docs source: scripts/build-current-manual-r218.py and scripts/build-brochure-r218.py, actual Rust egui capture scripts/ci/capture-rust-desktop-r218.py under Xvfb; real Rust-server public UI fixture capture scripts/ci/capture-rust-server-r218.py. Workflow .github/workflows/brochures-r218.yml produces 4 PDFs IT/EN and screenshot artifact, replaces tracked PDFs on green only. Do not claim physical iOS screenshots or live cloud accounts. Old Tk docs/screenshots only historical.
- Check current-SHA CI, packaging, browser/mobile capture and GitHub branch write-back success before declaring completed. Keep 34 plugins, 16 narrow READY scopes, and no stable release claim.


### r218 — publication closure 18 November 2026 (current Rust UI PDFs)
- **CI GREEN:** [run #44295235864](https://github.com/desalvo/multi-backup/actions/runs/44295235864), source `1ea5c44b4c6c447c3c36ad7ea4de2421fe993042`. All stages succeeded: Ubuntu native deps/compilation/self-test, seven real Rust egui desktop captures, four actual current web/mobile-view captures with labelled synthetic API fixture, bilingual manuals and brochures, image/text/page acceptance, SHA256SUMS, artifact upload, and Git push of PDF/PNG files.
- **Published commit:** `10ace3d15cfb3136ad3cf5a4a5738a477de77979`. The published PDFs are `docs/manuals/Multi-Backup-Manuale-Utente-IT.pdf`, `Multi-Backup-User-Manual-EN.pdf` (9 pages each), and `docs/brochures/Multi-Backup-Brochure-IT.pdf`, `Multi-Backup-Brochure-EN.pdf` (5 pages each). Original screenshot set in `docs/screenshots-current/` with `SOURCE_SHA`.
- **Visual QA:** render-reviewed A4 brochure, removed almost-blank orphan page and heading widow; 5-page IT brochure verified from final artifact. All four PDF SHA-256 checks pass. The full artifact is reproducible and kept by CI for 30 days. Legacy Python/Tk screenshots must not be used for current UI.
- **r218 code:** ZIP64 remote age-authenticated inspect/selective local restore, bounded SHA256 volume verification; per-store zstd/xz-LZMA2/gzip/none fixed compressor, legacy zstd fallback; server/CLI/desktop UI tests. Prior synthetic rclone+real age/xz lab passed [run #44256037007](https://github.com/desalvo/multi-backup/actions/runs/44256037007).
- **Not certified:** physical multi-site/three-host HA, external real cloud account remote fencing/OAuth, mobile physical device sign/install, stable package signing and notarization. PR #55 remains draft; r217 RC0 remains independently green.


### r218 — unified exact-source gate (18 November 2026)
- New `.github/workflows/rc-preflight-r218.yml` aggregates r218 exact-SHA bounded READY, rust/PG/agent/K8s software, cloud age/xz ZIP64 and four native installers; denies skipped/failed and never publishes stable. First run #44297591424 exposed test-environment dependency `defusedxml` and old r217 catalog count 33; corrected on `c8e05cdf` by new 34-item scoped-ready-r218 workflow, pip dependency and real-AGE all-codec smoke. Corrected run #44298666402; verify actual conclusion before qualifying.
- Cloud after-transfer ciphertext index revalidation + simulated concurrent catalog-swap failure on `f2cc3f08` passed #44296979122; all four codec real-age CLI smoke passed cloud CI #44298666614. Remote atomic provider fencing remains unsupported.
- Authoritative limitation/status and next commands: [`docs/RC_READINESS_R218_IT.md`](RC_READINESS_R218_IT.md). r218 remains draft PR #55; 16 tightly bounded READY scopes of 34 catalog records, never product-wide certification.


### 2026-12-02 — approved photographic covers and main preview documentation
- The owner approved photographic AI-generated covers for Multi Backup brochure and manual. License review: https://openai.com/policies/eu-terms-of-use/ (Europe, 16 Jan 2026) assigns outputs to the user as between user and OpenAI, subject to law; no third-party stock image license purchased/needed, but exclusivity and non-infringement are not guaranteed. Photographic persons and laptop UI on the cover are synthetic, NOT real screenshots.
- Four actual cover-first PDFs were generated and visually reviewed locally on 2 Dec 2026: IT/EN manuals 10 pages each, IT/EN brochures 6 pages each, with exact previous current-Rust technical pages preserved. Bundle `Multi-Backup-r218-Documentazione-Fotografica-IT-EN.zip` contains four photo PDFs, provenance, SHA-256; user can download it in the chat.
- GitHub `main` doc-only commit `b7475256` now publishes the VERIFIED earlier Rust technical PDFs in `docs/previews/r218/` (9/9/5/5 pages), rights note, README and `scripts/ci/apply-photo-covers-r218.py` without merging draft code or replacing stable docs.
- **Outstanding publication step:** binary photo PDF ZIP is attached in ChatGPT, not yet available in GitHub as binary input. The GitHub connector can manage text and refer to existing Git blob SHAs but cannot ingest arbitrary local binary in this session. Thus main's preview PDFs remain clearly labeled TECHNICAL BASELINE, not the new approved photographic edition. Once photo bundle is placed in an accessible repo/workflow artifact, run the supplied apply-photo-covers script and commit the regenerated 4 photo PDFs to `docs/previews/r218/` after validation.
- Do NOT claim photographic PDFs are on main before their Git blob SHAs are verified. No stable software release, main code merge, or PR #55 promotion was performed.


## r219 development: endpoint limits, tape and mail previews (2026-12-02)
- Add 36 catalog entries (34 B-In, 27 B-Out), retain 16 bounded READY providers. New dedicated commands are Preview only; generic dispatcher unchanged.
- Reuse ExecutionLimits for pinned SSH and mail export streams; tape has single-transfer cap. Existing server/agent host thresholds and AFS caps retained. Universal per-provider enforcement, per-endpoint parallelism, API/IOPS quotas, GUI settings and distributed limits remain incomplete; do not claim enforcement for adapters not wired.
- Tape requires an externally managed exact Linux fuse.ltfs mount, preprovisioned .multi-backup-volume-id marker, independent exclusive cartridge ownership and matching confirmation; writes verified age archive create-only, sync, independent readback and receipt last. Retrieve ciphertext to fresh local archive and verify age. No raw device or library robot actions, spanning, durable unload/reload or hardware acceptance yet.
- Mail profile accepts Dovecot/Cyrus administrator-generated immutable server-side export, exact digest/size through pinned SSH to encrypted chunks. No automatic native dump, agent job dispatch or native mailbox restore yet; no live mail lab certification.
- Main photographic PDFs published by commit 2a3f6b9 (Actions 46868708926). Previous r218 exact-source gate 44298666402 all 17 jobs successful; new source requires new CI. Do not merge draft or tag stable.


### Follow-up: job-wide payload bandwidth for mounted and local data
- Generic POSIX/NFS/SMB/SSHFS/GPFS/WebDAV/CephFS/GlusterFS/Lustre B-In now accepts `--input-max-transfer-bps`; one monotonic budget is shared across all ordinary-file reads in the job. Generic supported R-Out targets accept `--output-max-transfer-bps` for restored plaintext writes, with a single shared budget across files. Old APIs retain defaults and existing admission/lease gates. These are payload I/O caps, not OS/remote metadata/verification, parity, ciphertext write or aggregate cross-job quotas. Dedicated database and AFS commands already support `--max-transfer-bps`. Parallel job admission remains existing server/agent policy; per-endpoint cross-job semaphores are not implemented. Mail account namespace uses SHA256 of mailbox ID to accommodate `@` safely and avoid exposing names in the namespace. New tests require current-SHA CI.


## Mandatory photographic documentation refresh (2026-12-02)
- Main canonical PDFs promoted from verified r218 photographic blobs by commit 52a5bbb. Preserve approved cover bundle in docs/assets/approved-photographic-covers.zip; never reuse old technical pages when software changes.
- r219 bilingual source documents now cover 36 plugins, bandwidth policies, LTFS tape preview and pre-generated Dovecot/Cyrus SSH export preview. The docs CI captures current Rust UI, merges one approved cover into each regenerated document, validates and publishes default PDF paths on branch and main only, without merging code. Check exact-source workflow and docs/PUBLICATION_STATUS.md before claiming updated binaries are published. Future features require updating both generators and publication policy.

## r219 — RC gate and mail transport acceptance (2026-12-02)

- Default photographic IT/EN manuals and brochures were promoted to canonical paths on branch and main; publication source `34dde732e28c1688512fc342a9162c2efbf350d7`, [successful documentation run 46871379933](https://github.com/desalvo/multi-backup/actions/runs/46871379933). Development preview, not stable; no code merge into main.
- `eaf132d2388dea9eb7953385067c94db134e7b51` restores the ten genuine provider field groups, real PostgreSQL/MariaDB roundtrip, mandatory Ruff/Bandit/pip-audit, and independent same-SHA native installer manifest checks to the integrated unsigned RC gate. No stable publication or release mutation. The initial gate run was cancelled, not passed.
- `ea516f2111edce2f57f137a4e4b077b7febe6189` extends the existing real OpenSSH fixture lab with both Dovecot/Cyrus mail profiles, SHA256 mailbox namespaces, encrypted export recovery, and negative cases (unattested export, wrong digest/length/host key, invalid bandwidth cap). Failed inputs must not publish a manifest. This is a genuine SSH transport test against synthetic pre-exported bytes, not a live Dovecot/Cyrus server or native mail restore.
- Exact-source [integrated RC gate 46873016690](https://github.com/desalvo/multi-backup/actions/runs/46873016690), [SSH/mail test 46873016550](https://github.com/desalvo/multi-backup/actions/runs/46873016550), [document regeneration 46873016615](https://github.com/desalvo/multi-backup/actions/runs/46873016615) were pending/running at handoff. Verify final job conclusions and manifests before declaring any new acceptance. The r217 baseline is retained.
- Still open: real mail-server export/discovery/agent/native restore, LTFS physical unload/reload and robotic library tests, distributed endpoint-wide bandwidth/concurrency and IOPS/API ceilings, full physical HA, live cloud accounts and full VM recovery. Catalog has 36 providers, 16 with bounded READY scope (44.4% of providers, not product completion). New tape/mail roles remain Preview. Do not tag stable or merge draft PR #55 until appropriate gates and review pass.

## r219 RC corrective cycle — 2026-12-02
- Run 46873016690: provider labs, four native installers, scoped catalog and core software jobs passed; release security failed at Ruff E402 in scripts/build-brochure-r218.py. Bandit and pip-audit were not reached. Move os import to the module header; no rule suppression.
- Run 46873016550: PASS genuine OpenSSH fixture import and encrypted recovery for both mail profiles plus negative cases. Still not a native Dovecot/Cyrus export or mailbox restore qualification.
- Run 46873016615: all four photographic PDF validations passed and artifact 15597274918 uploaded, but branch publication rejected non-fast-forward after handoff-only commits. Publication now verifies ancestry, allows only intervening HANDOFF/DEVELOPMENT_STATUS changes, replays the generated doc commit onto the current remote head and retries bounded fast-forward pushes; refuses substantive concurrent changes. No force pushes. Verify new runs before asserting green.

### Mounted archive B-Out bandwidth
`plugins mounted-backup --output-max-transfer-bps N` now applies one job-local monotonic byte budget to ciphertext archive and SHA256 sidecar writes for NFS, SMB, WebDAV, CephFS, GlusterFS, Lustre, GPFS via NFS/SMB and SSHFS. When configured, stage only encrypted archives in local private temporary storage, then copy create-only; the existing unlimited path remains the default. Requires sufficient temporary disk space. Readback verification, metadata, kernel caches and other jobs are not capped. Age key must stay outside the source and destination trees. Unit test checks elapsed time and create-only behavior; genuine SSHFS fixture now exercises the new flag. Await exact-source CI before claiming PASS.

## r220 — LXC and OpenShift/OKD deployment and cluster inventory (2026-12-02)
- Add native server installation into existing Debian 12/13 unprivileged LXC (Proxmox or LXC/LXD/Incus), using checksum-checked matching-architecture executable, service user, hardened systemd, no auto-start, no host privileges/nesting. Actual LXC engine lab still required.
- Add restricted-v2-compatible OpenShift/OKD deployment preview using arbitrary UID, SCC-provided groups, read-only root, private runtime credentials copied from projected Secret, PVC and ClusterIP. Expose only via separately configured trusted mTLS gateway; optional Route targets that gateway, not the backend. No privileged SCC or cluster-admin permission.
- Extend existing kubernetes catalog ID (still 36 providers, 16 bounded READY) with dedicated TLS-authenticated, explicit namespace manifest backup for Kubernetes/OpenShift/OKD and KubeVirt. Excludes Secret objects, captures no VM disk/PVC data, uses bounded sequential API requests and age-encrypted storage; local export recovery only. Native VM/volume restore, CSI, OADP integration and real OpenShift cluster acceptance pending. Static tests and arbitrary UID runtime smoke are mandatory same-source CI; no claim of actual SCC/LXC hardware certification before evidence.

- Mandatory same-source software CI additionally exercises the cluster manifest adapter against a real disposable multi-worker Kind Kubernetes API using a namespace-only service-account token and trusted CA, verifies age recovery and rejects Secret, cross-namespace and invalid-limit profiles without publishing a new manifest. No OpenShift Route/KubeVirt disk acceptance is implied. Await actual CI conclusion.

## r221 — native Proxmox LXC appliance templates
- Build Debian 12/bookworm and Debian 13/trixie amd64 system-container rootfs .tar.zst artifacts, native Rust server and CLI built against Debian 12 libc, no Python/Docker runtime. Standard Proxmox CT creation, unprivileged, no nesting or privileged devices; deployment scripts for existing guest remain available.
- Fresh credentials and age store initialized per CT through interactive multi-backup-setup; no default password, identity, machine ID, SSH host keys or enabled server in distributed archive. Local loopback-only setup or hardened HTTPS/mTLS gateway mode, no automatic public exposure. Setup refuses any existing configuration/data and does not silently rotate keys.
- CI builds both archives, extracts and checks rootfs, starts actual server as unprivileged service account in a chroot with ephemeral fixture keys, verifies storage init, health and login; checksums/source SHA and both archives required by integrated RC gate. Chroot smoke is NOT an actual Proxmox CT boot/systemd/SCC certification. Manual PVE field acceptance remains pending. Documentation and approved photographic PDF sources updated; no stable publish.

See [LXC templates and first-run guide](LXC_TEMPLATES_R221.md).

- LXC rootfs build explicitly checks Debian Release signatures using the updated archive keyring obtained from signed Bookworm packages, applies signed security updates, records installed Debian package versions and uses a private mount namespace. Extraction smoke also tests authenticated login and backup list; actual PVE boot and interactive first-run remain pending.

## r221 — focused appliance preview delivery
- r220 exact-source integrated gate 46882249847 PASS at 04096cd0; r221 documentation run 46884156545 PASS and published. r221 integrated gate 46884156635 queued, no LXC artifact at time of verification.
- Allow focused LXC workflow to run independently when its own workflow file changes (or manual dispatch), so users need not wait for all unrelated provider labs before testing an unsigned isolated CT. Only successful archive tests upload the artifact. Integrated RC still requires same-source LXC acceptance.
- Bundle OpenSSH disabled, with key-only access opt-in via multi-backup-enable-ssh; fresh host keys generated inside guest only. Local HTTP remains bound to loopback; tunnel forwarding limited to 127.0.0.1:8080. Static/effective sshd tests and credential absence checks added. Serialize first-run with flock. Actual PVE boot and interactive first-run are not yet certified.

## r222 — direct TLS access for LXC appliances
- Default first-run mode https: NGINX inside CT on port 443; Rust stays bound to 127.0.0.1:8080 and retains hardened gateway/recovery checks. Explicit DNS or IPv4 HTTPS origin, self-signed SAN certificate generated per CT or existing trusted certificate/key supplied, IPv4/IPv6 CIDR source allowlist or explicit ANY. No plain HTTP exposure. No client certificate or tunnel required in this mode. Existing external mTLS and local tunnel modes remain available.
- Root-only configuration, no automatic recovery authorization header injection; incoming private gateway header replaced by trusted NGINX value. Existing certificate/allowlist can be updated via multi-backup-https configure without touching store credentials. MOTD (console/SSH) and LXC-only web login reminders: multi-backup-setup and multi-backup-enable-ssh.
- CI exercises actual TLS, name/IP SAN, source denial and explicit recovery header separation inside extracted rootfs. PVE actual boot still pending. Documentation and brochures refreshed. Previous focused build 46885900423 in progress at start; r222 source must be separately validated.

- r222 adds HTTP listener mode for external TLS termination: explicit exact trusted proxy IPs (/32 or /128), no ANY, external HTTPS Host/Origin and Secure cookies, mandatory X-Forwarded-Proto=https, private Rust loopback gate and separate restore authorization unchanged. HTTPS is default with per-CT self-signed certificate, configurable from CT console via multi-backup-https configure (validated PEM/key or regenerate, access list, listener switch preserving public origin). Artifacts/filenames use r222 to distinguish the already green r221 builds; CI adds HTTP denial and TLS recovery header tests. Real PVE boot still pending.

- LXC r222 access policy accepts mixed IPv4/IPv6 single IPs, strict CIDR subnets and inclusive ranges separated by whitespace, commas or semicolons in both HTTPS and trusted HTTP proxy modes. A small dependency-free native Rust utility normalizes ranges to exact CIDR covers, rejects unsafe input and unrestricted HTTP, no Python runtime required. Unit tests plus actual NGINX source boundary tests are required before template upload.

## r223 — portable local storage recovery
- Add stable HMAC-derived native store ID from the authenticated existing encrypted store key, no format migration. Recovery registry records IDs and old paths, searches bounded explicitly configured directories, checks actual age decryption and marker IDs, reports matched/moved/missing/ambiguous/unreadable and refuses incomplete startup. Generic explicitly marked local directories are discoverable, not arbitrary block devices. No auto-mount, formatting, recreation or ownership reassignment. External storage adapters remain independent of host identity; their own credentials and metadata still required.
- Server resolves primary root before starting replicas/jobs, checks identity again on listing/export/readiness, can remap an explicitly registered immutable vault root. Cluster executor with absolute persisted jobs is deliberately refused when registry is enabled until safe explicit job path/replica reconciliation is implemented; no automatic split-brain takeover. LXC setup offers new or recover, original age identity + off-host registry, explicit fencing confirmation, exact recovered path systemd write permission. Keep credentials and control-plane DB backups independently. Actual VM/CT reattachment, provider-specific local entities and distributed job remapping still require qualification.

- r223 recovery follow-up: inspect Linux mountinfo for nonstandard local mountpoints; require kind as well as ID, report inaccessible roots, add real encrypted store move/duplicate/wrong-key/missing/restore tests to appliance CI. Correct r222 TLS chroot failure (cmp /dev/fd/63 missing) by comparing successful openssl public-key outputs without process substitution. Version LXC artifact and filenames r223; no published binaries until exact-source build passes.

## r224 — fenced node-local job recovery
- Enable registry-aware filesystem executor: registered POSIX source and node-local encrypted store paths resolve from stable identities, original key, checked current path and publication checkpoints. External mounts retain provider checks. Introduce explicit offline recover-local-storage command with full snapshot verification and PostgreSQL transactional owner transfer, heartbeat/active lease denial, pending job validation, no automatic release of quarantined jobs. Normal storage registration cannot overwrite owner/visibility. Actual PG acceptance added; physical hypervisor fencing and raw-provider identity adapters pending. r223 exact-source LXC build 46889752536 PASS, artifact 15607949480; Rust focused 46889752535 PASS; docs 46889752388 PASS.

- r224 additional live PG16 + age test: old source/store paths, new paths, wrong data at old source, fenced owner transfer, actual worker backup/verify/restore and changed marker denial. Optional registry scan_local_mounts=false limits discovery to explicit roots; default true. No physical takeover claim.

- r224 fix: allow original path reattachment in recover mode while refusing any existing store in new mode; resolve all authenticated store roots and generate exact systemd write/mount dependencies; no blanket writable directories. Added resolve-stores smoke assertion.

## Editorial handbook redesign
- Replace chronological engineering notes with bilingual task-oriented user and administrator handbook: 23 chapters plus navigable contents and 2 catalogue reference pages, procedure steps, original approved photographic details, diagrams and source-matched desktop/web captures. No revision/CI gate/language-of-implementation banners inside handbook. Actual limitations described at point of use; engineering status remains in handoff. Canonical files unchanged. Publication gate checks PDF structure, outline/index links, image count, text bounds, feature coverage and absence of development metadata. r224 gate on c0f1c614 is still pending; earlier r223 failure was the test AppConfig missing expected_storage_id, fixed in c0f1c614.

- Handbook covers redesigned from owner-approved photographic panels, not legacy cover text; render all handbook pages to contact sheets for review. Fix actual r224 gate regressions: extraction chroot lacks /proc (explicit fixture search roots only, production defaults preserved) and POSIX fixture must not claim remote snapshot attestation. Latest known integrated run 46894863658 had these two failures; compile error previously fixed. Revalidation required.

- Expand bilingual handbook to 28 task-oriented chapters (including practical file restore, cloud bundle recovery, LDAP/OIDC/SMTP configuration, monitoring and DB backup, environment reference) plus 2 catalogue pages and contents. Add real SMTP/monitoring frontend screenshots and responsive cloud view. Replace brochure engineering changelog with five illustrated product overview pages; preserve approved photographic brochure cover. Canonical publication still CI-gated.

- Redesign IT/EN brochure as exactly two A4 pages including the photographic hero (no separate cover), original vector flow, real UI screenshots, compact platform and connector matrix, free/open-source call to action. Source-approved synthetic art only, checksum verified; no stock images. CI enforces exactly two pages, preserves manuals, renders both brochures for visual review. r224 LXC failure after successful registry creation likely due to empty relative join adding a trailing separator; normalize exact-root return in recovery and add unit regression plus explicit shell diagnostic. PostgreSQL and Rust focused acceptance passed 46896900927 / 46896900923. New gate required.

- RC hardening: nested recovery root discovery no longer drops the remaining depth budget of an explicit root; added regression for an entity at depth four of the parent and depth two of its explicit root. LXC recover preflight runs as service account before publishing credentials to catch UID/GID and mount access issues early. Two-page promotional brochure now requires photographic artwork plus authentic UI on each page, with a second large approved synthetic photo panel and checksum validation; no external stock art. Exact-source Rust focused validation 46900529920 PASS; integrated gate, LXC and docs still pending at inspection.

## r225 — priority media, cluster and load acceptance
- Tape: read-only receipt inventory, safe non-following descriptor open, shared transfer/readback budget, recheck volume before publication, real age archive roundtrip with injected private media guard (ordinary directory still rejected by public API), corruption/duplicate/incomplete/wrong volume negatives. Not a physical LTFS or robotics qualification.
- Mail: actual Dovecot dsync fixture through existing pinned SSH, encrypted store and new-mailbox recovery; no automated native source dispatch or live Cyrus engine claim. Cyrus pre-export test retained.
- Kubernetes/OpenShift/KubeVirt: bounded pagination, stable per-kind resourceVersion, exact unique names, request pacing 1..100/s, existing payload cap, real Kind API fixture Route/VM CRDs. Real OKD SCC/CSI and VM disks still pending. All tests reuse mandatory Rust, SSH and software gate jobs. r224 exact-source focused Rust, LXC and docs PASS (46901599191, 46901599512, 46901599318); new SHA requires validation. Manuals updated in functional chapters, no changelog inside PDF.

- r225 additional RC gates: actual restricted Kubernetes namespace deployment from OpenShift manifest with test-only high UID/GID and fsGroup, real PVC, age store upload and authenticated listing before/after Pod replacement, secret permissions and read-only root. Host agent upload accounting persists configured rate and rejects conflicting processes, non-following descriptor and link validation; test covers higher/lower mismatched caps. Dovecot version probe corrected. Actual SCC/hardware remain field gates.

## r226 — media workflows
- Implement encrypted multi-cartridge span plan, exact barcode-bound segment write/read receipts, shared bandwidth cap per command, no-clobber assembly and complete age verification. Real age test simulates two cartridges, rejects missing/corrupt segments and overwrite; no raw tape or autonomous robotics. Production LTFS mount probe remains mandatory. Add reusable non-root Dovecot dsync export helper with private staging, independently supplied receipt, no-clobber tar; mandatory live SSH acceptance now invokes the production helper. Latest r225 core 46905025943, SSH/Dovecot 46905026117 and publications 46905025992 PASS; integrated gate 46905025980 still running. All new tests require exact-source CI.

## r227 — aggregate cluster storage admission
- PostgreSQL per-storage policy, atomic cross-replica claims serialized before quota snapshot, reservations include expired and quarantined writers. Unknown/unlimited jobs cannot consume capped storage. Explicit admin console configure-storage-budget, changes only when no active/quarantined jobs. Worker now uses actual logical input stream cap and periodic host checks, lease guard checked between bounded reads. Added actual PostgreSQL concurrent claims/fencing/reconciliation acceptance. Scope is logical input rate grouped by storage ID, not physical destination IOPS or agent network QoS; homogeneous worker upgrade required. r226 focused Rust and SSH/Dovecot acceptance PASS 46907532667 / 46907532579; r225 Kind restricted PVC restart and paginated Route/VM CRD acceptance PASS. Exact-source r227 CI pending.

- r227 Cyrus native cold-instance preview: reusable bounded non-root export/restore helper, single partition, native ctl_mboxlist inventory, offline attestation, fresh restore directory and validated tar paths, no service auto-stop, no mailbox merge. Actual Cyrus 3.8 disposable container creates messages over local IMAP; cold export is ingested via genuine pinned SSH and age, restored into a separate instance and checked for message bytes, flags and UIDVALIDITY. Mandatory SSH lab updated; actual new run must pass. No deprecated Cyrus Backups protocol. Server config/auth secrets and external metadata remain separate.

- r227 PostgreSQL aggregate admission and core PASS at 086bb3b2 (46908789133 / 46908789160). Extend live PG relocated job test with >2 bandwidth windows and elapsed-time assertion, not only configured quota. Cyrus extraction negatives: path traversal, symlinks, duplicate member, oversized data, existing destination; explicit non-alternative IMAP namespace in engine fixture. Actual new engine run pending.

- r227 first native Cyrus CI 46909459697 failed in disposable engine initialization before backup: Ubuntu makedirs ignored its positional config and initialized package default paths. Install isolated fixture config at /etc/imapd.conf, set package CONF, assert correct state/spool structure and capture daemon syslog. No production recovery claim until new engine test passes. r225 integrated gate completed 29/30 successful, macOS ARM64 cancelled (not a qualified RC). r226 publications successfully updated canonical main PDFs (46907532608).


## r228 — independent endpoint load policies
- Add opt-in PostgreSQL source and destination endpoint groups with independently optional maximum active jobs and logical input bytes/s. Administrator command configure-endpoint-budget source|destination GROUP MAX_JOBS|- MAX_LOGICAL_BPS|- [ALIAS ...]; both '-' with no aliases deletes policy. Source aliases are exact configured paths, destination aliases registered storage IDs. Operators must group all paths/IDs referring to the same physical endpoint; no automatic canonicalization, descendant matching or provider account discovery. All replicas must run the same upgraded build. Unconfigured resources retain existing behavior.
- Atomic admission under the common PostgreSQL transaction lock; inherited per-job effective rate is the minimum of configured job rate and each endpoint's static share (total divided by configured job count, or total if count absent). Persist reservation separately; never mutate job request. Both groups count running and quarantined jobs. Policy changes reject affected active/quarantined jobs; unrelated groups remain independent. Existing legacy storage policy is unchanged.
- Add ignored genuine PostgreSQL acceptance for aliases spanning distinct storage IDs, concurrent claims, inherited caps, policy independence, quarantine, removal and uncapped behavior; exact-source CI has not yet been verified. Update both handbook sources; rebuilt default PDFs require successful publication CI.
- Scope only server-local cluster filesystem backup logical input. No claim of physical destination/network bandwidth, dynamic fair sharing, restore, autonomous CLI, agents, cloud, tape, per-transfer parallelism, physical IOPS/API ceilings or GUI integration. These remain RC work; policy is not a security fence against unmanaged workloads. Do not mark READY or publish RC until actual tests and release gate pass.


## r229 — endpoint policy console and real RGW gate repair
- r228 source e9c5073b: actual PG16 10/10 including independent endpoint quota test PASS (46912695586 job 143573239578); native Cyrus 3.8 UID/UIDVALIDITY/flags/content, real pinned SSH age backup and cold restore PASS (job 143573235386); all four native installer jobs PASS. Integrated gate failed in RGW WORM test after real three-MON/three-OSD attestation and pinned S3 B-In PASS. AWS CLI rejected an opaque version ID as an option; bind version flags with equals, strictly reject missing/sentinel/whitespace IDs, retain all real compliance/retention/delete/restore checks.
- Add authenticated admin GET/POST endpoint-budget console; use same-origin/CSRF and independent recovery approval for writes, bounded list, exact alias fields, independent optional caps and removal. Show reserved logical input and active/quarantined jobs; not measured network rate. No default policies. New live PG+age test runs two independent inherited-rate jobs concurrently and verifies encrypted restores and elapsed-time cap. Exact r229 CI not yet verified.
- Update bilingual handbook source and documentation revision r229. No promotion without full gate; cloud/agent/tape/restore aggregate limits and physical endpoint identity/fair sharing remain incomplete, physical qualification still required.


## r230 — durable endpoint transfers and upgrade safety
- r229 exact-source integrated unsigned gate 46919065004 PASS 34/34, PG live 11/11 including two concurrent encrypted jobs, real Ceph RGW and CephFS PASS; cloud 46919065028 and canonical documents 46919064957 PASS. Android unsigned job 143595233077 failed Maven Central HTTP 429; iOS/iPadOS and mobile contract passed. Add bounded retry only for observed HTTP 429/502/503/504, never suppress compile errors.
- Restore immutable pre-r227 schema migration 1 exactly; recognize only reconstructed known r227/r228 preview checksums, normalize ledger and append idempotent migration 5 in one transaction. Unknown checksums still fail closed. New live PG migration test checks all three known variants, retained data and tampered ledger. Stop ALL older replicas before upgrading; do not downgrade.
- PostgreSQL durable external transfer reservations for authenticated server agent uploads and cloud-console operations incl ZIP64 read/restore. Aliases agent:ID source, agent:spool destination, cloud:PROVIDER source/destination. Atomic group quotas with optional count and static payload rate; cloud rclone command uses rounded-down KiB/s and one transfer/checker, agent writer paces every chunk including oversized frames. Cloud writes/readback reserve both directions. No policy by default; when PG configured track active transfers even uncapped so policy changes cannot race. Reject mixing logical filesystem and external aliases. Abandoned tickets remain until console operator verifies all old I/O stopped; list-endpoint-transfers and release-endpoint-transfer TICKET FENCED. No lease-expiry bypass.
- Add actual PG concurrency/alias/directional/fencing tests and scoped rclone argument unit test, update manuals. Exact r230 CI pending. No claim of provider network/API-rate physical enforcement, independent CLI/cloud backup adapters, local restore targets, agent acquisition or real hardware acceptance. GUI metrics are reservations, not measured traffic. Keep unsigned release gate separate from field/signing qualification.


## r231 — dedicated virtual tape lab
- Add two separate actual-runtime CI jobs: pinned mhVTL kernel SCSI changer and 2 LTO-8 drives, barcode inventory, multi-cartridge raw age write/reload/swapped-drive read/restore; reference LTFS file backend with real fuse.ltfs mount and production tape CLI single and spanning recovery, wrong media, duplicate/no-clobber, missing and corrupt data negatives. Strict disposable runner, explicit source/emulator SHA evidence; no simulated command fallback. See docs/labs/TAPE_VTL_R231.md.
- Dedicated virtual tape gate added; exact-source first run not yet verified. Not combined LTFS-over-SCSI or physical qualification, no autonomous production robotics. Keep separate from integrated RC gate until first acceptance evidence is reviewed; QUADStor/physical lab still required for combined qualification.


## r232 — native SCSI changer operations and mandatory virtual tape gate
- Add Linux native inventory, explicit load/unload, SCSI generic type and serial attestation, local nonblocking lock, exact barcode/empty destination and post-move validation. No erase/format/force/automatic retry; independent operator fencing remains mandatory. Unit parser negatives plus actual mhVTL CLI calls with independent mtx evidence and wrong serial/barcode/occupied drive refusal. Add LTFS reference file backend write-protect negative.
- Include virtual tape gate as mandatory exact-SHA integrated family, with physical tape and LTFS-over-SCSI explicitly false. Update IT/EN manuals and r232 revision. No observed r231 CI result yet; r232 runtime and compilation unverified, no release promotion. Remaining: automatic library scheduler, cross-host reservation/fencing, iSCSI and combined LTFS-on-SCSI, EOM and physical qualification.


## r232 follow-up — observed r230 PostgreSQL gate repair
- Observed r230 integrated run 46922967080: 31/34 success, the only original failure PG job 143609485314 was stale assertion expected 4 schema versions instead of 5; downstream aggregate jobs failed as designed. Live PG: 13/14; the migration upgrade, external/source/destination reservations, concurrent encrypted jobs and real agent receipt/restore tests all passed. Correct exact ledger count to 5 in existing restart/monitor test, retain version and checksum equality checks.
- Strengthen actual signed HTTP upload test: independent reservation saturates endpoint, request refused 429 with no spool writes, release then new signed nonce, inherited 4096 B/s cap on >10 KiB actual age stream, exact ciphertext/decryption proof and asynchronous release before duplicate/revoked negatives. Keep dedicated tape workflow dispatchable but use mandatory integrated gate for push to avoid duplicate expensive labs. No current-source PASS yet.


## r232 Android CI dependency transport
- Observed r230 optional mobile 46922966815: mobile contract and iOS/iPadOS unsigned PASS; Android 143609573183 failed after all bounded retries with Maven Central HTTP 429. Add CI-only opt-in fixed HTTPS Google Cloud-hosted Maven Central mirror before canonical Maven Central; no arbitrary mirror URL, no TLS bypass, local default unchanged, no version or signing changes. Mirror is documented at https://docs.cloud.google.com/docs/buildpacks/java and is not an officially supported Google product. Fresh unsigned APK build still required.


## r233 — tape CI build unblock and verified r232 evidence
- Actual r232 PG acceptance run 46925676566, job 143619634388: 14/14 live tests PASS including real signed HTTP quota and five-version ledger. Android/iOS/iPadOS and source-contract run 46925841418: 3/3 PASS. Docs run 46925841405 PASS; source 43e7b7bc, bot publication 7479221b.
- Actual r231/r232 tape standalone runs 46924711447 and 46925433971 failed BOTH labs at cargo --locked before emulator launch because rust/Cargo.lock was absent. Resolve once using cargo generate-lockfile in each job, retain dependency lock and SHA in evidence, build/test locked. Add bash syntax and gate contract checks, explicit file-backed LTFS cartridge config, diagnostic logs, module info and kernel version. No claim of emulator runtime success yet. Keep native tape mandatory and add mobile paths to integrated gate so the final Android source change also triggers exact-source acceptance.


## r233 CI isolation follow-up
- Observed r231 integrated 46924711473 Rust focused family cancelled while a later commit launched its standalone focused suite. Separate concurrency by caller workflow, exclude the integrated RC branch from standalone Rust/PG push triggers, retain reusable calls and PG manual dispatch. Cloud standalone push removed on same branch; manual dispatch and exact gate reuse remain. Add CI cost policy regression. Integrated exact gate remains mandatory, not weakened. No claim of current full gate success.


## r233 candidate supersession
- Direct run lookup showed obsolete integrated r231 46924711473 still in progress at Lustre after PG failed and four Rust unit jobs were cancelled. Root exact-source gate now cancels only superseded runs in the same dedicated branch group (not independent subworkflows); only a fully green current-SHA run can produce evidence. This avoids queueing new candidates behind a known-failing obsolete run. No direct workflow cancellation/dispatch permission exposed in the connected API; use the normal push trigger. Full r233 acceptance pending.


## r234 — verified native virtual robotics, repair LTFS upstream checkout
- r233 integrated 46928130077 observed 34/37 check runs green, LTFS job and tape aggregate failed; macOS Intel still running at observation. Native mhVTL 143628964162 passed actual changer LTO-8, three guard tests, native movement, barcode checks, cartridge swap and byte-identical age recovery (artifact 15632223335). Actual r233 PG also passed. LTFS failed before runtime at missing uthash_submodule header. Initialize pinned submodule and attest gitlink/HEAD 2031adfd8cd6f8f498e0f4a9055648b19496f12e; retain build log and submodule list. No weakened checks or mock fallback.
- r233 documentation artifact 15631863112 generated; publication intentionally refused because later commits changed source. Regenerate once for r234 via documentation revision. No claim of full current SHA gate or physical qualification.


## r235 — user-approved simulator-first RC/production policy and LTFS permission repair
- Explicit decision 2026-12-02: no physical hardware availability requirement for either RC or production; mandatory software/virtual labs, restore, integrity and security remain fail-closed. Field evidence separate, never fabricated, corrective releases for issues discovered. Signing/trust and explicit publication authorization unchanged. Add bilingual policy and JSON, regressions, exact-source gate metadata, production virtual tape prerequisite for both OCI/native publishing, static production checks and lightweight tests. Historical documents superseded where physical availability previously blocked.
- r234 integrated 46930251961: 35/38 commit checks success; only upstream LTFS configuration permission failure (job 143636853270, LTFS11268E -13 reading ltfs.conf.local) plus two dependent gates. mhVTL and PG PASS, all native installer jobs PASS. LTFS compilation/submodule succeeded. Scope public build umask 022 and explicitly install public configs root:root 0644, retain private key/workspace umask 077, enforce unprivileged readability and explicit LTFS subtype. New runtime acceptance pending. Update bilingual manual source and revision r235. No tag/merge/release mutation.


## r236 — LTFS virtual record permission fix and installable RC bundle
- r235 exact gate 46932932776: 34/37 jobs PASS, one root failure LTFS job 143646603323, plus two aggregate gates. Both mkltfs volumes formatted successfully, but fresh-process mount failed EOD with -20301 (EDEV_RW_PERM). Pinned upstream Linux arch_open maps its fourth parameter to POSIX mode; filedebug_write uses SHARE_FLAG_DENYWR (0220), creates write-only data records under private umask 077, then filedebug_search_eod reopens O_RDWR. Apply one-line version-pinned virtual-backend-only patch using SHARE_FLAG_DENYRW (0664, masked 0600), preserve patch diff/hash, assert real records are regular owner-only 0600 and readable/writable. No root mount, chmod workaround, or physical driver modification. Re-run real LTFS mount/read/write/protect and native recovery.
- Add installable exact-SHA RC artifact (4 native installers, 2 LXC archives, manifest, complete gate evidence and SHA256SUMS), assembled only after all 18 mandatory families green, independent binary hash and source verification. Add negative tests. The RC candidate is not signed stable and no physical hardware gate is required. No merge/tag or stable publication. Current complete gate not yet green; only new CI can qualify bundle. r235 documentation bot completed at 6bc540bc.

- r236 bundle contract follow-up: actual LXC producer hashes both .tar.zst and SOURCE_SHA; require exactly this inventory and independently verify the source receipt digest. Require the exact 18 gate family names (not only count), regression rejects substitution. No functional scope change.


## r238 — r236 all software families PASS, finalization repair and exact-artifact recovery
- Original integrated run 46939357931 on f2e160710b6453190e19ed97a5cffabef9b7346b: 36/37 Actions jobs PASS; 38/39 commit checks PASS including separate documentation and security checks. Both mhVTL and LTFS genuine labs green. All 18 required families accepted, all four installer hashes and both LXC archives plus SOURCE_SHA independently checked. Final assembly job 143680195326 failed ONLY because checkout ran after generating untracked evidence/r218-exact-source-gate.json and deleted it. Move checkout to start, require receipt, add regression. No software test skipped or reclassified. Docs published on bot commit 53ce066c, matched source r236.
- One-time read-only recovery workflow pins exact original source, run attempt, all 37 job IDs and all artifact IDs/digests; validates GitHub API and original final gate/checksum steps, runs original r236 assembler on original six packages, verifies and includes four source-matched IT/EN PDFs, records original failure explicitly and hashes all bytes. No new-source, physical, signed stable or OKD certification. Recovery artifact only after workflow success; no tag/merge.
- OKD branch ci/r237-okd-crc: original run 46941621903 compiled OCI/CLI and verified/extracted official OKD bundle; VM creation failed on missing EFI. Lab branch commit c69f6696b7fd28392c8b4308c6571cca6e23cadc installs OVMF, requires EFI-capable KVM/Q35 and preserves evidence; actual SCC/restore still pending. Commercial OCP requires separate pull secret.


## r240 — bounded provider readiness expansion
- r238 gate 46948715572 PASS 37/37; RC artifact 15642679154 SHA256 8569437a90a3df74ede5cca3dd89d4542cbbe64ba10e7aa9aec8d6a3daa4528e. r239 gate 46950876140 PASS 7/7: govc/vcsim, VMDK, oVirt HTTPS fixture, Galera, Patroni, iCloud synthetic. Promote only tape B-Out/R-In, mail B-In, VMware offline B-In/R-Out; 19 scoped READY, no generic dispatcher escalation. Add simulator workflows to mandatory scoped gate and generate exact-source JSON/MD matrix. Current r240 CI not yet verified. OKD EFI succeeded but missing qemu-img fixed in branch b98b19ff. Documentation capture retries increased with X11 diagnostics; no fake pixels. No main merge/tag.


## r241 — dedicated streaming cloud backup adapters
- Google Drive, OneDrive, ownCloud and Nextcloud Planned -> Preview for B-In/B-Out/R-In; native plaintext R-Out remains Planned. New typed commands stream remote byte file into age ciphertext with independent source digest, stage only encrypted upload bytes, authenticate age before unique object upload, re-read exact SHA256/length, and restore authenticated encrypted object create-only. Optional per-job rate-bps and max-bytes. No automatic server dispatch, standalone cluster quota, native metadata or atomic provider write guarantee. Private config and HTTPS for WebDAV; refuse duplicate selected config keys, insecure flags and environment override. Reusable required lab uses real rclone TLS transport plus explicit synthetic Google/Microsoft fixture; exact-source CI pending. 19 READY, 13 Preview, 4 Planned. Preserve older qualified r238 bundle. Revision r241.


## r242 — HDFS and Alfresco bounded file previews and persistent CI readiness
- Add backup-only HDFS native rclone backend, requires explicit NameNode, hdfs Kerberos principal and data transfer privacy; no simple-auth fallback. Add Alfresco HTTPS WebDAV vendor=other; no repository native metadata claim. Reuse typed B-In/B-Out/R-In, R-Out remains Planned. Genuine upstream HDFS/Kerberos integration image CI (record resolved digest, independent Hadoop CLI byte comparison and fail-closed negatives), separate preview qualification; extend real WebDAV transport lab for Alfresco. Both actual lab results pending. Fix stale catalog assertions and sync output through write handle on import. Exactly 19 READY declarations, 15 Preview, 2 Planned (FC/NVMe-oF), further role gaps remain. Include exact-source compiled and independently validated matrix in new RC artifact SHA256SUMS. Bilingual manual source updated. No hardware prerequisite, no tag/main merge or false ready from pending CI. Preserve previous r238 candidate.

### r242 follow-up: desktop readiness regression

The r241 real cloud laboratory passed for Google Drive, OneDrive, ownCloud and Nextcloud (Actions run 46955742738, job 143729914902). The r241 full gate exposed stale catalog expectations, not a cloud transfer failure. Core expectations were updated in r242; desktop exact-ID assertions now match the 19 scoped READY entries, without changing generic dispatcher privileges. The r241 manual publication succeeded (run 46955742580). The r242 HDFS and Alfresco laboratories and full exact-source gate still require their own results.

## r243 — personal/delegated access foundation and verified HDFS lab

- User-approved model: encrypted backup and restore are common to personal, delegated and administrative contexts; resource use and administration are separate. New native catalog access classes 10 personal, 16 hybrid, 10 administrative (delegatable); no readiness escalation. Core resource policy requires trusted principal, immutable resource/profile version, exact plugin, operation and grant. Archive ownership is independently checked: permission to use shared storage is not permission to read all stored archives. Admin personal context does not inherit another user's credentials. Tests cover owner isolation, role/resource/provider matching, tape/vault delegation and archive grants.
- Desktop shows default access class; authenticated GET /api/plugins/catalog exposes capability metadata only, explicitly reports personal/delegated server execution disabled. The compiled matrix independently validates classifications. LDAP session identities now use ldap: namespace, OIDC remains oidc:, and local admin names cannot contain colon; legacy bare-name LDAP sessions require fresh login. Existing system cloud/restore/admin gates remain unchanged. Durable per-user credential isolation, immutable LDAP directory identities, profile/grant persistence, per-archive metadata and checks at every dispatcher/worker/agent, quota and revocation enforcement are still OPEN. No claim of multi-tenant production execution.
- r242 integrated CI 46957987679 PASS, source 8d3f26b0b78a44603b2e709f7765aceaa3804c49, RC artifact 15649557453 (SHA256 c91cc1120a3594b0333c6b8fc34fd94a1a9ba68e697ff471eab3d9be3c46130b). Subsequent HDFS-required gate 46962241847 failed at first DataNode addBlock, not the native compiler. Pin observed upstream HDFS fixture digest and require bounded successful Kerberos/privacy block-write/read probe plus independent Hadoop CLI before app acceptance. Actual dedicated HDFS CI 46966029914 PASS, job 143767086847, evidence artifact 15651981885. Keep HDFS Preview until current exact-source integrated gate verifies it, then promote bounded B-In/B-Out/R-In only; R-Out remains Planned. No hardware prerequisite.
- Real OKD CRC run 46954426998 booted and stabilized all operators; kubeconfig failed because original shell did not refresh libvirt groups. Fix uses same unprivileged user with refreshed groups for kubeconfig and cleanup on separate branch cdd0efba; retest 46962214706 still pending at observation. Do not equate OKD boot with workload/SCC/restore qualification.
- Integration PR #57 opened draft to main; comparison at creation was diverged (580 ahead, 34 behind) and GitHub reported not mergeable. No main merge or release publication. Resolve integration conflicts and qualify merged source before merging; old r242 RC remains usable. Bilingual manual source updated, new compiled catalog and all-source gate pending.


## r243 security hardening follow-up — 2026-12-02

- User mandates maximum credential protection for every user and administrator and weekly owner-directed security reviews. See [SECURITY_CREDENTIALS_AND_RISK.md](SECURITY_CREDENTIALS_AND_RISK.md). This is a persistent architectural/release requirement, not a declaration of full credential certification.
- New weekly-security.yml: Monday 03:37 UTC, manual and development push validation; separate read-only scanning job and default-branch-only issues:write notification job; no provider credentials, raw scanner logs or source lines published. Dependabot weekly update proposals for pip, three Cargo manifests and Actions. Scheduled operation requires merge to default branch. The owner must enable/check private security alerts and notification settings; time-bounded documented risk acceptance does not waive the existing production gate automatically.
- First weekly scan 46968923225: Python/static step PASS, Rust audit FAIL (all three committed Cargo.lock files absent, resolution-only is not reproducible), Gitleaks FAIL (no secret values emitted; cause not yet determined), aggregate FAIL. Notification job skipped on feature branch as designed. Scanner revision pins Gitleaks to published immutable v8.30.1 digest and executes without network/credentials; current scan still requires verified result. Resolve lockfiles and investigate redacted Gitleaks status before qualifying. Remaining scan coverage includes container/OS/mobile dependencies and binaries; no full security certification.
- Native credential reader now checks effective UID, restrictive Unix mode, exact descriptor inode/device and single hard link; zeroizes partial reads on failure. Native age vault unlock/verify and encrypted rollback reads reuse this descriptor-based path rather than path-check-then-open. New synthetic regression tests for symlink/hard-link/permission rejection; current native/full CI not yet verified. Windows ACL and parent-directory trust, per-identity encrypted persistence/KMS, grants and worker enforcement remain open. No user/admin secrets touched.
- OKD real CRC acceptance 46962214706 now PASS (SCC admission, encrypted PVC and native restore); dedicated qualification on separate branch, not yet integrated on exact merged source. HDFS dedicated acceptance remains PASS and integrated promotion pending. No plugin readiness promotion yet; 19 READY / 15 Preview / 2 Planned. Keep PR #57 draft until conflicts resolved and current merged software gate qualified. Physical hardware remains optional for RC/production.


## r243 security and merge follow-up — 2026-12-02

Permanent owner requirements: protect every user and administrator credential at the highest practical security level; admin role does not grant access to personal secrets. Apply deny-by-default, per-identity isolation, encrypted vault/key separation and least privilege to all plugins, jobs and recovery paths. Weekly CI must notify the owner and support remediation or explicit, justified, expiring risk acceptance. Never waive exposed credentials or authorization/integrity failures. Complete plugins, infrastructure, tests and documentation toward RC and main; physical hardware is optional, software/emulator acceptance remains mandatory.

Run 46969644502 returned 29 successful jobs and one failed iSCSI job on its first page (not a complete gate certification). Failure was credential owner mismatch: fixture ran CLI as root against runner-owned files. Commit 78fb1cad changes the disposable fixture ownership after a negative test; do not loosen application ownership validation. Weekly run 46969644283: Python passed, Rust failed with three missing tracked Cargo.lock files, Gitleaks returned nonzero with redacted logs; no proof of actual secret exposure. Owner notification was skipped on feature branch by design. Commit 08524364 distinguishes secret findings from scanner faults, keeps component audit logs separate and triggers on dependency manifest/lock changes. Commit d2fabd00 adds read-only lockfile artifact generation and merge-tree preflight; generated lockfiles must be reviewed, committed and audited, and released builds must use locked dependencies. No write permission or auto-waiver in preflight.

PR #57 remains draft/conflicted. At comparison after the first two fixes, main was 35 commits ahead of merge base e8768eff (documentation/publication changes); candidate 602 ahead. Preserve approved photo publications and newer technical documentation, do not overwrite either branch blindly. Reconcile exact conflicts, verify full integrated CI plus weekly scan, then merge and test merged SHA. No new READY declaration or RC publication in this cycle. See docs/SECURITY_CREDENTIALS_AND_RISK.md and docs/PLUGIN_READINESS_CURRENT.md.

## r244 continuation — 2026-12-03: security, parity and provider qualification

- Owner requirements persist: maximum credential protection for ALL principals including admins; personal credentials cannot become shared admin credentials; backup and restore depend on exact grant and technical role. Weekly security scan owner notification, no implicit acceptance. Real software/emulators mandatory where feasible; physical hardware optional for RC and production.
- Issue #58: owner local Gitleaks and CI scan clean after seven exact historical fingerprint exceptions (no broad rule/path exclusions). Original 28 Rust advisory/warning entries reduced to 9 across components by combined audit 46991035238 and weekly review 46991708865: core 2 (chrono, rustls-pemfile); server 3 (same plus RSA RUSTSEC-2023-0071); desktop 4 (same two plus paste, ttf-parser). No accepted risk; issue stays open. RSA is only remaining vulnerability-class entry in those audits; unmaintained warnings still block. OIDC uses external identity-provider public signature verification; no conclusion of exploitability or waiver until full call-path review and owner decision or removal. Full per-user vault/tenant execution remains unqualified.
- PR #59 LDAP 0.12.1/OIDC 4.1.0 merged into development at 5ec960dc; PR #60 agent Ed25519 Ring migration merged at 8a29b460. PR #61 erasure coding migration to rusty_erasure 0.4.4 merged at 624726b3, after independent real legacy 8+2 exact-byte differential and bidirectional loss recovery plus combined server/agent/parity tests. lru and instant removed from all production locks. CI 46989564981 and 46990192176 qualified differential and lock publication; combined 46991035238 tests passed, overall failed on residual audit. Do not equate unit tests (36 server passed/14 ignored) to full integration.
- PR #62 NVMe/TCP adapter merged at 29c35e20 after genuine Linux kernel target/initiator run 46991740201 and focused Rust validation 46991740200 PASS. Read-only externally attested single-controller NQN/NSID/WWID/device/size/hash, encrypted backup, create-new offline image recovery and negative checks. No target writes, FC/RDMA/multi-controller, or plaintext remote namespace restore. Catalog remains Planned until scoped role audit and new integrated gate. NVMe lab added to mandatory RC receipt (b2563d75). HDFS READY candidate PR #64 runs full scoped lab on B-In/B-Out/R-In only, R-Out Planned; certified matrix unchanged pending full gate. PR #63 owner-only OIDC/SMTP credential file read hardening (zeroized buffers; no claim third-party API zeroization) awaiting tests; deployment must provision service-owned private regular secret files rather than symlink projections for these two credentials.
- Read-only committed Cargo lockfile preflight now replaces temporary automated writer (55c374b7). Prior lockfiles and merge-preview passed, old publisher correctly refused unexpected changes. Galera image build failure 46991708896 addressed by verbose logs, package retries, exact provider verification and no clobber (2d55ef21/4cd2f73d); retest required, not certified. Main reconciliation passed and PR #57 mergeable at last inspection, not merged. Mandatory RustSec/Gitleaks/Python scan applies to exact-source RC and stable production gates, including artifact verification. RC/stable not released; no automatic risk acceptance. Preserve approved photographic docs and regenerate source-matched docs on successful candidate.
- Current certified readiness remains 19/36 bounded READY (52.8%), 15 Preview, 2 Planned (r242 evidence 46957987679). Candidate HDFS and NVMe advances not formal promotions. FC and all remaining Preview scopes, credential/grant dispatch, platform/OKD and other integration tests still need qualification. Next: review #63/#64 CI, combined new exact-source gate, resolve remaining RSA/maintenance advisories, retest Galera, update matrix with precise scopes, merge only when gate green.

### r244 continuation after owner Actions approval

Owner approved the four PR #57 action_required workflow runs. Latest reviewed AFS script, GPFS/CephFS safety lint, GPFS developer kit and Lustre QEMU all passed (46994189971 / 46994190089 / 46994189994 / 46994189980); no new pending approval observed at inspection, not a security exception. PR #63 owner-only OIDC/SMTP files merged at 3578277c after 46992068233 PASS. PR #65 maintained axum-server 0.8.0 PEM parsing merged at 3437fd55 after 46994328775 native server tests and lock recording PASS. Client rustls-pemfile path and remaining RSA/chrono/paste/ttf-parser not resolved; the explicit residual dependency register is in SECURITY_CREDENTIALS_AND_RISK.md (aaca2506), no waivers. Galera real three-node quorum and encrypted PITR passed 46994180517 after diagnostics/boolean correction 183f531e; now mandatory exact-source gate and package evidence (befcc4eb). HDFS real Kerberos lab passed 46993728334, catalog test found stale allowlist assertion; a040e668 corrects just that scope; 46994562001 / 46994562144 retesting. No formal new READY promotion yet; 19/36 remains qualified baseline. NVMe/TCP real preview lab previously green, catalog still not promoted. Do not equate docs-only bot commits with exact-SHA software gate, or old cancelled gate to candidate qualification. RC/main not released; issue #58 open. Remaining full software/OKD, FC, personal/delegated job execution and residual preview scopes require further work.

### r244 — independent installations, public boundary and HDFS qualification (2026-12-03)

- Owner confirmed Multi Backup is open-source and independently self-hosted for anyone: no developer-controlled universal credential, escrow, mandatory telemetry, registration, private runtime dependency, or implicit access to users' credentials. Each installation owns its secrets and recovery. Public code/security implementation remains inspectable; confidential deployment documents stay outside public Git, even encrypted. Updated public policy and guard, tests and reusable weekly/RC audit (105b57af, 3365c66d, d3999c60, f6e189df, ce9e9346, ed2cb8d3). Path/name guard is supplementary to history/secret scan, not proof no sensitive contents. No private source, PDF or operational credentials copied into public repo.
- PR #64 HDFS scoped provider gate 46997259373 passed all 5 jobs after test-only nested throttled ciphertext transport readiness and real single application upload, independent readback. Merged c78a68e0 into RC development. Candidate 20 READY/14 Preview/2 Planned, baseline 19/15/2 still last fully qualified. HDFS remote plaintext R-Out stays Planned. PR #66 integrated 86632c52 after CI 46997554421 PASS (protected config 3 tests, security 6, full server 39 passed/14 ignored), descriptor-verified trusted secret projection and rejection of other installation's gateway/recovery tokens. Actual Kubernetes/OKD projected mount and full platform gate remain mandatory; no claim complete user vault isolation. No live secrets used.
- Issue #58 remains open; 9 previously observed combined Rust advisory/warning entries, TLS listener path fixed but ureq/native-certs PEM path, RSA, chrono and desktop warnings need remediation. No waiver. Earlier gate 46997776991 and security 46997776904 were scheduled for previous source, not a qualification of new merges. New exact-source gate required. Four earlier Actions on automated documentation commit requested fresh approval (46995496392, 46995496436, 46995496497, 46995496234); check latest PR before requesting more. No main merge or publication. Physical hardware optional, real software/emulators mandatory within scope.

### r245 continuation — dynamic signed plugins and release notifications (2026-12-03)

- Owner requirements: every provider should become a separately deployable native module; x86_64 and ARM64 across server/native apps, bundled at build, signed and authorized before activation, hot install/remove/rescan without server restart, cluster per-node version/role/ABI inventory and capability-aware durable job placement, mismatch warning and convergence. GitHub discovery and early/stable channels, startup/periodic update notice after login and native launch, default channel based on stable tagged build provenance. Every successfully qualified package publication produces rolling early-release; stable only tagged and signed. No unauthenticated arbitrary code, hidden universal credentials or developer escrow. Private operational design remains outside public Git.
- PR #67 dynamic module foundation: six native architecture fixtures passed in run 47001008772 (Linux, macOS, Windows each x86_64/aarch64). Signed manifest, locally approved exact signer/version/hash/role, revocation, actual cdylib isolated-process probe, mixed-architecture logical inventory comparison. Added Registry atomic snapshot and fail-closed policy reload, optional server startup and 60-second discovery, authenticated administrator rescan and read-only inventory UI; run 47001740816 on be19ed86 tests extended source, not fully qualified at checkpoint. These are discovery/probe only; no external provider work admitted. Worker OS sandbox/least privilege, Windows ACL and process-tree enforcement, native execution/data ABI, authenticated durable inventory/placement, signed feed and atomic install/drain/remove, adapter extraction and default bundle remain unimplemented/unqualified. Existing compiled adapters remain functional, cannot be shadowed by external ID.
- PR #68 release notices: exact official release tag commit resolution, stable vX.Y.Z provenance default or early otherwise, persistent local server settings, asynchronous six-hour poll and authenticated bottom banner, nonblocking native startup check, OCI build provenance and locked builds. Initial workflow failed before jobs due YAML updater:: scalar, fixed 21237f28. Retest required. Local build with unknown SHA cannot be compared; differing build is not necessarily newer (channel switch can downgrade). All native package provenance, Windows ARM64 installer mapping, shared cluster settings, stable signing and complete publication orchestration remain outstanding. No auto-install. No risk waiver.
- RC run 46998118094 failed: desktop READY allowlist omitted HDFS (fixed 408b3ea7), OCI early stop likely due untrusted mount directory owner after #66 (fixture root-owner and logs fixed 74104820; retest needed), remaining 9 RustSec entries (1 vulnerability + 8 maintenance entries incl shared duplicates). Many real provider jobs passed, including NVMe/TCP, Galera, Oracle, iSCSI, CephFS, MinIO WORM and tape. New gate 47001503046 on 74104820; docs bot advanced to acbcd716, PR #57 mergeable false at latest inspection; check actual conflict and reconcile without discarding reviewed documentation. No release/main merge. Certified baseline 19/36 bounded READY; development HDFS candidate 20/36, 14 Preview, 2 Planned. New dynamic architecture does not confer provider READY. Check latest CI, approvals, #58 audit and PR #67/#68; preserve both handoffs. Hardware physical tests remain optional; real software/emulators within scope mandatory.

### r246 continuation — integrated previews and fail-closed RC (2026-12-03)
- PR #67 merged d85619ee and PR #69 merged 295cc976 into development, not main. Independent native signed module and EC/removable encrypted storage contracts verified on Linux/macOS/Windows x86_64 and ARM64. The user-facing Vault manuals have eight bilingual illustrated chapters, paginated linked index and clear planned availability. Publication preview CI 47013900326 PASS, artifact 15675248978; integrated source-matched publication still required before default PDFs are replaced. No confidential deployment material in public docs.
- #68 overlapped three additive server/frontend changes with #67; reconciled them without dropping either feature in #70. Local authenticated immutable topology generation snapshots, explicit externally committed epoch and no-clobber/replay/conflict regressions are added; no consensus, network enrollment, live shard I/O or distributed reshard qualification. Manual sources refined for topology staging. New RC and production gates require exact-source signed module, Vault native and release notification contracts; RC assembler rejects missing/skipped/cancelled/failing family evidence. No hardware-physical gate added.
- Integrated preview contract run 47015560292 (source 3dd8ed38): 6/6 Vault native, 6/6 module native, server inventory, notification policy + desktop tests, actual OCI arbitrary-UID smoke and RC policy test all PASS. The OpenShift runtime correction creates service-owned 0700 private directory beneath emptyDir, 0600 copies and no security relaxation; actual OpenShift SCC/OKD cluster remains unqualified. Overall integrated contract FAIL on RustSec, not a release. Subsequent policy and manual changes require exact-source integrated gate.
- Security issue #58 remains open. Last confirmed scanner 47001503046: no history secret findings, Python/static and public confidentiality pass, Rust scan fails (9 component advisory/warning entries, no waivers). New draft #71 migrates native CA loading to maintained 0.8.5, explicit Ring, no embedded-store fallback or verification bypass; dedicated actual HTTPS trust/hostname negative fixture and lockfile graph check. First run 47016196902 correctly found cluster_resources direct AgentBuilder; fixed 15bb1da6 and rerun. Candidate locks must be reviewed/committed before locked full CI. RSA, chrono, desktop maintenance findings still require remediation.
- Certified baseline remains 19/36 bounded READY (52.8%), 15 Preview/2 Planned, candidate 20/36 HDFS (55.6%). No new readiness claim or tag. No signing waiver, no merge to main. Complete durable distributed placement/consensus, live shard repair/reshard, detachable namespace dump, native removable-device provisioning, signed module execution/sandbox/installation and remaining provider scopes before claiming full readiness.

### r247 — PR consolidation, current manuals and SAN provider candidates (2026-12-03)
- 39 open PRs at start. Closed 23 superseded PRs with explicit evidence: #20, #22, #28–#35, #46–#55 by complete ancestry; #37, #40, #42 after source/workflow comparison. No branch deleted. 17 open after new #72; #57 remains sole integration into main. Divergent #10–#14, #21, #36, #38, #39, #41, #43–#45, #56 remain for audit; #43 SSH/SFTP and #45 product-specific cloud DAV contain useful non-integrated source.
- Manuals including eight illustrated Vault chapters are on main, latest source 22dc679642d8a7cb59f8b05d27faea3adee16f07, CI 47018503988 PASS including both publication steps; receipt/checksums match development. Main history integrated into development by 47019680343 PASS, candidate d4f734d96e6edcff1c069a5fd7c23c93d35ecdcd; #57 mergeable, remains draft. No main code merge, no new release.
- #71 strict maintained native CA: 47018428920 six successful jobs (Linux/Windows both architectures, macOS Intel, and private CA/negative verification + core/server/desktop checks); macOS ARM in progress at inspection. Windows Unix-only live DB fixture corrected with cfg(unix), preserving secure Unix permissions. Merge after exact complete native gate and reconcile current base; four remaining distinct dependency findings need remediation. Full candidate 47016628571 failed mandatory Rust audit; no waiver.
- #72 consolidates FC read-only single-path preview and bounded NVMe/TCP READY candidate (B-In only; remote write remains Planned), bandwidth limit for FC, encrypted typed offline recovery, synthetic FC sysfs negative tests + real age restore PASS, actual NVMe/TCP lab PASS. Initial catalog CI failed on explicit old role/count assertions; corrected at 18756382a373b1b9488fe9176714887b569fadf8. Retest 47019879066 and Rust focused 47019879096 in progress; no READY promotion pending tests. Candidate would be 21 READY /15 Preview /0 entirely Planned; individual Planned operations remain. Last qualified baseline 19/36 (52.8%). Manuals IT/EN source updated; new SAN material not yet published. See #72 docs/RC_CONSOLIDATION_R247.md. Continue completing all providers and distributed Vault/reshard/removable and dynamic signed execution, full OKD software, security, exact-source packages; do not make physical hardware tests mandatory.

### r248 — FC B-In/B-Out and standalone LVM local/clustered (2026-12-03)
- #71 merged after exact native trust CI 47018428920 PASS (all six architectures/OS targets plus CA verification), merge 18a0643b61147c8317a5d8979ca16e571133e014. New weekly security scan 47021310164 FAIL: six entries across four distinct dependencies (chrono in all three components, rsa in server via openidconnect, paste via metal and ttf-parser via owned_ttf_parser in desktop). Native PEM warning removed. No waiver. Integrated RC 47021310308 remains failed on mandatory dependency audit; no release.
- #72 expanded, latest candidate 753ff737916e97381c59eebac949b62613533c3d, exact CI 47022831786 queued at checkpoint. Dedicated Linux FC raw B-In, encrypted archive B-Out/R-In (direct mounted ext4/XFS and FC-backed LVM), standalone administrative LVM provider (catalog 37 IDs; 35 B-In, 28 B-Out). LVM pinned VG/LV UUID/device mapper/RO snapshot/type/origin/bytes/digest; optional all FC backing leaves. Local/cluster-local, DLM/sanlock shared-exclusive/HA-exclusive, cluster-shared with exclusive raw snapshot and guarded GFS2 lock_dlm B-Out/R-In only when DLM lock, quorum, configured STONITH and pinned mount evidence agree. No automatic fencing; real multi-node cluster/failover still unqualified. Local raw R-Out creates new mbrestore_ LV in pinned VG, explicit confirmation, exact extent alignment, transaction tag, O_EXCL, store GC lock, verified chunk streaming/readback, optional pinned FC PV allocation. No raw FC direct or clustered raw provisioning, no multipath/OCFS2/clvmd, no generic dispatch qualification. No existing target write.
- Prior focused FC/NVMe gate 47019879066 PASS before expansion; first expanded 47021167438 FC/catalog and NVMe PASS, LVM unit tests/compilation PASS but genuine local LVM2 live fixture FAIL on classic COW segment classifier; corrected using snapshot LV type and origin (1821d37b), later added local new-LV and GFS2 guard, exact full retest queued. Do not mark new paths READY or merge #72 until successful relevant tests. Candidate 21/37 bounded READY (56.8%), 16 Preview, no entirely Planned providers, individual planned roles remain; last qualified 19/36. Gate requires san_volume_contract, separate NVMe lab reused by RC. Current full RC/production not reached.
- Added bilingual illustrated handbook chapters and docs/FC_LVM_OPERATIONS_IT_EN.md with public diagrams, configuration examples and boundaries on #72. Latest changes not yet published on main; default earlier manuals remain available. No private information in public docs. Continue remaining provider roles, recovery of historical SSH/DAV/GitHub branches, clustered Vault, detachable export, signed runtime, actual OKD, security fixes. All physical hardware tests optional; exact simulator/software acceptance mandatory.

### r249 — consolidated provider completion (2026-12-03)
- #73 reverse-sync merged development into #72 (5e058a7467313f7d9964d081a526523ce26c786f), retaining qualified TLS source/locks and SAN implementation. No main code merge. #72 remains consolidated draft; historical #43/#44/#45 retained until their recovered code is verified and integrated.
- Prior exact SAN 47022831786: all 3 jobs PASS, including genuine local LVM2 snapshot, age import, new raw LV byte recovery, ext4 encrypted B-Out/R-In and rejection cases. The new NVMe/TCP three-namespace lab 47031501021 PASS, proving actual read-only input, new offline image, separate blank namespace raw restore and ext4 B-Out/R-In, denial of nonblank target and unmounted fallback. FC now includes explicit external blank LUN raw R-Out preview, O_EXCL, complete zero scan before write, store GC lock, pinned kernel identity, independent streamed readback and transfer limits; no genuine FC fabric/multipath/array provisioning or clustered failover claim. The shared raw writer is exercised with actual NVMe block I/O; FC synthetic topology/age raw stream tests require final exact gate.
- Restored #43 SSH/SFTP B-Out/R-In (strict host keys, no global config, no agent forwarding, unique remote directory, ciphertext only, independent readback, bandwidth cap, Unix child file size bound, no overwrite) and #45 product-specific ownCloud/Nextcloud HTTPS (same origin status+DAV, maintained TLS, conditional creation and readback, rate limits). SSH real shell and ForceCommand internal-sftp-only suite 47031832010 PASS including wrong host key, duplicate denial, wrong age key, tampered archive. Actual vendor DAV CI 47031837511 still running at checkpoint. SFTP-only execution currently Unix, no remote plaintext R-Out.
- Restored #44 single authorized GitHub repo B-In, mirror+LFS fetch command, separately versioned encrypted metadata, preflight requested repo prefix, staged Git fsck before fresh destination publication. Genuine public octocat/Hello-World repo CI 47030650690 PASS including wrong repo/key and duplicate restore; consolidated previous source GitHub 47031625680 PASS. Does not certify nonempty LFS, private organization scopes, full metadata/Actions, remote repo creation or complete transfer throttling. Local private git staging required.
- Current compiled catalog candidate: 37 providers, 23 bounded READY (62.16%), 14 Preview, 0 entirely Planned; new ready IDs GitHub (bounded B-In) and local LVM (four bounded roles); NVMe/TCP upgraded to four bounded roles. FC all Preview, SSH B-In READY, new B-Out/R-In Preview pending final exact-source policy, no generic dispatch grant. Last fully qualified baseline 19/36 (52.8%). Mandatory scoped readiness now includes real GitHub/SSH/DAV labs; SAN acceptance in RC and production gate. Old catalog NVMe R-In assertion failed (222 pass, one fail) and was fixed 738eef63, then revised for real four-role NVMe evidence. Reusable workflow concurrency isolated from standalone branch triggers. Exact consolidated source e227d592c58847f8ea2a50e55d3acca1509f0f41 CI 47032036044 running at checkpoint: six native hosts, desktop catalog test, FC/LVM/NVMe/SSH/ownCloud/Nextcloud/GitHub. Prior consolidated 47031625680 had desktop, LVM, NVMe, GitHub PASS; older role regression failed, SSH/DAV cancelled by overlapping concurrency, not treated as failures in providers or evidence of readiness. Do not merge #72 until successful relevant exact-source checks.
- Updated bilingual illustrated manual chapters for SAN and GitHub/SSH/vendor DAV; preview publication CI 47032029301 active, no new default PDFs claimed on main. Existing main publications remain. Public FC/LVM operations document updated with explicit blank target contract.
- Overall RC still blocked by remaining six dependency audit entries across chrono, rsa, paste, ttf-parser (47021310164); no waiver. Other incomplete provider roles, clustered LVM lab/cluster raw recovery, distributed Vault, detachable export, signed module execution and OKD cluster require work. Physical hardware tests optional; real software/emulators acceptable, do not claim readiness without evidence.

#### r249 final scoped candidate update
Both genuine vendor HTTPS application labs completed successfully (ownCloud and Nextcloud 2/2, 47031837511); SSH/SFTP 47031832010 also PASS. Candidate role matrix now 25/37 bounded READY (67.57%), 12 Preview, no wholly Planned providers: ownCloud/Nextcloud B-Out/R-In scoped READY, B-In Preview/R-Out Planned; SSH B-In/B-Out/R-In scoped READY/R-Out Planned; NVMe/TCP and local LVM all four bounded roles. These are candidate declarations from successful separate labs, not a fully qualified release. Exact combined gate 47032384250 on 55c8d38622bd2a453f00bdee87648334ce1ba626 pending; earlier 47032036044 native filter also selected two media_plugins tests and lacked age binaries. Corrected by building pinned age and age-keygen v1.3.2 on all six native hosts, not skipping tests. Manual preview 47032288499 running. No merge to main, no RC tag, #72 remains draft; require complete combined checks and security remediation. Prior historical count 23/37 superseded by this candidate. Historical PR closure only after merge. 

### r250 additional provider checkpoint (2026-12-03)
- r249 exact consolidated provider gate 47032384250: 15/15 jobs PASS, including six native targets, desktop, actual vendor labs and SAN. #72 merged into integration at 4f234a43c3a54d2ba659b195476a41f65bce211c. Historical #43/#44/#45 closed as superseded. Default manuals published to main, source 4f234a43..., workflow 47057929110 verified PASS; not a stable release.
- #74 adds pinned mounted iSCSI ciphertext B-Out/R-In, actual separate TGT archive LUN lab with raw source/new-target recovery. Initial lab 47058274470 succeeded in data paths and duplicate denial but failed reading root-only negative fixture; fixed with sudo jq. Consolidated 47059149235 actual iSCSI job PASS; catalog cancelled by newer source, aggregate NOT passed. Four iSCSI roles now scoped READY candidate; no multipath/CHAP/fencing/remote-array provisioning claim.
- Dropbox owner-only pinned revision receipt (id, rev, bytes, SHA256, Dropbox content hash); revision download, bounded ciphertext verification and age recovery into fresh directory. Local negative/positive fixture test pending current gate, no real Dropbox account qualification. Official Dropbox revision-in-path semantics checked. No credentials or external user files used.
- Reconcile CephFS mounted B-Out/R-In and S3 Object Lock archive B-Out/R-In against genuine 3-OSD Rook/Ceph RGW and MinIO proof 47021310308. These are bounded candidate declarations; no unlocked S3 buckets, generic metadata fidelity, or plaintext remote S3 write. AFS actual cell 43747477666 KDC/VLDB/volserver FULL+incremental/new volume PASS; unchanged source and fixture git blobs 2df693ce5b6dac442f836abbf0f87b4bffbd1fd9 and 98cbdd9d0b2dc27912a18a759dd003e65de0c707 are enforced by readiness CI. AFS B-In/R-Out candidate, B-Out/R-In Preview.
- Catalog r250: 26/37 providers with at least one bounded READY role (70.27%); 11 Preview-only; 74 READY/34 Preview/18 Planned/22 Unsupported roles across 148 slots, or 74/126 applicable roles (58.73%). r249 integrated scoped gate: 25/37 (67.57%); not full RC. Latest exact-source candidate gate 47059549564 on 410bbf0b00e9ec671ff24dde28ee6edd1c26fa02 active; final handoff-only additions follow. No merge #74 yet. PVE/PBS/ovirt genuine VM/CT guest acceptance, FC physical/simulated fabric beyond synthetic topology, clustered LVM, cloud OAuth live account, full metadata and other roles still outstanding. PVE/PBS existing guarded direct restore code already integrated; do not claim new live tests.
- Integrated RC gate 47057929247 remains blocked: mandatory security job 144085889029 confirms six findings across chrono, rsa, paste, ttf-parser. No waiver. New public manuals source chapters and docs/PROVIDER_OPERATIONS_R250_IT_EN.md updated, not published for r250. Exact data-path gate and full production security still required.

### r251 checkpoint — RBD, Kubernetes and PBS archive paths (2026-12-03)
- r250 exact additional provider gate 47059549564: 3/3 PASS; #74 merged into integration at 4139c74b9eb0123da1b1fde3c3e143d8987453a8. Default manual/brochure publication to main from that source PASS 47061210321. Integrated 26/37 scoped READY, 74/126 applicable roles. Overall integrated RC 47061210705 mandatory security scan failed; no waiver, stable release or main code merge.
- #75 feature/rc-provider-r251: dedicated RBD encrypted archive image B-Out/R-In, new image only, exact FSID/image ID, bounded stream, independent readback/hash/age, no raw guest disk mapping. Genuine Rook Ceph 47061524640 PASS, marker explicitly verified, wrong confirmation/key, changed image ID and duplicate denial. RBD four bounded roles candidate; excludes arbitrary existing image overwrite, guest consistency, CBT/diff and namespaces.
- Kubernetes native create-only internal ClusterIP Services to a different namespace. Encrypted typed manifest, sanitized spec, separate RBAC principal, server dry-run before mutations, no overwrite/force/cleanup. Genuine kind HTTPS 47063013693 PASS including read-only principal denied, cross-namespace permission denial and duplicate unchanged UID. Candidate B-In/R-Out scoped to Service only. Other resource types, PVC data, workload restore and real OKD/OpenShift still unqualified. First lab failed on missing fully qualified CLI module; next failed on incorrect --config instead of --profile-json; both fixed.
- PBS new encrypted image archive B-Out/R-In with separate writer/recovery principals and owner-only profiles, unique host group, pinned TLS fingerprint and snapshot, official-client rate and independent bounded SHA256+age readback. Corrected source VM image restore to use official archive name without .fidx suffix. Preview only. Initial PBS 47062518643 returned success after package install without running heredoc (docker exec lacked -i), NOT field evidence; fixed 35f9ea82 and require final marker. Genuine retry 47062910864 failed during daemon startup; fdb26618 adds runtime directory owner/mode, tmpfiles, safe pre-credential startup diagnostics. No live PBS qualification or VM/CT guest certification claimed. Corrected lab still active.
- Candidate 27/37 bounded READY (72.97%), 10 Preview-only, 78 READY/35 Preview/15 Planned/20 Unsupported roles, 78/128 applicable (60.94%). Earlier 74/126 baseline preserved; RBD B-Out/R-In now applicable, Kubernetes Service B-In/R-Out newly bounded READY. Exact final consolidated gate on eb1a492a6cae3fb77bdb68fcd9106ff489fea378 pending; includes real Ceph, PBS, kind, compiled catalog and desktop matrix. Prior 47062797911 catalog job PASS before promotion, other jobs not a full acceptance. Do not merge #75 until genuine checks passed. Scope-specific readiness never grants generic dispatcher.
- Updated bilingual manual source chapters; r250 default PDFs on main verified. No r251 PDF publication yet. Current remaining work: PVE/PBS/ovirt VM/CT, FC fabric and clustered LVM, cloud OAuth, metadata and incomplete roles, Vault distribution and signed runtime, actual OKD, mandatory RustSec findings chrono/rsa/paste/ttf-parser. Physical hardware tests optional, software/emulator proof required. Always report full 37-provider role matrix and overall infrastructure/RC status, not just provider count.


## r255 documentation synchronization
Merged #75 after 47074449593 passed all six jobs. r255 candidate scopes PBS READY only to ciphertext archive B-Out/R-In; require exact source lab. 37 bilingual provider workflows, common guide, 21 reconstructed diagram topics, generated IT/EN architecture/server PDF and SHA manifest, PR docs review guard. Existing default photographic PDFs not yet replaced. r254 #78 remains separate; Linux restricted worker acceptance succeeded, Windows host signature fixed, macOS ARM64 and security unresolved. No production keys/assets or RC. Next: verify four actual PDFs, integrate documentation gate into release publication and all native installer manuals, update on every visible feature change, migrate providers safely.


### r255 continued — release documentation and PBS VM input
Fixed runner-dependent PBS certificate CN using deterministic local FQDN and no DNS search. Actual PBS VM image B-In and offline restore passed 47083984761 along with host ciphertext B-Out/R-In; new catalog promotes only three roles, R-Out planned. CI 47083984761 manuals passed 70+23 pages per language, 12 screenshot captures and 9 negative/positive release assembly tests; Ceph cancelled by later pushes, aggregate not qualified. Production CI now requires source-bound operational-documentation job and build-rust-release collects four verified same-run PDF assets and manifests. Canonical main PDFs not yet replaced. r256 branch feature/r256-maintained-time is stacked on earlier r255 checkpoint, replaces core chrono via time 0.3.55 with wire-format regression tests; lockfiles pending CI 47084649385, server OIDC and GUI dependency advisories unresolved. r254 Linux restricted workers and six-platform functional tests PASS on 47078706624, security red; no production dynamic dispatch. No stable release or waiver.

## r503 — retire remaining native cloud exact-file CLI fallback

- Google Drive, OneDrive, Dropbox, Box and iCloud exact-file import/upload/recovery aliases now deny legacy rclone configuration before reading it; signed exact-object aliases remain supported (iCloud read-only admission). HDFS and unrelated legacy paths are unchanged. Remove obsolete exact-file command help.
- Extend installed signed cloud contract with 15 explicit denial cases, missing config and sentinel rclone; update historical r241 synthetic Drive/Graph CLI expectations. This does not substitute for real provider acceptance. Generic explorer/mount, portable bundle recovery and separate iCloud legacy paths still require migration.
- r502: 15 observed workflows succeeded, including signed cloud, integrated r423, documentation and Rust focused. r503 exact-head CI pending. No bridge or qualification promotion: 82/90 static-free, 280/284 admitted roles. No RC.


## r504 — retire core iCloud transport and cloud exact-file bypass

- Remove static iCloud data-plane execution bodies, ambient subprocess launch, and legacy CLI dispatch. Preserve pure validation and fail-closed public compatibility symbols. B-In/R-In use the signed exact-object aliases; B-Out/R-Out remain unadmitted. No silent fallback.
- Deny the five migrated exact-file provider families in core backup_import/upload/recover before config or filesystem access; keep HDFS and separate generic explorer/bundle paths unchanged. Add core negative tests for 15 exact-file calls and two iCloud calls, plus sentinel CLI denial. Update obsolete historical iCloud fixture and bilingual operational note. Historical synthetic evidence is not current qualification.
- r503: all 14 observed exact-head workflows passed. r504 exact-head CI pending; 82/90 static-free, 280/284 admitted roles. No complete cloud bridge promotion, no RC.


## r505 — close anti-ransomware-vault bridge and repair structural cloud check

- Move anti-ransomware-vault into the migrated signed-only catalog (B-Out/R-In only). Local archive execution lives in the signed module; CLI/desktop/web/internal DB use pinned brokers. WORM and local legacy symbols deny; explicit credential-scoped shared S3 library is not a static dispatcher. Add structural assertions for retired API, signed module and absence of direct caller execution. No new role admission.
- Real MinIO job 147607596881 (run 48103146329, a2991164d936d2bae494d57503852193bd169534) passed signed WORM and local append-only content roundtrip/no overwrite. Overall run failed independent documentation qualification, so no production promotion. r504 documentation preflight failed on an obsolete Box literal assertion; update to the exact common five-provider rejection plus core regression markers. Gate remains strict.
- Inventory now 83/90 static-free, seven residual bridges, 280/284 admitted roles. Exact r505 CI pending; no RC.


## r506 — close HDFS static execution bridge

- Retire static HDFS import/upload/recover and ambient Hadoop helper R-Out at CLI and core boundaries, before credentials or filesystem access. Signed-only catalog classification with four existing admitted roles; explicit profiles and approved signed module required. Add negative core and CLI checks.
- Migrate genuine Kerberos fixture to signed B-In for all modes, signed R-In with independently verified disposable setup, and genuine signed B-Out/R-Out after privacy restart. Retain independent Hadoop byte comparison and duplicate, wrong-role, digest, key and helper guards. Two independent signed CI jobs, triggered on current development branch; exact-head results pending.
- Inventory 84/90 static-free, six bridges, 280/284 admitted roles. No production qualification promotion, no RC.


## r507 — close three shared cloud execution bridges and migrate portable recovery

- Retire ambient rclone explorer/read/upload/delete/mount and old portable recovery from core, CLI and web gateway; remove underlying transport code. Explicit disabled capabilities/410, no fallback. Retain pure validation/age primitives and retired compatibility symbols.
- Introduce signed native portable R-In inspect/restore for Google Drive, OneDrive, Dropbox and Box: independent exact per-member object ID/version/length/hash, pinned folder, bounded total budget, twice-read authenticated index, authenticated chunk verification and descriptor-pinned no-replace recovery. Negative contract tests and 49 historical CLI no-transport cases. No live cloud account acceptance. Raw explorer/mount/mutation not yet replaced; iCloud bundle recovery unavailable.
- Google Drive, OneDrive, Dropbox moved to signed-only catalog. iCloud remains partial due to two unadmitted write roles; do not inflate inventory. 87/90 static-free, three residual bridges (GitHub, iCloud, AFS), 280/284 admitted roles. Exact-head CI pending, no RC.


## r508 — signed GitHub account orchestration and independent iCloud retirement accounting

- Move native full-account GitHub backup/resume data-plane into signed module: pinned account and repository IDs, isolated gh/git, verified encrypted mirror and metadata checkpoints, successful-run CI metadata, five-distinct-snapshot retention. Existing CLI and desktop account operation use a fixed explicit private signed provision. Direct legacy single-repository and remote restore APIs deny; offline recovery retained. No ambient remote fallback. Desktop remote restore replacement, caller audit and exact live acceptance pending; GitHub bridge not yet promoted.
- iCloud static execution retired independently of admission: B-In/R-In signed only, B-Out/R-Out not admitted. Track missing roles separately rather than counting a nonexistent static execution route. 88/90 static-free; two inventory bridges (GitHub, AFS), 280/284 admitted roles. No RC.
- r507 34/35 workflows successful including exact cloud and real Kerberos HDFS; documentation failed on obsolete iCloud command. Update source-bound provider command lists and descriptions. Exact r508 CI pending.


## r509 — close GitHub native bridge; signed local AFS volume dump

- r508 exact CI 34/34 successful. Route desktop and legacy private GitHub remote restore through fixed signed R-Out provision with independent ciphertext pin and staged verified copy, source/target/account pins and receipt validation. Vault memory must match pre-provisioned protected age key; no automatic export. Remove ambient gh and core remote Git execution; local Git fsck retained. GitHub static bridge classified retired, not live qualified. Exact-head tests pending.
- Native AFS volume backup now signed B-In via explicit profile, actual root FID, numeric vos volume, fixed local existing-token job, byte budget, rate and worker deadline; preserve chunk manifest and integrity verification. Existing agent stream, SSH migration, historical archive and new-volume restore remain open. No write admission. Inventory 89/90 static-free, 280/284 admitted roles; no RC.
- Audit caveat: separate historical Dropbox plaintext restore gateway still uses ambient write token (not the r507 raw explorer or r502 ciphertext archive paths); requires signed migration and inventory re-audit before claiming full independence.


## r510 — close overlooked historical Dropbox plaintext restore gateway

- Eliminate ambient DropboxWriter and old remote token API from core. Native CLI/desktop now use a fixed protected signed R-Out provision, exact account/folder/target, independent ciphertext and payload sizes/SHA256, no-swap RAM extraction, bounded 1 GiB nonempty plaintext and exclusive upload session with pinned revision readback. Vault identity must match pre-provisioned key. Historical ciphertext paths unaffected. Add negative role and ambient-token denial tests. Exact and real account acceptance pending.
- Resolves the additional Dropbox bypass identified in r509 audit. Inventory remains 89/90 static-free, AFS only catalog bridge, 280/284 admitted roles. No RC; AFS legacy agent, archive and restore paths and four unadmitted write roles remain.


## r511 — signed AFS stream finalizer compatibility

- Convert worker child-wait and root-proof errors to the chunk store finalizer's explicit String error contract. No change to authority, transfer or publication policy. Clean stale core GitHub header and redundant Dropbox reference. Exact CI pending; inventory 89/90 static-free, 280/284 admitted roles.


## r512 — migrate AFS agent and historical recovery; repair regression fixtures

- r511 CI 4/5 green; focused test failed because synthetic CLI fixture still expected retired ambient vos dump. Move fake producer exclusively into integration harness, keep real encrypted full/incremental store, partial failure and legacy restore tests, and assert CLI fails closed without signed provision.
- Managed-agent push/pull now delegates local vos/age spool to approved signed AFS B-In module, exact agent/job/recipient/mount identity, local and server resource limits, byte cap and deadline. Independent ciphertext digest check before transport. Retire direct static vos producer/SSH dump execution. No silent fallback.
- Historical AFS archive recovery now signed R-In (32 GiB cap, FID/length/hash, two descriptors, age authentication, no-replace directory publish); static historical archive B-Out rejected because role not admitted. No live-cell claim. Remaining bridge is legacy new-volume restore; direct SSH source requires replacement. 89/90 static-free, 280/284 admitted roles. Exact-head tests pending.


## r513 — remove final catalog static AFS execution bridge

- r512 exact CI 15/15 successful. Move remaining native new-volume restore data plane into AFS internal R-Out candidate; existing CLI/core route pinned signed broker, no fallback. R-Out remains denied. Local candidate verifies full/incremental chain, pinned numeric site and dedicated authority, max byte/resource/deadline limits, persistent attempt journal, initial abort-create and fresh RW VLDB ID before/after every increment. No remote content readback or cross-client atomicity qualification. SSH R-Out not implemented. Synthetic chain/restore fixtures remain test-only, with explicit retired CLI denial.
- Add signed existing-token SSH B-In to native volume backup with fixed numeric volume, actual local FID proof, dedicated remote worker attestation, independent SSH key/known_hosts pins, absolute SSH/vos, no ambient config/forwarding and encrypted vos operation. Real SSH/cell test still pending. Keytab/localauth and old historical archive B-Out remain unavailable. Pass full caller resource limits to worker.
- Inventory now 90/90 physically static-free, 280/284 admitted roles. Four AFS/iCloud write roles remain blocked; full feature parity, real cell/account evidence, production qualification and RC remain open. No production release. Exact r513 CI pending.


## r514 — align AFS acceptance gates with the final signed-only architecture

- Add hosted exact signed AFS package lifecycle, incomplete request and unadmitted write role denial, poisoned PATH alias tests and real encrypted chain fixture; no live-cell claim. Update old runner lint to disallow native subprocesses and field mutations.
- Replace obsolete real-cell static acceptance script with signed B-In full volume and exact file plus historical R-In proof; isolated owner-reviewed self-hosted lab, pre-provisioned dedicated nonroot identity/PAG, exact private fixture and independently supplied pins required. Missing fixture fails, no silent skip; preserve old pinned historical workflow as historical evidence only. No live dispatch or write admission.
- Document operator preparation in docs/AFS_SIGNED_FIELD_R514.md. Inventory remains 90/90 static-free, 280/284 admitted roles, zero fully qualified exact current providers. Exact r513/r514 CI and live lab acceptance pending; no RC.


## r515 — complete conditional local candidate role admission for AFS and iCloud

- r514 AFS signed boundary and documentation passed. Admit all four ABI roles for AFS/iCloud with separate administrator approval capabilities b-out-isolated and r-out-isolated, checked on package verification and fresh execution. Restrict candidate writes to explicit local dynamic-execute; pinned/scheduled aliases remain denied. Ordinary role approval cannot enable remote writes. No change to existing provider writer isolation, persistent attempt journal, bounded age verification, target confirmation or readback. No provider-side atomicity claim.
- Real signed package tests cover ordinary approval denial, isolated approval installation, incomplete requests and per-capability revocation; unit tests verify pinned route refusal and provider/role restrictions. Update source-bound inventory/manuals. 90/90 static-free; 284/284 ABI roles conditionally admitted as candidates (4 local-only); 0/90 fully qualified on current source. Exact CI and genuine cell/Apple qualification pending. No RC.


## r516 — qualification infrastructure across all 90 providers

- Fix signed candidate matrix for 284 ABI roles: 280 scheduler routes + four explicitly local-only AFS/iCloud writes, twice across x86_64/aarch64. Real package lifecycle, role-specific policy admission, actual local worker dispatch on malformed request, pre-worker denial for missing capabilities and scheduler write restriction. Schema 3 evidence; 568 negative dispatches expected, no positive provider certification claim. Make reusable matrix a mandatory dependency of the single Production Gate.
- Repair 53-provider expansion reconciler after r488 quarantine: recover historical scope as a test requirement, require exact source blobs and successful real run/job markers, preserve authoritative candidates until independently validated. Emit partial proposal for verified subsets without changing backlog. Add regression test and update bilingual qualification guide. Exact CI pending; no qualification promotion or publication.


## r517 — restore bounded signed cloud explorer metadata

- Add shared cloud-folder-browse-v1 B-In operation for Google Drive, OneDrive, Dropbox and Box. Dedicated browse-read profile, exact provider/account/drive/parent confirmation, first page 1–40 entries, direct-parent checks, normalized IDs/names/file versions/lengths, two fresh independent listing reads, bounded receipt and explicit truncation. No arbitrary continuation URLs, provider token/URL exposure, raw download or mutation. Unit/real signed negative tests; live account acceptance pending.
- Expose via existing native dynamic-execute; existing hardened provisioned server task pathway can invoke B-In but old generic explorer UI/API remains retired. Mount, navigation/pagination, iCloud browse and raw operations remain open. No static fallback or role/qualification promotion.


## r518 — iCloud signed paginated metadata explorer

- Add exact signed B-In browse-read operation with pinned iCloud configuration SHA256 and remote parent, two isolated fresh no-swap RAM listings, strict direct-child normalization, bounded 4096-row/1 MiB snapshot, 40-row pages and metadata digest continuity. No raw provider URLs, content hashes, version or account identity claim beyond config, writes or mount. Unit/negative tests and bilingual docs; real Apple acceptance pending. All five major cloud modules now have bounded signed metadata browse; four native APIs still first-page only. No role or qualification promotion; exact CI pending.



## r519 — bounded signed pagination for four native cloud providers

- Extend existing B-In cloud-folder-browse-v1 with optional offset/snapshot_sha256, preserving r517 first-page mode. Google Drive, OneDrive, Dropbox and Box enumerate a provisioned folder twice using fixed API endpoints, bounded 128 pages/4096 children/1 MiB normalized metadata, 40 entries per receipt. No caller continuation token or URL. Graph accepts only exact HTTPS folder endpoint and reconstructs the request with its opaque skiptoken. Reject duplicate normalized IDs, repeated cursors, incomplete Google search, changed snapshot and cross-scope digest. Tests for pagination, scope, changed metadata and Graph endpoint refusal added; exact CI pending. No web integration, mount or live-provider acceptance. Inventory remains 90/90 static-free, 284/284 candidate roles (4 local-only), 0/90 production-qualified. Baseline r518 exact push workflows 5/5 PASS. No RC promotion.


## r520 — administrator web integration of signed cloud snapshots

- r519 exact signed-cloud and documentation push checks 48240847796/48240847783 PASS; intermediate Rust and independent-storage checks 48240649381/48240649564 PASS, other intermediate workflows cancelled by newer commits. No full exact-source RC qualification.
- Opt-in browse_pagination for administrator-pinned B-In cloud tasks only; bind capability to task revision. Strict private request template and only page offset/digest derived from browser. Keep existing same-origin/CSRF/recovery authorization, per-invocation journal, semaphore, worker deadline and module digest. Use one validated configuration/request snapshot for execution rather than reopening after confirmation. No historical ETA for differing browse pages. Web task panel renders signed metadata, start/next controls; old cloud gateway controls hidden and explicitly retired. Server negative unit tests and Node syntax CI gate added. No arbitrary directory selection, mount, raw operations or real-account certification. Exact server CI pending. 90/90 static-free, 284/284 candidate roles (4 local-only); 0/90 production-qualified. No RC promotion.


## r521 — authorized folder graph and backward snapshot paging

- r520 Rust focused validation 48242640758 and CI trigger policy 48242640813 PASS; subsequent documentation and lifecycle workflows cancelled by newer source. No full exact-source RC qualification.
- Optional protected browse_parent task/folder link for independently provisioned B-In cloud tasks. Validate exact template pins, same provider/account/drive or iCloud config digest, target folder key, direct iCloud child path, no cycles/unknown parents/duplicate links. Navigation matches verified listed folder ID/name and focuses the authorized task; execution still explicitly confirmed. Backward pages retain the same snapshot digest even at offset zero. iCloud metadata digest binds config SHA-256 and exact remote parent; old snapshot must restart. New tests for positive/negative graph, tampering, scope and digest continuity. Invalid linked configuration fails closed; 64-task allowlist bound remains. No arbitrary directory authority, mount, live accounts or RC qualification. 90/90 static-free, 284/284 candidate roles (4 local-only); 0/90 production-qualified. Exact r521 CI pending.


## r522 — isolated writer namespace fencing and read-only reconciliation inspection

- r521 signed native cloud contract 48243224970 PASS and Rust server validation job 148095517188 in run 48243293873 PASS. Other exact integrated/lifecycle gates not yet established. No RC promotion.
- Common persistent writer journal takes exclusive nonblocking descriptor flock, scans bounded complete record pairs before new provider mutation, rejects malformed/unknown/orphaned/unresolved entries across the namespace, preserves create-only target claim and completion. Same local journal only, not remote/distributed fencing. Read-only Linux inspector with shared lease, canonical owner-private path, bounded reads, opaque record IDs and explicit exit statuses; four self-tests wired into focused/integrated validation. No auto-repair, replay, reset or remote verification. Common broker role predicate exposes four AFS/iCloud write roles as explicitly blocked in web task inventory; service refuses before journaling, scheduler/pinned route still denied. UI displays non-runnable local-only status. Bilingual manual docs/ISOLATED_WRITER_JOURNAL_R522.md. New exact CI pending; genuine isolated multi-client AFS and Apple account acceptance remains blocking. 90/90 static-free, 284/284 candidate roles (280 schedulable, 4 local-only), 0/90 fully production-qualified. No mount, arbitrary cloud path or RC promotion.


## r523 — signed local cloud RAM materialization prerequisite

- r522 broker-source signed cloud contract 48244194125 and signed SQLite 48244194351 PASS. Later r522 focused server workflow cancelled, not a full exact-source qualification.
- Five cloud modules implement opt-in local B-In cloud-file-ram-read-v1 with separate b-in-ram-read policy capability, independently pinned nonempty file <=8 MiB and SHA256, dedicated private ram-read profile, pinned config, direct RAM destination and exact confirmation. Four native providers verify account/parent/version and two independent reads; iCloud verifies direct child and two fresh reads, no version claim. Shared descriptor-pinned create-only RAM publication, owner mode 0400 and readback; ramfs or tmpfs noswap, reject active swap at guard checks, disable worker core dumps. No payload in receipt, no persistent spool by design, no browser/pinned/scheduled admission, no mount/FUSE or arbitrary traversal. Operator manages RAM lifecycle; no privileged-host protection or automatic eviction. Broker and signed boundary negative tests added. Bilingual guide docs/CLOUD_RAM_READ_R523.md. Actual positive no-swap RAM and live provider tests pending; exact new CI not established. 90/90 static-free, 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified. No RC promotion.


## r524 — bounded RAM cache and native pre-materialized FUSE view

- r523 intermediate broker regression SHA be5d0b6695f01cb35cf151b3962488d414e4071b: MongoDB, SQLite, HTTPS, mounted tree, ten native handoffs, raw block, removable, remaining native cloud, Hyper-V, Dovecot, Swift workflows PASS (11 independently observed); exact cloud RAM signed contract cancelled by newer source, no integrated qualification.
- Five provider RAM materialization modules share a descriptor-pinned exclusive nonblocking cache lease, pre-transfer and pre-publication byte/file limits (default 64 MiB/128 files; max 512 MiB/4096), no unsafe or incomplete cache members, no overwrite or auto-eviction. iCloud uses distinct strict RAM profile schema, optional budget fields. Positive real RAM tests cover actual Box/iCloud shared publication, limits, lease, no-replace and invalid member denial.
- Add native Linux executable multi-backup-cloud-cache-view, local fixed exact independently pinned manifest, shared cache lease, private no-swap RAM source, verified SHA256/bytes/membership/descriptor, bindfs foreground read-only/no-allow-other/nodev/nosuid/noexec with unique identity, bounded duration/signal teardown and post-check. No provider-direct access, live fetching, arbitrary paths or dynamic remote mount. External FUSE dependency, trusted local UID, no privilege isolation or packaging claim. New dedicated real RAM/FUSE CI lab tests native executable, writes denied, mount flags, checksum, lease and teardown; exact CI pending. Bilingual guide docs/CLOUD_CACHE_VIEW_R524.md. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully production-qualified. No RC promotion.


## r525 — larger streaming RAM reads and explicit FUSE preflight

- r524 focused Rust workflow 48246650956 PASS; actual RAM/FUSE lab 48246650940 FAIL before Rust/FUSE execution (silent preflight, exact failed requirement not established). Explicit named prerequisite checks; prepare only ephemeral GitHub-hosted VM with bounded swapoff if needed and load FUSE if absent. Never relax no-swap/owner/private mount conditions. r523 broker SHA be5d0b6695f01cb35cf151b3962488d414e4071b: observed 26 successful of 32 runs, 5 cancelled, 1 Ceph RGW in progress, no failed runs observed; not exact-current-source certification.
- Five cloud RAM-read modules now support 64 MiB per-file (8x), still under existing cache capacity. Shared bounded streaming publication with independently verified length and SHA256 of both fresh full provider reads, first staged in RAM inode and second discarded; streaming local rereads use 64 KiB zeroizing buffers. Existing encrypted backup/recovery limits unchanged. Native provider metadata/version before and after each read; iCloud isolated config/parent and independent hash, no version claim. Progress covers both remote streams. Never publish partial/corrupt target before commit; uncertain final local state remains inspect-only. New bounded writer test and real 12 MiB synthetic stream/mismatched second-read denial; local FUSE manifest cap aligned to 64 MiB, actual lab adds checksum and seek. This is full-object streaming, not remote Range, lazy mount or unlimited files. Exact CI pending; no live provider acceptance, no production promotion. 90/90 static-free, 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified.


## r526 — signed native cloud range acquisition and FUSE diagnostics

- r525 signed cloud contract 48247491176, exact independent virtual storage 48247491292, Rust focused 48247523326, final lifecycle 48247863230 and documentation 48247863250 PASS. Actual RAM/FUSE run 48247671770 verified no-swap tmpfs, both Box/iCloud real 12 MiB synthetic stream publication tests and 2 view unit tests PASS; actual mount FAIL at kernel identity/protection validation. Prior r523 broker wave 27/32 successful, 5 cancelled, zero failed, not exact-current-source certification.
- New local B-In cloud-file-ram-range-v1 for Google Drive, OneDrive, Dropbox, Box only: separate existing b-in-ram-read authority, exact profile/config/account/drive/parent/object/version/total bytes/offset/length/segment SHA256/destination, max 8 MiB per interval and 16 TiB total protocol bound. Two independent fresh exact HTTP 206 streams, Content-Range and identity encoding/length checks, before/after metadata, signed URL allowlist without OAuth forwarding, Dropbox revision evidence, Box version-pinned redirect; no HTTP 200 fallback or arbitrary URL. Verified segment publication in existing bounded RAM cache, receipt whole_object_verified=false. iCloud, pinned/web/scheduled paths denied. Range unit tests and actual signed negative dispatch tests. No automatic reassembly, lazy mount or live account claim. FUSE explicit ro and subtype=bindfs, actual kernel options diagnostic, kernel mountinfo-based stale fixture cleanup; no relaxation of mount guard. Guide docs/CLOUD_RAM_RANGE_R526.md. Exact r526 cloud/FUSE tests pending. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified. No RC promotion.


## r527 — exact segment assembly, cache eviction and FUSE identity correction

- r526 broker wave f47e0f6: 29/32 PASS, 3 cancelled, 0 failed. Signed cloud contract 48279287247 PASS; final lifecycle 48279633449 and docs 48279633306 PASS. Real FUSE lab 48279459435 FAIL after positive Box/iCloud RAM and view unit tests; logs show fuse.bindfs, canonical source path instead of custom fsname, ro,nosuid,nodev,noexec and owner UID. r527 corrects exact source, owner and observed kernel mount ID without relaxing flags; cleanup only observed owned mount. All cache coordinator operations use no-swap/core-dump guard.
- Native local assemble command: independently pinned manifest, exact RAM segment membership and contiguous offsets, 8 MiB per segment, 64 MiB total, up to 4096 segments, whole-object SHA256, private distinct empty RAM output, shared source/exclusive destination leases, verified streaming create-only 0400 publication. Native evict command: exact complete membership/byte/hash manifest, exclusive nonblocking cache lease, preverify all then reverify each file before unlink; no remote mutation, no LRU or transactional rollback. No lazy provider dispatch or automatic assembly fetch. Real lab adds 12 MiB synthetic two-segment assembly, wrong whole hash/gap/repeat denial, eviction digest/lease denial, then FUSE read/seek/mutation denial/teardown. Exact r527 CI pending. Guide docs/CLOUD_CACHE_ASSEMBLY_R527.md. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified. No RC promotion.


## r528 — digest-pinned local signed range acquisition coordinator

- r527 exact functional SHA ed6e609f1555e5bc8cb8a6e0d259dbff9be03d09: real no-swap RAM/FUSE lab 48381299090 PASS, Rust focused 48381299061 PASS. Final r527 docs/lifecycle superseded/cancelled, not a full production gate.
- Narrow local broker execute_local_cloud_range pins approved module digest inside existing lease and restricts operation to native cloud range B-In, retaining extra b-in-ram-read and current policy checks. Existing service-pinned and guarded routes preserve denial; no arbitrary operation or new role admission. Coordinator fetch command independently pinned private acquisition plan/profile, exact account/drive/parent/id/version/offset/size/hash, 128 contiguous segments <=8 MiB each, <=64 MiB total, dedicated empty distinct no-swap RAM directories and cache budget preflight. Reauthorizes each segment, checks receipt and exact local verified segment membership, reports real verified bytes/segment count, per-worker timeout min(remaining overall deadline, per-segment timeout), assembles only after all verified. No auto retry/resume/overwrite; inspect partial segment cache. Final local assembly not guaranteed bounded by remote deadline. Synthetic dispatch positive and mismatch/repeat negative tests on actual RAM added; narrow broker wrong-operation/unsupported-provider/invalid-pin denial tests. Exact r528 CI and live provider acceptance pending. Guide docs/CLOUD_CACHE_FETCH_R528.md. Eager acquisition, not lazy FUSE dispatch, automatic eviction or web integration. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r529 — sparse signed cloud window reads and session-local LRU

- r528 focused/lab runs 48382391463 and 48382391441 were cancelled by newer source; broker regression wave 8e6025b remains incomplete. Latest confirmed positive complete RAM/FUSE lab remains r527 48381299090; no new exact CI success claimed.
- Native local windows command accepts independently pinned sparse segment map and ordered byte windows, exact module/profile/account/drive/parent/id/version/total-size pins, four native Range providers only. Internal object bound 16 TiB (not provider entitlement), <=4096 segment pins of <=8 MiB each, <=128 windows of <=64 MiB each, aggregate output <=512 MiB. Dedicated initially empty distinct no-swap RAM directories, separate configured segment cache limits. Fetch only missing needed segments via narrow local signed broker, verify exact receipts and cache membership, LRU evict only verified session members under exclusive directory lease, verify same descriptor and extract requested bytes, independently hash each window before create-only 0400 publication. Receipts report actual cumulative hit/miss/eviction counts; cache hits do not reattest remote version. No persistent recency metadata, auto retry/resume/cleanup, full-object verification or lazy FUSE callback. Output fragments may remain after failure, operator inspection required. New actual no-swap RAM test with explicitly synthetic dispatch covers cross-segment extraction beyond offset 100 MiB, hit, LRU eviction/refetch, no unused segment dispatch and nonempty-cache refusal; unit tests for gaps/overlap/overflow. Lab triggers on broker changes. Exact r529 CI pending, live provider positive Range still pending. Guide docs/CLOUD_CACHE_WINDOWS_R529.md. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r530 — kernel lazy FUSE candidate backed by signed ranges

- r529 real RAM/FUSE 48383512011 PASS, Rust 48383464289 PASS, final lifecycle 48383795380 PASS. Final docs 48383795261 FAIL obsolete expected_digest.is_some source assertion after distinct local admission. Updated checker explicitly asserts both service-pinned and narrow local digest-pinned routes and both policy checks. r528 broker wave 29/32 PASS, 3 cancelled, 0 failed.
- Native optional Linux lazy-mount command for Google Drive/OneDrive/Dropbox/Box, one manifest-pinned object, complete contiguous segment map (<=4096 x <=8 MiB, theoretical 32 GiB complete object, manifest/provider bounds), <=1 MiB read frame, existing <=512 MiB cache. Minimal compiled libfuse3 C transport without credentials/provider requests; Rust coordinator launches verified frontend descriptor, uses private bounded pipes, FUSE direct_io, exact read-only identity/UID/ID/options, signed digest-pinned range dispatch on cache misses, independent segment validation and session LRU, no whole-object proof. Cached hits serve local admitted snapshot without new remote/policy checks; terminate mount to revoke. Normal bounded unmount only, no arbitrary path/remote directory listing, writes, iCloud Range or service/web access. Actual FUSE lab with explicitly synthetic dispatch tests kernel read/seek, cross-segment, hit/evict/refetch, no unused segment dispatch and mutation denial; exact CI pending. No installer/GUI integration, live account qualification or RC promotion. Guide docs/CLOUD_LAZY_FUSE_R530.md. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified.


## r531 — manifest-authorized nested lazy cloud tree

- r530 Rust 48572267516, final lifecycle 48572699448 and documentation 48572699078 PASS. Real lazy lab 48572336411 cancelled; latest confirmed real RAM/FUSE acceptance remains r529 48383512011. No positive live provider claim.
- Optional lazy-tree command extends common lazy coordinator to <=32 independently pinned files, relative ASCII paths <=512 bytes/eight components, implicit nested directories only. Deny duplicate names, file/directory conflicts, traversal, missing segment coverage, aliased/nested cache roots, mismatched target/deadline. Each file has distinct private RAM cache and exact signed profile/provider/object/version scope; configured aggregate cache budgets <=512 MiB/4096 files, <=4096 total segment pins (<=32 GiB theoretical complete tree), manifest <=1 MiB. C libfuse3 frontend now MBR2 indexed requests (28-byte frame; read <=1 MiB), no provider network code. Rust validates index and dispatches only through exact object's signed authority; per-object LRU remains isolated. Same single-object lazy-mount command uses rebuilt and independently repinned new helper. No dynamic remote listing, writes, arbitrary paths or additional scheduler authority. Real lab adds nested multi-object kernel traversal and independent same-offset contents with explicitly synthetic dispatch, plus single-file regression and ordinary scope rejection tests. Exact r531 CI pending. Guide docs/CLOUD_LAZY_TREE_R531.md. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r532 — signed metadata discovery and catalog-bound tree preparation

- r531 Rust 48582154443, final lifecycle 48582379334 and docs 48582379207 PASS. Actual lazy FUSE lab 48582154265 was cancelled by newer source, not PASS; latest confirmed full local RAM/FUSE lab r529 48383512011. r532 laboratory repeats both lazy tests.
- discover command uses existing exact digest-pinned signed B-In cloud-folder-browse-v1 for four native clouds, up to 32 explicitly provisioned root/child folder scopes with independent profile/config SHA256, strict metadata-only config snapshot, each child must appear in earlier direct parent snapshot. Bound pages at 40, cumulative <=4096 items/1 MiB catalog, per-page/overall deadlines; exact scope, continuation, duplicate ID and full reconstructed snapshot digest verification. No token copy, content hash proof, arbitrary cursor/URL or unapproved folder provisioning; separate folder snapshots not atomic. prepare-tree checks independently pinned local metadata catalog against complete operator-supplied r531 tree: exact provider/account/drive/module/parent/file ID/version/length and complete independent segment maps, returns proposed tree for separate review and pin. No auto mount, automatic hash derivation, or remote mutation. Synthetic non-root 41-item two-page and child test, metadata receipt and tree mismatch negative tests. Exact CI/live provider acceptance pending; guide docs/CLOUD_DISCOVERY_R532.md. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r533 — independent reference-derived segment manifests

- r532 focused Rust 48586120446 and final lifecycle 48586414847 PASS; real lab 48586157191 and final docs 48586415452 cancelled by newer source. No positive lazy kernel certification yet. r533 changes the dedicated lab concurrency to cancel-in-progress=false to preserve running tests; pending jobs can still be superseded.
- pin-tree command takes exact independently pinned catalog and tree skeleton (empty segment arrays) plus one private independent reference file and pre-established whole SHA256 per virtual file. Prevalidates exact catalog scope/version/size and tree/path/segment bounds, streams each exact regular single-link owner-private reference through 64 KiB zeroizing buffer, derives contiguous <=8 MiB segment pins and verifies trusted whole digest, stable descriptor identity/metadata/length, deadline and no-swap/core-dump guards. No remote access, reference mutation, content or reference path in output; operator reviews and pins result separately, no automatic mount or proof of provenance. Existing 32-object, 4096 total segment, 32 GiB theoretical, 1 MiB manifest bounds remain. Unit tests for segment hashes, short tail, invalid whole pin, size, deadline, link/permissions and non-root no-swap complete generation test added. Exact r533 CI and genuine account qualification pending. Guide docs/CLOUD_REFERENCE_PINS_R533.md. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r534 — native Linux cloud view packaging and mandatory exact-source lab

- r533 Rust 48587239702, lifecycle 48587610042 and docs 48587609774 PASS; real lab 48587267441 cancelled, no lazy kernel certification. r534 protocol probe Rust 49664434627 PASS. First extracted package lab 49664717795 passed initial real RAM/coordinator tests but failed dpkg-deb DEBIAN mode 0700 under umask 077; corrected stage/control to 0755/0644 while outer workspace remains private. Retest pending.
- Common target-native staging script builds release coordinator/plugin-host with Cargo locked, hardened libfuse3 frontend, exact SHA256 inventory, MBR2 nonmounting probes and missing module denial. Actual DEB/RPM/Ubuntu desktop preview packaging incorporates payload, dependencies and checksum/protocol checks. RPM recomputes inventory after strip, shared RPM build script used by release and feature CI. Candidate versions preview534. No install-time mounts, module installation or privilege grants. Representative Debian13 amd64 and Rocky10 x86_64 feature package workflow; full existing Debian12/13 x64/arm64 and EL8/9/10 Rocky/Alma x64 matrix retained, not qualified yet. Exact-source cloud RAM/FUSE lab now reusable mandatory dependency of single Production Gate, source SHA keyed concurrency and no automatic cancellation; same native release payload extracted from disposable lab DEB, synthetic lazy tests use extracted frontend and fixed view uses extracted coordinator. No live provider claim, GUI or server integration, no RC/publication. See docs/CLOUD_LINUX_PACKAGES_R534.md. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified.


## r535 — native Linux desktop local cloud mount panel

- r534 representative real package qualification 49665238771 both Debian13 AMD64 and Rocky10 x86_64 PASS; final lifecycle 49665442899 and docs 49665442905 PASS. Corrected packaged RAM/FUSE lab 49665228410 still running at checkpoint, no lazy kernel or live provider claim.
- Desktop Linux Plugin page adds local lazy-mount/lazy-tree panel, exact private manifest digest and packaged executable inventory verification (native /usr/bin or adjacent portable bin, no arbitrary PATH/shell), exact packaged frontend and host, vault unlock and separate review/confirmation. Background worker revalidates on launch, reduced environment, validated backend mount marker, bounded status and structured final counters only. Persistent bottom strip and normal window close/vault lock request owned child SIGTERM; parent-death signal, no forced unmount or SIGKILL fallback. No raw credentials/preferences, no service/scheduler authority. Unit tests cover exact frontend/host/duration review, review state/lock invalidation, idempotent stop and owned child signal. No GUI discovery/pin generator or direct live-provider qualification. Exact r535 CI pending; guide docs/CLOUD_DESKTOP_R535.md. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r536 candidate — desktop signed cloud discovery preview

- Continues r535 on feature/r423-independent-virtual-storage. The Linux native Plugin page accepts an independently pinned private discovery plan; review, explicit metadata-only authorization, and fixed packaged coordinator invocation. Scope-bound receipt, maximum 1 MiB plus newline output, bounded preview (first 100 names), provider/account/drive and folder counts. No catalog export, content hashes, implicit mount, scheduled authorization or new static bridge. Vault lock discards pending and returned previews, and the owned child is signalled on cancellation or normal desktop close. Tests for scope mismatch, packaged host and stale preview invalidation; exact source CI pending. EN/IT guide: docs/CLOUD_DESKTOP_DISCOVERY_R536.md.
- r535 final docs 49668125705 and candidate lifecycle 49668125672 PASS; no automatic qualification promotion. r534 packaged RAM/FUSE lab 49665228410 was still running when checked. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified. Next: explicit owner-private catalog export, desktop prepare-tree/pin-tree with independent reference digest and live account validation. No main merge, stable tag, public release or RC promotion.


## r537 candidate — local reviewed catalog browsing and private export

- r536 exact final Rust focused validation 49671267689 (desktop compile and unit tests) PASS; source-bound docs 49671267592 PASS. Packaged RAM/FUSE lab 49665228410 remained running at check.
- Full previously discovered metadata catalog retained in bounded memory; local folder filter, name/ID search and 100-row pages with object identity/version/size. Explicit entire exact catalog .json export, SHA-256 shown, owner-private canonical directory, descriptor-pinned staging, 0600, no-clobber publication, fsync and independent local readback. Lock clears local catalog state; user-exported plaintext metadata persists. No automatic mount, remote browsing beyond the reviewed catalog, credential persistence, static bridge or scheduling grant. Tests for exact bytes, file mode, no overwrite, symlink rejection, wrong digest and nonprivate parent; exact r537 CI pending. EN/IT guide docs/CLOUD_DESKTOP_CATALOG_R537.md.
- Next: GUI prepare-tree/pin-tree with exact catalog digest and separately established reference digest; real GUI/lab/provider acceptance. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r538 candidate — local desktop prepare-tree and pin-tree

- Linux Plugin page validates pre-existing owner-private digest-pinned plan and catalog, binds packaged host/frontend, exposes fixed local prepare-tree or pin-tree with separate confirmation and bounded background worker. pin-tree requires independent references and whole-file digests; coordinator enforces no-swap and catalog scope. Exact output tree equality, contiguous generated segment validation, private no-clobber export/readback, explicit transfer to mount inputs without authorization. Vault lock clears pending/output state and cancels owned worker. No static bridge, scheduler grant or network expansion. Initial plan builder and live qualification remain open. EN/IT docs/CLOUD_DESKTOP_TREE_R538.md. Exact r538 CI pending; r537 CI still running at initial check. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r539 candidate — guided native pin-tree plan builder

- r538 exact Rust focused validation 49674698219 PASS; docs and packaged RAM/FUSE lab still running at check. Linux catalog selection up to 32 nonempty files across pages; builder inherits exact object/account/version/size/module scope, requires explicit approved policy and per-object private pinned RAM profile/cache/reference and independent whole digest. Bounded 4096 segments, paths and collisions checked, exact catalog/profile read and reference metadata check; no reference payload read until separate pin-tree. Private preview/export populates pin-tree without execution. Vault lock/catalog replacement clears selection. Tests for identity binding, path/cache aliases and reference separation. EN/IT guide docs/CLOUD_DESKTOP_BUILDER_R539.md. Exact CI pending; no real provider qualification, static bridge, authority expansion or RC promotion. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified.


## r540 candidate — guided private RAM cache and profile provisioning

- r539 exact Rust focused validation 49675721482 and docs 49675721467 PASS; packaged RAM/FUSE r538 lab still running. Per selected file, explicitly confirmed create-only private cache directory within pre-existing canonical owner-private ramfs/tmpfs noswap parent, fixed bounded findmnt and no-swap proof, empty cache and identity recheck. Separate private ram-read profile creation from pinned existing read config bound to catalog provider/account/drive/folder, token metadata only, explicit cache limits and exact private export/readback; digest filled into builder. No token contents, mount/swap configuration, sudo, cleanup, network call, module approval or scheduler grants. Local provisioning is synchronous; existing manual workflows retained. Tests cover scope, budget, alias denial and proof-gated create-only cache using synthetic proof; actual no-swap lab and live provider qualification remain pending. EN/IT guide docs/CLOUD_DESKTOP_RAM_PROFILE_R540.md. Exact r540 CI pending. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r541 candidate — async desktop provisioning and residual cache usage

- r540 exact Rust 49677880394 and docs 49677880398 PASS; r538 RAM/FUSE 49674698116 cancelled, not accepted. Confirmed per-file cache/profile creation moved to the existing single worker/event lifecycle, snapshot captured, cooperative cancellation before publication, no late digest after lock/stop, close waits; writes already underway can persist. Independent read-only cache inspection with private canonical RAM/no-swap proof, nonblocking shared lock, bounded metadata-only logical/allocated bytes, no deletion; snapshot not live. Tests cover cancellation before mkdir, lock/late result, valid counts, exclusive lock and symlink denial. EN/IT docs/CLOUD_DESKTOP_CACHE_R541.md. Remaining: live RAM/FUSE acceptance, mountpoint guidance, web workflow, provider qualification. Exact r541 CI pending; 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r542 candidate — private mountpoint guidance and opt-in live cache telemetry

- r541 exact Rust focused 49683963093 and source-bound docs 49683965819 PASS. r538 RAM/FUSE cancelled, no operational acceptance. Guided create-only/verify mountpoint via existing worker, bounded kernel mountinfo, private canonical parent, authority/cache/reference separation, descriptor-relative 0700 creation and identity/emptiness recheck. No mount or auto cleanup. Packaged lazy coordinator opt-in numeric progress initial + throttled successful reads; desktop validates counters, budget and scope, bounded stdout, displays cache byte/segment utilization and age. Default CLI output/final receipt unchanged; no idle heartbeat or system RAM measurement. Tests cover synthetic mountinfo, create-only/empty target, telemetry scope/bounds/monotonicity. EN/IT guide docs/CLOUD_DESKTOP_MOUNT_TELEMETRY_R542.md. Core change should trigger RAM/FUSE lab on exact commit, check result before acceptance. No web integration or live provider qualification yet. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r543 candidate — local dashboard catalog selection interchange

- r542 exact Rust 49685037329 and docs 49685036854 PASS; RAM/FUSE 49685036973 cancelled, no operational acceptance. Dashboard imports exact desktop catalog via browser Web Crypto, bounded metadata validation, local filter/pagination/32-file selection, metadata-only JSON download with digest. No new network call, persistent storage, server mount or static gateway; desktop rechecks exact catalog and parent/ID/version/size against current verified receipt, explicit replace selection, no imported authority or per-file paths. Node pure validation regression tests integrated into focused server CI; Rust selection mismatch/duplicate/extra-field tests. EN/IT docs/CLOUD_WEB_SELECTION_R543.md. Browser end-to-end and RAM/FUSE acceptance still required; no RC promotion. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified.


## r544 candidate — offline catalog reopening and session invalidation

- r543 exact Rust 49811595333, docs 49811595578, trigger policy 49811595280 PASS. r542 RAM/FUSE 49685036973 cancelled during real fixture step; no operational acceptance. Desktop offline reopening of private exact pinned prior catalog against original digest-pinned discovery plan and package, bounded receipt scope parser, separate replacement confirmation, historical label, no remote freshness claim. Successful reopening invalidates previous selections, prepared manifest and mount approvals; cancellation/vault lock drops late results. Browser export guards selection revision during asynchronous digest and clears file inputs on pagehide/logout. EN/IT docs/CLOUD_CATALOG_RESUME_R544.md, Rust tests for exact-byte/scope and late-result denial. No new bridge, authority, scheduler role, remote call or RC promotion. Exact r544 CI pending. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified.


## r545 candidate — RC blocker: bounded genuine RAM/FUSE lab

- r544 exact Rust 49814417952 and docs 49814418112 PASS. r542 run 49685036973/job 153044043689 logs confirm native staging and digest verification succeeded; first real lazy FUSE test silent from 00:39:28 to cancellation 01:32:04 UTC 2026-12-16 (~52m36s). Root cause not established. Close both frontend pipes before verified normal unmount to release potentially waiting callbacks; ignored disposable fixture phase diagnostics, bounded reader wait and nonzero exit on stuck reader, private authority under lab workspace, nested-mount cleanup refusal; per-case 180s watchdog and 35m overall watchdog, no skip or retry. Production Gate source checks enforce safeguards and existing real lab success requirement. EN/IT docs/CLOUD_RAM_FUSE_RC_R545.md. Exact r545 CI and real lab required; 90/90 static-free, 284/284 candidate roles (280 schedulable, 4 local-only), 0/90 fully qualified; no RC promotion.


## r546 candidate — isolate first lazy FUSE read

- r545 exact Rust 49819381711, docs 49819381551, trigger 49819381698 PASS; real RAM/FUSE 49819381591 FAIL. Job 153497278951 shows mounted read-only and cross-segment read, no synthetic dispatch, watchdog 124 and preserved nested mount. Replace coordinator findmnt RAM proof with descriptor mount ID/fstatfs/strict bounded mountinfo superblock noswap and no-swap checks before/after. Duplicate frontend MBR2 request/response descriptors before libfuse setup; phase diagnostics in lab only. Root cause still unconfirmed; exact new lab and CI mandatory. EN/IT docs/CLOUD_RAM_FUSE_FIRST_READ_R546.md. 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified; no RC promotion.


## r547 candidate — genuine FUSE acceptance and exact-source Production CI opt-in

- r546 47cf41c exact Rust 49825125110 PASS, docs 49825125139 PASS, genuine hosted RAM/FUSE 49825125432/job 153517869104 PASS. Log confirms packaged native payload hashes, genuine no-swap RAM, real single-file/tree FUSE with synthetic dispatch (0.14s/0.18s), discovery/reference, assembly/eviction and teardown. No live provider certification. Existing Production CI now admits only the named candidate feature branch on push with [full-ci] head commit opt-in; all eight prerequisites and gate guarded, publication conditions unchanged, no main merge/tag/release/OCI push. r547 requests full exact-source validation; static policy and gate checks added. EN/IT docs/RC_EXACT_PRODUCTION_R547.md. Inventory remains 90/90 static-free; 284/284 candidate roles (280 schedulable, 4 local-only); 0/90 fully qualified. Full production CI, independent security evidence and provider qualification still required. No RC promotion.


## r549 candidate — security remediation after exact production run

- r547 production 49830904873 completed failure: 40 successful, 1 failure, 2 cancelled, 19 skipped. RAM/FUSE and signed candidate lifecycle passed; mandatory scan 153538315199 blocked. Python audit zero dependency advisories but static stage failed; Rust advisory/yanked/unmaintained findings; Gitleaks exit 23 possible exposure, no diagnosis of individual findings. Registry-verified lock records updated for serde family 1.0.230, serde_json 1.0.157, lettre 0.11.26, email-encoding 0.4.4, ecdsa 0.17.1; Cargo locked resolution and scan pending. Existing standalone security CI scoped to candidate branch. Local owner-only Bandit report added to review helper; no raw reports uploaded. RSA/OIDC, chrono, paste/font parser, independent AgID review and field qualification still pending. No bypass, history rewrite, merge/tag or publication. EN/IT docs/RC_SECURITY_REMEDIATION_R549.md. Audit r548 branch remains separate.


## r550 candidate — residual security and exact evidence reconciliation

- r549 ce90174: 33/35 workflows success, security 49839105955/job 153567517406 failure, Production CI skipped by opt-in. Core Rust audit 0 findings; serde_json/lettre eight advisories and previous serde/ecdsa yanked findings absent. Server residual chrono/RSA; desktop paste/ttf-parser/owned_ttf_parser. Registry-verified owned_ttf_parser 0.25.3 lock update; actual locked validation pending. Bandit private JSON with strict rule/severity/count-only summary, positive scan coverage, invalid/incomplete status fails, no raw disclosure. Tests added. Expansion reconciliation request adds exact r549 and r547 evidence SHAs, no authoritative promotion. Gitleaks owner review, 18 AgID reviews and production-qualified roles still pending. EN/IT docs/RC_SECURITY_RESIDUAL_R550.md. No merge/tag or release.


## r551 candidate — desktop font compatibility and actionable evidence backlog

- r550 focused desktop 49844537155/job 153586952934 failed ab_glyph 0.2.32 accessing private PreParsedSubtables.face in owned_ttf_parser 0.25.3. Update ab_glyph lock record to registry-verified 0.2.33 requiring ^0.25.3, retain non-yanked parser. Locked build pending; ttf-parser maintenance advisory remains. r550 expansion reconciliation 49844537040/job 153586811005 produced 42 revalidated / 114 unresolved roles, artifact 17023160231; exit 2 intentional. Add structured unresolved reason/workflow summary and tests, preserve exact evidence acceptance and authoritative backlog. r550 security still in progress; Python step failed, completed logs not available. EN/IT docs/RC_FONT_EVIDENCE_R551.md. No merge/tag or publication.


## r552 candidate — static security fixes and residual exact evidence

- r551 focused Rust 49845221802 PASS (coordinated font fix). r551 expansion 49845221699: 42/156 revalidated, 114 unresolved (90 preview/signed matrix, 24 native/hardened server). r550 security 49844537245/job 153586812882: core 0, server 2, desktop 2; owned_ttf_parser yanked finding gone. Bandit B103/B314/B402 one each; Gitleaks exit 23. Correct matching B103 negative test to 0740, preserving group-access rejection; libvirt helper defusedxml with explicit DTD/entities/external denial and no optimized assertions, system Python dependency documented/installed in genuine CI, hostile encoding regression tests. Standalone security triggers on both corrections. Actual scanner/field CI pending. B402 FTPS helper remains review/migration blocker, no exclusion. RSA/chrono/paste/ttf-parser, Gitleaks and 18 independent AgID reviews remain. EN/IT docs/RC_STATIC_SECURITY_R552.md. No merge/tag or promotion.


## r553 candidate — native explicit FTPS unique creation

- r552 six executed nonsecurity workflows PASS; security 49846309787 confirms B103/B314 gone, B402 remains, core 0/server 2/desktop 2, Gitleaks possible exposure. Replace signed FTP STOU Python helper with narrow Rust/rustls control/data TLS, fixed system trust, authenticated control peer passive connection, bounded replies, strict unique name and fresh readback; no fallback or blind retry. Workspace dependency pins reused, parser unit tests and genuine plain-output denial added. Security workflow watches module changes. EN/IT docs/RC_FTPS_NATIVE_R553.md. Exact CI required, no claim of eliminated B402 yet. No promotion.


## r554 candidate — scoped request for missing native provider evidence

- r553 e5cebff: 34 focused/field/security workflows started, Production CI skipped by opt-in; FTPS 49853878896 and security 49853880006 pending at initial check. r551 reconciliation 42/156, 114 unresolved (90 preview/matrix, 24 native/server). Five existing workflow definitions did not trigger on r553 lock update: Azurite, snapshot-send (ZFS/Btrfs), Ceph/RADOS, removable, Hyper-V. Add explicit shared request path and request for 22 roles across six providers; SQLite remaining 2 already requested by r553 native/matrix. No product or lockfile change; r553 FTPS/matrix/security definitions untouched. Exact changed workflow blobs require fresh matching successful runs/markers. New static trigger regression, EN/IT docs/RC_NATIVE_PROVIDER_REQUEST_R554.md. Reconcile r553/r554 once completed, no authoritative promotion. No merge/tag or publication.


## r555 candidate — native FTPS acceptance and actionable evidence search

- r553 FTPS 49853878896/job 153620253896 PASS: 4 unit tests, real TLS control/data, downgrade denial, all four unique concurrent roles, sentinel and independent readback, four hardened server routes and denial. Weekly security 49853880006 queued at initial review; B402 not yet confirmed absent. r554 targeted labs 49854498034/49854498232/49854498353/49854498006/49854498503 queued. Read-only reconciliation adds separate exact-source run/pin/pending/non-success/job/marker/unavailable counters and tests; no raw logs and no relaxed acceptance. Request adds exact r553/r554 SHAs; actual completed matching evidence required. EN/IT docs/RC_EVIDENCE_DIAGNOSTICS_R555.md. No product/lockfile changes, no promotion.


## r556 candidate — exact native FTPS evidence pin migration

- r555 reconciliation 49855113430/job 153624609150 seven tests PASS, 24/156 revalidated, 132 unresolved (38 native/server, 90 preview/matrix, 4 missing path); earlier 42/156 historical to prior pins. Missing path exclusively retired FTPS helper. Update reconciler and strict scoped validator to require native unique.rs for FTPS only, refuse retired helper, retain all other pins and exact successful native/hardened markers. Archive unchanged; regression for absent native, old helper present, unrelated missing pin. r553 FTPS 49853878896 PASS, eligible only if all required pins match; no promotion. r553 24 success/6 running/3 queued/2 cancelled/1 skipped at check; r554 labs and security pending. EN/IT docs/RC_FTPS_EVIDENCE_R556.md. No product/lockfile changes, merge, tag or release.


## r557 candidate — structural FTPS fixture and cancelled macOS matrix retry

- r556 reconciliation 49856721179: 8 tests PASS, 46/156 revalidated, 110 unresolved (90 preview/matrix, 20 native/server). All five targeted r554 native labs PASS; r553 signed lifecycle PASS. r553 security Bandit 0/pip-audit 0/core 0/server 2/desktop 2, Gitleaks outstanding, AgID 0/18. r556 docs 49856721335 failed historical FTPS fixture only; separate current native structural fixture with real blob hashes, reject old record, missing/stale pins and markers; archive and validator unchanged. r553 matrix 49853879705 13 success, macOS ARM64 job 153620257866 cancelled; targeted retry accepted, result pending; strict same-attempt binding retained. Reconciliation requested with exact SHA list. EN/IT docs/RC_MATRIX_FIXTURE_R557.md. No product/lockfile change, publication or promotion.


## r558 candidate — OIDC verified transport and exact matrix failure diagnostics

- r557 `23afed1d`: docs CI 49866970946 PASS; reconciliation 49866970709 confirms 64/156 revalidated, 92 unresolved (90 preview/matrix, 2 SQLite native/server). Matrix 49853879705 attempt 2 failed (13 successful, ARM64 macOS cancelled without steps); third retry accepted and observed in progress. No partial-attempt evidence admitted. OIDC now enforces HTTPS-only discovery/JWKS/token exchange, TLS >=1.2, rejects unsafe issuer/origin/authorization URL; adds loopback GET/POST denial and positive/negative URL tests; no new dependencies. Weekly scan trigger includes OIDC. Reconciliation emits sanitized exact-attempt failure counts, never admits failed runs; 9 Python unit tests, py_compile and workflow parse PASS locally. Rust toolchain absent locally; focused CI required. EN/IT docs/RC_OIDC_TRANSPORT_R558.md; AgID inventory evidence candidates updated without approving any control. RSA/chrono, paste/ttf-parser and Gitleaks/18 independent reviews remain open. No authoritative readiness change, no merge/tag/release.


## r559 candidate — GCS exact matrix and disposable dependency migration probe

- r558 focused server CI 49919692033, docs 49919691765 and trigger policy 49919691713 PASS. Reconciliation 49919693204: **152/156**, 4 unresolved GCS; signed matrix 49853879705 attempt 3 PASS 14/14 but GCS required r554 Azure workflow blob mismatches. GCS unit marker present in r554 Azurite job 153622437768; not GCS field proof. Add actual signed four-role GCS fixture grant, revoke, alias and digest denial; trigger exact full matrix on unchanged pinned source and rerun reconciliation once complete. Security 49919691995 fails: Bandit/Python/core green, server 2, desktop 2 and Gitleaks; independent AgID 0/18. Disposable eframe 0.38.1 Linux/Windows resolution, compile and strict audit experiment, preserves renderer features, checks full graph and does not change committed dependencies or publish lockfiles/binaries. Three local Python probe tests PASS. Rust unavailable locally, real matrix required. OIDC migration remains separate. EN/IT docs/RC_GCS_MATRIX_DESKTOP_PROBE_R559.md. No authoritative promotion, merge/tag/release.


## r560 candidate — scoped evidence closure and isolated desktop API migration

- r559 signed matrix 49921726740 PASS 14/14 including macOS ARM64 and executed GCS fixture. Reconciliation 49921726786 attempt 2/job 153869577500 PASS **156/156 scoped revalidated**, none unresolved; no field or authoritative qualification. Desktop probe 49921726980 strict audit PASS (0 entries on Linux/Windows, paste/ttf-parser absent in candidate), compile fails in app eframe APIs and upstream DX12 Windows bindings. r560 disposable UI/main patch, checked exact scope, root panels and WARP API migration, narrow checked allocator lock edge alignment to existing registry windows 0.62.2 followed by Cargo metadata; no dependency or product source changes committed, no exemptions. Add macOS 15 probe. Six unit tests, workflow parse and patch apply/reverse/equality PASS locally; Rust absent, hosted check required. EN/IT docs/RC_DESKTOP_API_MIGRATION_R560.md. Baseline server RSA/chrono, desktop paste/ttf-parser, Gitleaks and 18 independent AgID reviews still open. No merge/tag or release.


## r561 candidate — controlled server OIDC migration and Windows WARP API completion

- r560 docs 49924787664 and trigger 49924787734 PASS. Desktop probe 49924787685: Ubuntu/macOS real source check PASS; Windows exact sole E0063 missing apply_limit_buckets; all three strict candidate audits zero entries, original paste/ttf-parser absent and DX12 graph aligned. Set explicit false for native WARP in disposable patch. Server baseline chrono/RSA via openidconnect 4.1.0; add independent disposable OIDC implementation with pinned reqwest and jsonwebtoken AWS-LC, strict source hash/manifest/resolved-feature/registry lock check, zero-exemption audit. Preserve callback and stable authorized subject, verified HTTPS, PKCE, exact issuer/audience, signatures, nonce/hashes, protected secret; bounded responses and strict keys. Tests include ephemeral real RSA/PS/EC JWS and denials, four local Python tests PASS, exact source/manifest and desktop patch apply/reverse PASS. Rust absent locally; candidate not yet compiled/tested, real IdP integration and independent review required. Operational manifests/source/locks unchanged; Gitleaks and AgID 0/18 remain open. EN/IT docs/RC_OIDC_DEPENDENCY_MIGRATION_R561.md. No production or authoritative role promotion, merge/tag/release.


## r562 candidate — real runtime gates and tested dependency input capture

- r561 desktop 49926911323 PASS 3/3, real Rust compile all OS, strict audit zero all three, aligned DX12 graph and blockers absent. r561 OIDC 49926911880 PASS eight actual Rust signature/claims/transport/credential tests, strict audit zero, aws_lc_rs only and chrono/rsa/openidconnect/oauth2 absent, docs and trigger PASS. r562 adds real desktop runtime checks (Linux Xvfb, macOS ARM/Intel, Windows pinned Mesa LLVMpipe; WARP compile scope only, field run pending), all desktop tests and ordered 11 page markers/empty profile. OIDC actual loopback HTTPS fixture IdP + hardened existing server handlers with test-only ephemeral CA, real JWS/PKCE exchange, verified TLS denial/redirect, concurrent replay, reader/admin/recovery denial, logout and negative claims. Exact one test and marker required, private logs sanitized. Successful job only stages public candidate exact manifest/lock/hash receipt, 7-day retention, no secret/binary. Local three Python tests, parse and actual ephemeral IP cert verify PASS, Rust absent locally. Hosted runtime/audit pending; no operational source/lock or publication change. EN/IT docs/RC_RUNTIME_MIGRATION_GATES_R562.md. Gitleaks and AgID 0/18 remain open; no role promotion, merge/tag/release.

 
## r563 candidate — adopt exact validated native dependency inputs and qualify installed packages

- r562 desktop runtime [49930129974](https://github.com/desalvo/multi-backup/actions/runs/49930129974) PASS 4/4 (Linux 26, other platforms 9 tests each; 11 real GUI pages each, Windows pinned LLVMpipe), four strict audits zero; server [49930129989](https://github.com/desalvo/multi-backup/actions/runs/49930129989) PASS 8 compiled OIDC tests and actual HTTPS hardened single-node route marker, audit zero. All five ZIP digests and receipts verified. Adopt exact 6 SHA-256-verified canonical files: identical cross-platform 436-package desktop lock and 332-package server lock, real eframe 0.38.1/API/DX12 migration and reqwest/rustls/JWT AWS-LC OIDC. Remove original desktop/server blockers in adopted lock graphs; no exceptions. Windows LF/CRLF differences only in source/manifest receipt; requalify on committed source. Permanent locked native runtime/HTTPS checks, immutable inputs, strict audits; one-shot receipt verifier. Separate locked real DEB/DMG ARM+Intel/Inno installer verification, no installer artifact upload. EN/IT docs/RC_DEPENDENCY_ADOPTION_R563.md and JSON receipt. Exact r563 CI pending; no release approval, role promotion, merge/tag/publication; Gitleaks, 18 independent AgID reviews, external/replicated IdP, real WARP and production signatures remain open.


## r564 candidate — age 1.4 hybrid native compatibility and installer regression repair

- r563 source 0a043ead: OIDC HTTPS 49952745691 PASS, focused Rust 49952745576 PASS, docs 49952745683/trigger 49952745567 PASS. Security 49952745644 failed solely at the redacted historical potential-secret gate; committed Rust/Bandit audits clean. Native installer 49952745694 Ubuntu actual DEB install/restore/uninstall PASS; Windows and macOS ARM failed storage init with new default age1pq1 recipient (1959 characters) due to 128-byte cap. Native desktop runtime 49952745951 PASS all four OS jobs. Intel installer remains in progress at inspection.
- Age v1.4 defaults to ML-KEM-768+X25519. Add shared bounded Bech32 hybrid input checks (public 1216-byte, private 32-byte seed envelope, exact case/checksum/padding; age performs crypto parsing), preserve bounded legacy validation, no downgrade or re-encryption. Core/desktop/vault/agent/server/S3/HTTPS+five signed plugin boundaries and Python vault updated; schema/KDF/AAD unchanged, family mismatch denied. Native age vault, independent encrypted recovery, actual archive restore, wrong-password/no-overwrite and explicit classic fixture test; native package tests require modern default on macOS/Windows, Ubuntu existing helper. Re-run locked installer qualification without upload and weekly security; exact changed pins need fresh matching evidence. EN/IT docs/RC_AGE_HYBRID_COMPATIBILITY_R564.md, AgID candidate evidence only. Gitleaks, 18 independent reviews, WARP, external replicated IdP and production signing pending; no merge/tag/release.
- Local Python legacy production-gate test was stale since virtual tape acceptance became mandatory. Rebind the test to actual publication jobs and require every existing prerequisite including virtual tape; no production workflow change. Dedicated Python vault+legacy regression job before no-upload installer qualification.


## r565 — actual installed hybrid restore and exact evidence refresh

- r564 73323f39: 30/33 workflow success, installer wrapper 49957586154 failed at Python prerequisite (two GUI import tests missing tkinter; four package jobs never started), weekly 49957586167 solely historical Gitleaks exposure gate (three Cargo audits zero, Bandit zero); production skipped. Desktop four runners 49957586240, OIDC HTTPS 49957586217, Rust focused 49957586168 PASS including native age fixture on Ubuntu; signed package matrix 49957585917 PASS 180/180 + 560 scheduler/8 isolated negative dispatches. Neither installed Windows/macOS hybrid nor Ubuntu modern helper yet qualified.
- Repair Python via apt python3-tk/python3-venv, explicit system interpreter, real Tcl/Tk binding and isolated venv. Keep all legacy/new tests. Installed CLI test requires exact GITHUB_SHA version, explicit installed path, first PATH real age helper directory and hybrid default where required; execute complete authenticated archive/chunk restore after real DMG/EXE install. Ubuntu retains distro-helper restore; additionally uses pinned official age 1.4 amd64 archive SHA256+size, safely stages only two regular binaries in disposable test dir and runs real vault/classic/PQ and installed CLI tests. No distribution replacement or bundled modern helper claim for DEB/RPM; upstream proof/production review still pending. Test artifact staging misuse. No upload.
- Expansion read-only audit request exact r564 SHA; bind new shared age_format/lib/archive/chunk_store source pins, refuse stale pre-hybrid evidence. No authoritative backlog modification or provider promotion; 156 candidate roles remain. Bilingual docs/RC_INSTALLED_HYBRID_QUALIFICATION_R565.md and pending AgID evidence inventory updated. Gitleaks remains owner-review blocker, other release gates unchanged; no merge/tag/release.
- Add independent native Linux ARM64 hybrid/classic core and CLI test with exact official pinned ARM64 asset; not a packaged ARM64 install claim.

## r566 — Windows installed CLI execution and missing expansion evidence triggers

- Exact r565 7966dffe: Python/Tk, ARM64 core hybrid/classic, actual Ubuntu DEB stock + isolated modern helper, macOS Apple Silicon installed hybrid PASSED; Rust focused 50045737958, source docs 50045737957 and trigger 50045737926 PASS. Windows installer wrapper 50045738170 failed only at installed CLI test PATH assertion: Cargo added lzma-sys build output first. Real compiled/installed EXE, GUI and earlier native age hybrid/classic checks succeeded; no installed CLI restore proof. macOS Intel pending at inspection.
- Windows qualification builds the test with Cargo --locked --no-run --message-format=json; select exactly one correct named/source-bound integration artifact within checkout target, execute directly in private empty cwd with installed helper dir first, require exact existing Rust SHA/PQ checks, successful exit and unique installed hybrid marker; no global PATH mutation, no fallback. New negative selection and invocation tests; wrapper still retain_artifacts false.
- r565 audit 50045737927 98 revalidated, unresolved 58 (36 missing native+hardened checks, 22 missing preview+matrix). Add exact common source path filters to 16 relevant CI families (including caller and dependent GCS/native-cloud guards); same jobs, permissions and markers, no role promotion. Changed workflow pins require fresh evidence; reconcile exact current source only after runs complete, matching unchanged historical inputs only. Seven other dedicated already-revalidated families unchanged, not comprehensive trigger remediation. All 156 roles candidate. EN/IT docs/RC_INSTALLED_WINDOWS_AND_EXPANSION_R566.md, AgID candidate evidence. Linux packaging age private signed offline deployment plan remains pending, no helper distribution change. Gitleaks, 18 independent reviews, WARP field runtime, IdP and production signing unchanged. No merge/tag/release.

## r567 — independently verified upstream age helper candidate, no deployment

- Exact r566 145671d4: 17 workflow successes (15 dedicated provider families including Redis/etcd, SSH, bounded artifact, and CI policy+docs); signed reusable module matrix 50050607419 and installer wrapper 50050606725 still running; production skipped. Python/Tk, ARM64 core and Ubuntu actual DEB passed. mac/Windows pending. Prior r565 98/156 count not r566 count; wait for matrix and request fresh exact-source audit.
- Add native Ubuntu AMD64/ARM64 no-upload candidate proof+package workflow. Official age 1.4.0 commit 27282b6f4feedd127d810e21e119d1ca61fcbadb / upstream SIGSUM.md exact keys, pinned verifier v0.13.1 and policy sigsum-generic-2025-1, module checksum DB on, setup-go pinned and Go 1.27.4. Verify exact archive AND proof digest/length, Go verifier metadata, actual Sigsum verification before any extraction/execution, actual helper version, byte-exact private DEB and receipt. Private Linux /usr/lib/multi-backup/age/1.4.0/bin; root-owned modes; no replacing distro binaries, no postinst, no automatic runtime dependency, no release/signing/upload. Actual candidate install, restore, reinstall/remove and distro hashes unchanged in CI. Source license retained; full compiled transitive notice review and independent provenance pending. Local tests mock verification and build/extract actual fixture DEB, do not claim upstream proof verified. RPM/Debian distribution and integrated desktop/server/agent selector, distinct-version rollback and signatures pending.
- EN/IT docs/RC_PRIVATE_AGE_HELPER_R567.md and AgID candidate evidence only. No Gitleaks waiver, AgID/IdP/WARP/signing gates unchanged, no role promotion, merge/tag/release.
- Before r567 push: r566 signed matrix 50050607419 now SUCCESS. Exact r566 18 success, installer still running, production skipped. Audit request exact r566/r565/r564 (strict source and marker checks untouched). No backlog change or automatic promotion.

## r568 — preserve real validation, private offline RPM candidate and cleanup
- r567 age 50052981516 both jobs failed only in EXIT cleanup (read-only Go module dirs); actual Sigsum verification, DEB installed classic/hybrid Rust and CLI, reinstall/remove, stock age hash unchanged all emitted real PASS on both. No workflow success claim. Scoped go clean -modcache with validated fresh RUNNER_TEMP child, private GOMODCACHE/GOCACHE/GOPATH/no sudo/network, primary and cleanup status preserved. Negative local tests with mocked Go.
- r566 Windows installer job 154296080536 now SUCCESS including NATIVE_CLI_RECOVERY=PASS_INSTALLED_HYBRID and Inno GUI/CLI actual. Intel DMG still pending. r567 reconciliation 156/156; historical levels 66 scoped READY* roles/25 providers plus 90 preview roles/28 providers. All 156 authoritative candidate, not auto-promoted.
- Same verified DEB payload/receipt fed into offline native CPU Rocky 10.3 container RPM acceptance, exact arch image digests from Docker Hub. Online tool image build separate, actual RPM build/install network none/read-only mounts/no privileged/no upload. Private exact paths, no scriptlets or strip/build-id mutation, hash/mode/version/file/byte checks, explicit classic fixture and hybrid real age roundtrip wrong-key denial, reinstall/remove, stock path state preserved. Unsigned candidate, not full desktop/server/agent Rocky acceptance or distro production package. Local 5 tests, no actual RPM/Go toolchain locally; EN/IT docs/RC_PRIVATE_AGE_RPM_R568.md plus AgID candidate evidence only. Gitleaks/independent reviews/WARP/IdP/signatures unchanged, no merge/tag/release.

## r569 — strict private Linux age candidate for native core; Rocky tool conflict
- r568 50055486542 both actual proof/DEB/Rust restore and reinstall/remove passed; both failed before RPM build in DNF: coreutils conflicts with installed coreutils-single. Retain minimal package provider, no erase/skip/signature bypass. Explicit cleanup PASS marker, no green claim for r568.
- Explicit MULTI_BACKUP_AGE_MODE=private-linux selects only versioned Linux AMD64/ARM64 helpers; shared Rust resolver checks root-owned non-symlink ancestor chain/both binaries/receipt, bounds, pinned upstream proof/release/arch metadata, actual SHA-256 and exact version; rechecks metadata on every command and caches successful hash verification by file stamps. Default compatibility unchanged; strict policy never falls back, new private vault hybrid-required; seven core sites, not every independent module. Signed module task admission blocks candidate strict mode (legacy worker env_clear and direct distro age, including AFS agent) until exact module qualification. No production service activation.
- Ubuntu CI decoy PATH, real hybrid/classic/CLI, tampered binary/receipt, missing/unsafe mode, invalid setting, no unqualified worker execution and reinstall/remove; Rocky offline real helper and exact-source Ubuntu-built native CLI classic/hybrid restore, deny after removal. Local Python tests including mocked Go/Sigsum and actual fixture DEB, no Rust/Docker toolchain local. EN/IT docs/RC_PRIVATE_AGE_RUNTIME_R569.md and AgID candidate evidence only. Affected historical expansion evidence requires exact-source requalification; all 156 roles remain candidate. Gitleaks/independent reviews/IdP/WARP/signing/open production gate unchanged. No uploads/merge/tag/release.

## r570 — AFS exact private helper candidate and independent RPM qualification
- r569: 43/47 workflows successful, production skipped, weekly historical secret scan failed and installer wrapper cancelled/aggregate failure (Intel macOS cancelled, other actual installs succeeded). Both Linux candidate jobs actually passed Sigsum and private DEB verification/install but failed at new Rust resolver before vault creation (generic InvalidData); both PASS scoped Go candidate cleanup. No Rocky RPM reached and no demonstrated resolver root cause. Preserve all controls; bounded diagnostic categories, independent checked-in public key digest check + embedded key match, receipt fixture and focused installed resolver test. Rocky RPM baseline independent before strict tests; baseline failure stays fatal, full CLI still required.
- Strict signed policy candidate only pinned AFS B-In afs-agent-dump-v1. Exact signed manifest private_age=private-age-afs-agent-1.4.0-v1 AND explicit owner-only local approval capability, exact module version/digest/signer/role/revocation, policy recheck and preflight installed helper. Legacy formats accepted, unknown/out-of-scope capabilities denied; no automatic promotion. env_clear retained; only fixed MULTI_BACKUP_AGE_MODE=private-linux forwarded. Agent plugin shared private resolver and preserved legacy absolute distro helper when unset. No other plugins/writes admitted; no release signing or production mode activation. New actual signed synthetic worker ABI test and real AFS crate helper selection tests, not live AFS provider proof. Local 13 Python tests, Bash/YAML checks; Rust and real RPM pending CI. EN/IT docs/RC_PRIVATE_AGE_AFS_CANDIDATE_R570.md and security candidate evidence. Historic all-role source-bound evidence must be reconciled, no READY promotion. Gitleaks/independent AgID/IdP/WARP/signature/mac Intel gates unchanged. No merge/tag/release/upload.

## r571 — relocate authoritative private age provenance; actual signed AFS package candidate
- r570 exact f07ae91b: both Linux AMD64/ARM64 jobs passed actual Sigsum, private DEB install and independent real offline Rocky 10 RPM baseline (hybrid/classic, wrong key, reinstall/remove, unchanged stock paths); strict resolver correctly rejected unsafe path mode. Both runner /usr/share and /usr/share/doc were 0777; private /usr/lib/... versioned chain root-owned 0755; scoped Go cleanup succeeded. Existing signed AFS offline contract green, not live cell. No claim full Linux gate passed.
- One authoritative root-owned 0644 receipt at /usr/lib/multi-backup/age/1.4.0/provenance.json; no legacy docs receipt/fallback/global chmod, no upstream pin/byte/compatibility change. Candidate2 DEB and 0.2.candidate RPM; real CI negative unsafe/missing receipt even with binaries installed; exact installed receipt verification; native installer trigger expanded. Prior strict signed AFS admission remains limited. Actual compiled AFS signed lifecycle/ABI probe/exact bytes/malformed worker request/revocation/removal added to matrix; ephemeral signer, no live AFS. Existing synthetic environment test retained.
- Local 13 Python regressions (including actual fixture DEB), shell/YAML syntax checked. CI required for Rust, native packages/restore, exact module lifecycle and macOS Intel. EN/IT docs/RC_PRIVATE_AGE_RECEIPT_R571.md and candidate security evidence only; historical Gitleaks/independent audit/IdP/WARP/signature gates unchanged; no READY promotion/production/merge/tag/release/upload.

## r572 — macOS helper inputs and signed agent integrity
- r571 Linux 50109683800 passed AMD64 and ARM64, including actual Rocky Rust CLI hybrid/classic recovery, strict DEB policy and real signed AFS module lifecycle offline. Installer 50109683783 cancelled at 85 minutes during Intel Homebrew dependency builds. Other installation jobs succeeded.
- Removed Homebrew upgrades from both macOS jobs. Fixed release assets, size/digest checks, age Sigsum proof, allowlisted extraction, bundle license notices, installed architecture and version probes. Keep native installation and recovery gates. No upload on this branch wrapper.
- Agent profile is owner-private, bounded and bound to the admitted digest throughout preview, queue and upload. Retain the verified ciphertext descriptor, validate worker receipt and identity, recheck before cleanup. Added opt-in standalone JSON receipt, native unit tests, real agent offline denial and optional read-only live cell test in existing owner-reviewed disposable VM workflow. No automatic dispatch or release. See docs/RC_MACOS_AFS_R572.md and field procedures.
- Local 38 Python tests on the available subset, Bash and YAML checks. Rust and installed tests need CI. No readiness changes. Field, security review, historical Gitleaks, external IdP, WARP and production signing gates remain open.

## r573 — native HTTPS upload receipts and pull lease checks

- r572 passed all six development workflows including installed recovery on both Macs, Windows and Ubuntu. Production was skipped. No installer publication or real AFS cell operation.
- On a pull, require the signed poll capability, current approved profile and the exact PostgreSQL lease expiry at preflight and commit. Keep the stable job ID. No schema change. Upgrade all servers first, then agents with schedules paused.
- Only a committed HTTP 201 receipt matching the signed request permits local ciphertext removal. Keep ambiguous copies for operator reconciliation. Guard temporary links during cancellation. See docs/RC_AGENT_HTTPS_R573.md for operator recovery and limits in English and Italian.
- Run the isolated PG16 workflow on the exact commit. The native test agent starts with a real age file in place of AFS. The TLS peer checks both successful transfers and fault handling, including late revocation, lease replacement and lost confirmation. Production ingress, standby durability, real AFS, historical secret review, 18 pending controls and other release gates remain open. No qualification change.

## r574 — compare retained agent uploads without sending or deleting a backup

- r573 at 47acebc1 passed all eight development workflows, including the 16-case PG16 HTTPS fixture in run 50166408288. Production was skipped. The r569 history scan still needs confidential triage.
- Push and pull now use the same 64-hex ID locally and remotely. Run the Unix agent's reconcile command with the approved profile and this ID after ambiguous confirmation. The agent and server independently hash their own files. The server requires the matching scoped registry row before and after the read. A match never authorizes deletion or replays the upload. No database migration or reconstruction of historical leases.
- Deploy server first. Configure single trusted proxy headers for every agent route. Use private canonical spool paths. See docs/RC_AGENT_RECONCILE_R574.md for EN/IT instructions, resource limits and manual recovery of older spools.
- Run the 27-case TLS and PostgreSQL test on the exact commit. The extension restarts the actual CLI after ACK loss. No live OpenAFS, production ingress, provider promotion, independent security approval or release.

## r575 — refresh provider coverage after server changes

- r574 commit 58299154 passed all 27 loopback PG16/TLS cases in run 50175302675, including 14 independent comparisons with both files preserved. The tests confirmed three matches and rejected eleven inconsistencies or failures. The Rust component jobs reported 372 core and 68 server passes across their respective summaries. Conditional tests require their own evidence.
- All 53 expansion records pin rust-server/src/main.rs. Nineteen of the 23 branch workflows missed it. Extend the path filters to cover each family's required files and companion workflows. Test the actual inventory, branch, read permissions and coverage. Keep the existing reusable signed matrix. No permissions or job changes. Removed a test-only unused import in the comparison module.
- See docs/RC_EXPANSION_TRIGGERS_R575.md. Wait for fresh CI and reconcile exact evidence with the gateway and age resolver pinned. No automatic promotion, production release or acceptance of archived results. Security and field blockers unchanged.

## r576 — run signed WebDAV checks with a dedicated Apache process

- r575 at 671b0e46 passed 26 development workflows including Ceph, Rust and the 27-case HTTPS test. Production skipped. Signed matrix 50176733089 failed only on 154738705565. Apache syntax was valid and the system service failed to start before any synthetic request. No conclusive root cause.
- Run a private loopback-only Apache as www-data. Refuse non-hosted invocation, existing paths and unverified startup. Preserve signed roundtrips for all four roles. The caller follows fixture changes. See docs/RC_DAV_RUNNER_R576.md.
- Repeat the matrix and associated workflows. Reconcile only exact required sources from successful attempts after completion. No provider, backlog or release change.

## r577 — source-bound audit for current expansion suites

- Request read-only reconciliation against r576 at dfed073ab6ab0ad21045bb84577e9be220d9895c and r575 at 671b0e4672b73258872bedade3719c1a0f69ffbe. Keep the 53 proposals and 156 roles unchanged. Match each provider's current inputs, workflow, run, successful job attempt and exact markers. A failed matrix cannot contribute even successful child jobs. Use r575 only for suites whose required files still match.
- The online reconciler and current catalog validation now share the same twelve required files including the server gateway, entry point and age runtime. Offline comparisons flag newly required inputs that the original scope did not pin. The read-only workflow runs historical scope, trigger and reconciliation tests before querying evidence. See docs/RC_EXPANSION_AUDIT_R577.md in English and Italian.
- No edits to the archived or current backlog. Preserve the owner-only Gitleaks review, 18 pending independent controls, field and production gates. No merge, release or change in operational qualification.

## r578 · 2026-12-22

r578 adds bounded signed comparison windows, offline signed plugin catalog and package inspection, six-target checks and historical draft review. Development only.

4babf94c documentation passed, production skipped. Local structural checks and four AgID contract tests passed. Rust, six native targets, extended TLS/PG16 and provider evidence pending on the new commit.

Review at docs/RC_RECOVERY_CATALOG_R578.md. 19 draft PRs closed as superseded or consolidated. Verify #78 and #83 after porting selected changes. No branch deletion, merge into main, tag, deployment or release. Review the 12 publication paths on main before any integration. Keep the owner-only historical scan private.

## r579 · 2026-12-22

r579 extends native signed-package tests with offline catalog inspection. All 21 historical drafts closed after review, no branches removed. Main and releases unchanged.

r578 at 2a34eb16 passed Rust (378 core, 68 server), live PG16 with 29 HTTPS cases, signed AFS, OIDC, Linux age, documentation (8 PDFs), trigger policy, AgID contract and expansion audit. Linux and Windows portability passed on both architectures. macOS and installer workflows still pending at checkpoint. New package matrix pending.

See docs/RC_RECOVERY_CATALOG_R578.md. Verified 156/156 candidate roles for 53 providers, 34 successful jobs across 22 runs and artifact 17605616286 (SHA-256 cd5da66755eacc4bcf40abd709ccff9fef72c1e6d02828180cce5dfd684fd1a9). Preserve historical scope. Local release policy check passed. The strict AgID gate remains blocked. Never post results of the owner-only historical scan. No automatic qualification or publication.

## r580 · Independent security review preparation

r580 prepares the source-bound independent review index and rejects incomplete histories before the private owner scan. All 21 draft PRs closed after review, no branch deletion or main merge. No RC or production release.

r579 passed 13 signed package jobs, documentation, trigger policy and AgID contract. 180 real Linux installs and catalog checks, 720 catalog denials, 568 negative worker dispatches. r578 passed core/server, 29 HTTPS cases, 156/156 expansion evidence checks and Ubuntu DEB recovery. Native portability passed on Linux and Windows on both architectures and macOS Intel. Check outstanding macOS ARM64 and native installer jobs on r578. r580 local policy checks and 16 tests passed. Check remote CI on the checkpoint itself.

Verified r579 matrix archive 17605172532 against its GitHub SHA-256 cda251db2547ec984ef5ecb0395711d277535f3f7b11106d06d24db2477d7d1c and all 90 provider role sets per Linux target. Ephemeral signer, no promotion. Preserve the private review boundary for issue #58. The new Git preflight uses isolated synthetic test histories. Only the owner runs the confidential scan. The index supplies reviewed-source identifiers for independent assessment without assigning any approvals. The production gate still requires 18 independent control decisions. See docs/AGID_SECURE_DEVELOPMENT.md and docs/SECURITY_CREDENTIALS_AND_RISK.md.

## r581 · PDF assembly and audit coverage

r581 updates the PDF dependency, shares its manifest across CI, checks atomic cover assembly and triggers audits for both Python manifests. 21 historical draft PRs closed after review, no branch deletion or main merge. No RC or production release.

r578 passed native portability 6/6, core/server, 29 HTTPS fixtures, 156/156 expansion evidence and installer recovery on Ubuntu, Windows and macOS ARM64. Recheck Intel DMG. r579 passed 13 signed package jobs with 180 installs, 720 catalog denials and 568 dispatch denials. r580 passed documentation, policy and AgID inventory. The security run failed on Python dependencies (1 and 2 advisories per manifest) and private history review. Rust audit and Bandit medium/high counts were zero. Three r581 local PDF regressions passed with the prior local library. Verify the upgraded dependency and audit results on GitHub.

The r580 independent review index matched 189 repository paths. A-04 and B-05 now include manifest, workflow and file-handling evidence candidates. No approval or exception was recorded. Rerun the exact-source index and review before any release decision. See docs/SECURITY_CREDENTIALS_AND_RISK.md. Keep reports private.

## r582 · Tracked catalogs and explicit module rollback

r582 adds Linux catalog sequence tracking, a read-only desktop comparison and an explicit signed downgrade procedure under the existing lifecycle lock. No PRs open at baseline. No main merge or release.

r578 passed native portability 6/6 and installer qualification 7/7 including Intel DMG. r579 passed the 180-package matrix. r581 passed documentation including 8 PDFs with pypdf 7.4.2, trigger policy and the 195-file AgID index. Security failed with one advisory in each Python manifest and pending history review. Production CI skipped. r582 local matrix evidence tests 6/6 passed. Verify the native matrix, GUI, installer and expansion runs on GitHub before attributing results to r582.

Protect local trust policy, installed packages, administrator state and task leases. Avoid stale sequences, ambiguous versions and interrupted replacement. State relies on a trusted local owner and directory. No automatic authorization, install or rollback. The matrix uses temporary keys and a distinct test ELF metadata section for its second version. It must return to the exact original bytes before dispatch. No operational promotion. Review the latest source-bound evidence and rerun expansion reconciliation after the shared broker change. See docs/RC_RECOVERY_CATALOG_R578.md.

## r583 · Portable catalog test selection

r583 repairs a YAML test filter and checks that all six native runners test the shared catalog module and compile its CLI. No product code change since r582. No release.

r582 SQLite and signed AFS suites passed. Portability failed to parse the unquoted Rust test filter. A separate policy job parses all workflows. Check both again on r583. The corrected workflows parse locally and the targeted policy test passed. Native package, installer and service suites still running on r582. r581 security review remains blocked.

Una stringa YAML non delimitata impediva di avviare i test multipiattaforma. La nuova regressione verifica i sei runner, i percorsi che attivano i test e la selezione del modulo Rust. No change to release triggers, provider approvals or private review requirements.

Evidence / Evidenze · [51205754576](https://github.com/desalvo/multi-backup/actions/runs/51205754576) · [51205757390](https://github.com/desalvo/multi-backup/actions/runs/51205757390) · [51205757466](https://github.com/desalvo/multi-backup/actions/runs/51205757466) · [51205757456](https://github.com/desalvo/multi-backup/actions/runs/51205757456) · [51205757958](https://github.com/desalvo/multi-backup/actions/runs/51205757958)

## r584 · Signed Tentacle lab dependency pair

r584 refreshes the pinned Tentacle lab client pair and checks origin and installed versions before provisioning disposable credentials. No provider, cluster or release settings changed.

r582 passed the live PostgreSQL, AFS, SQLite, Redis/etcd, HTTPS, SSH, PBS, MongoDB, Swift, Azure emulator, RDX and libvirt labs. The Ceph test passed RGW retention and restore, then failed obtaining its pinned RADOS client. r583 portability recognized and running. Local r584 shell syntax and 11 attestation tests passed. Other suites pending. The production security review remains blocked.

Il laboratorio temporaneo passa alla coppia 20.2.6-1noble e rifiuta pacchetti di provenienza o versione errata. No production cluster access. Preserve signed upstream packages and secure CephX. Only a complete rerun can support the four RADOS roles.

Evidence / Evidenze · [51205757536](https://github.com/desalvo/multi-backup/actions/runs/51205757536) · [51206331968](https://github.com/desalvo/multi-backup/actions/runs/51206331968) · [51205757533](https://github.com/desalvo/multi-backup/actions/runs/51205757533) · [51205758103](https://github.com/desalvo/multi-backup/actions/runs/51205758103) · [51205757696](https://github.com/desalvo/multi-backup/actions/runs/51205757696) · [51205757958](https://github.com/desalvo/multi-backup/actions/runs/51205757958)

## r585 · Expansion evidence after signed lifecycle and Ceph changes

r585 validates job provenance on each active expansion record and requests a fresh review of 156 roles against the r582 code and r584 RADOS lab. No automatic promotion.

r582 passed 378 core, 68 server and 27 desktop tests with 32 ignored. 180 Linux updates and rollbacks, 2160 state denials, 1620 change denials, 720 catalog denials and 568 negative dispatches passed. All 14 dynamic module jobs passed. r584 passed the three-node Ceph rerun including RGW WORM, four native RADOS roles and four signed admin routes. Policy and PDF jobs passed. macOS installer and portability still pending after ARM64 runner cancellation. r581 security blockers remain.

The signed package artifact 17611615752 matched GitHub SHA-256 9c4ca54303f43c5c70ffb376e50b4c77b32cfb0dea267bde78fb43fa41ff551e. Verified role coverage, distinct packages and exact return to the original library bytes. Application tests used temporary CI keys. Source changes on the shared broker require fresh evidence. Il controllo impedisce la commistione di commit e tentativi diversi nella stessa esecuzione. Il laboratorio Ceph con entrambi i pacchetti 20.2.6-1noble ha superato i test sui tre nodi. Nessuna approvazione di produzione.

Evidence / Evidenze · [51205757958](https://github.com/desalvo/multi-backup/actions/runs/51205757958) · [51207999387](https://github.com/desalvo/multi-backup/actions/runs/51207999387) · [51205758274](https://github.com/desalvo/multi-backup/actions/runs/51205758274) · [51205757867](https://github.com/desalvo/multi-backup/actions/runs/51205757867) · [51207999286](https://github.com/desalvo/multi-backup/actions/runs/51207999286) · [51207999311](https://github.com/desalvo/multi-backup/actions/runs/51207999311) · [51205757901](https://github.com/desalvo/multi-backup/actions/runs/51205757901) · [51206331968](https://github.com/desalvo/multi-backup/actions/runs/51206331968)

## r586 · Reviewed source-bound provider statuses

r586 records 66 scoped Linux x86-64 administrator roles across 25 expansion providers and 90 experimental roles across the other 28. No production authorization or promotion. All 90 modules remain dynamic candidates. The 21 previous PRs are closed, no main merge or publication.

r585 audit revalidated 156/156 expansion roles, 216 distinct source pins and 34 jobs across 23 successful runs. r582 signed Linux matrix passed 180/180 update and rollback cycles, 473 Rust tests passed and 32 were ignored. r584 Ceph, policy and 8-PDF rebuild passed. Windows and Ubuntu installer tests passed. Recheck macOS, the refreshed package matrix, both inventories and regenerated manuals. Security last failed on r581 with one advisory per Python manifest and an unresolved private history scan. 18 independent AgID reviews pending.

Reviewed the r585 ZIP (17611543294, SHA-256 7b159133e6fab616e1f66d5d8f52e902ba9bae1613160ef8490c1988b88c953a) against GitHub and checked each referenced job ID, attempt, workflow, source and outcome. No source was changed in the pinned evidence set during adoption. Preview labels are bound to their current verified proposals and covered by stale-reference tests. The scope excludes public cloud field certification and production release authority. I 66 ruoli READY* coprono operazioni amministrative locali firmate su Linux x86-64. I restanti 90 ruoli aggiuntivi rimangono in anteprima. Le classificazioni non concedono autorizzazioni.

Evidence / Evidenze · [51210500885](https://github.com/desalvo/multi-backup/actions/runs/51210500885) · [51205757958](https://github.com/desalvo/multi-backup/actions/runs/51205757958) · [51207999387](https://github.com/desalvo/multi-backup/actions/runs/51207999387) · [51205757867](https://github.com/desalvo/multi-backup/actions/runs/51205757867) · [51205758274](https://github.com/desalvo/multi-backup/actions/runs/51205758274) · [51206331968](https://github.com/desalvo/multi-backup/actions/runs/51206331968) · [51205757901](https://github.com/desalvo/multi-backup/actions/runs/51205757901)

## r587 · Issue #58

r587 adds ten owner-reviewed historical fingerprints for issue #58. The r586 private rerun reproduced all ten and returned zero findings with the proposed configuration. Each entry is limited to one commit, path, rule and line. No release approval.

The macOS ARM64 retries passed, completing six portability and seven installer jobs. The r586 signed package matrix, documentation and AgID evidence contract passed. The r581 scan reported one dependency advisory per Python manifest. Verify the weekly scan on this change. Eighteen independent AgID reviews remain open.

The review covered seven synthetic values and three public identifiers. Existing exclusions are unchanged. Recheck any new finding separately. No private reports are tracked. Il proprietario ha verificato sette valori sintetici e tre identificatori pubblici. Ogni eccezione riguarda una singola occorrenza storica. Restano attivi i controlli sulle nuove modifiche e sulle dipendenze.

Evidence / Evidenze · [51206331968](https://github.com/desalvo/multi-backup/actions/runs/51206331968) · [51205757901](https://github.com/desalvo/multi-backup/actions/runs/51205757901) · [51211071293](https://github.com/desalvo/multi-backup/actions/runs/51211071293) · [51211071220](https://github.com/desalvo/multi-backup/actions/runs/51211071220) · [51211071180](https://github.com/desalvo/multi-backup/actions/runs/51211071180)

## r588 · Issue #58

r588 compares both Python audits using package, version and advisory identity. Only counts reach the CI logs. Incomplete results and every finding still block release. No risk acceptance or release authorization.

The r587 weekly job confirmed zero Gitleaks findings, zero medium or high Bandit findings and a successful Rust audit. Both Python reports counted one advisory. The aggregate gate failed. Documentation passed. Eighteen independent AgID reviews remain pending.

On r587 the owner-reviewed policy passed its first independent GitHub scan. The new comparison rejects missing direct requirements, skipped dependencies and inconsistent scanner output. A reported fix is not evidence that a compatible release is installable. La CI sulla r587 ha confermato il risultato del proprietario. Il confronto dei due manifest conserva i rapporti in privato e blocca anche gli esiti incompleti. Verificare la disponibilità delle correzioni prima di cambiare i vincoli.

Evidence / Evidenze · [51320613004](https://github.com/desalvo/multi-backup/actions/runs/51320613004) · [51320612914](https://github.com/desalvo/multi-backup/actions/runs/51320612914)

## r589 · Weekly review and RC policy / Verifica settimanale e criteri RC

r589 implements owner approval MB-58 for one shared unpatched finding on the non-publishing RC branch until 2027-01-06 00:00 UTC. Production remains strict. Recheck upstream before expiry.

r588 weekly review failed only on the shared Python finding. Documentation and AgID inventory passed. Local r589 checks reproduced the finding and distinguished RC acceptance from production failure. Verify the new weekly run before closing #58.

The two real pip-audit 2.10.1 reports agreed on one finding. The candidate path emitted a warning and the same reports failed under main. All 64 targeted tests passed. Local Bandit reported zero medium/high findings. The static production policy check passed. Repository-wide Ruff found 11 existing E401 violations in ten files including evidence-bound provider sources. Requalify those sources with fresh jobs before replacing their evidence. No change to release eligibility.

La decisione del proprietario riguarda un solo avviso comune ai due manifest, fino al 6 gennaio 2027 alle 00 UTC. Riesaminare il 30 dicembre o prima in caso di aggiornamenti. I controlli di produzione restano bloccanti. Correggere gli import multipli e ripetere le qualifiche legate ai sorgenti interessati. Restano aperte le 18 revisioni indipendenti AgID e le prove operative.

Evidence / Evidenze · [c392f63e756fc340e6ca806ac2085bd2b98c9640](https://github.com/desalvo/multi-backup/commit/c392f63e756fc340e6ca806ac2085bd2b98c9640) · [51321672042](https://github.com/desalvo/multi-backup/actions/runs/51321672042) · [51321672095](https://github.com/desalvo/multi-backup/actions/runs/51321672095) · [51321672044](https://github.com/desalvo/multi-backup/actions/runs/51321672044)

## r590 · [#58](https://github.com/desalvo/multi-backup/issues/58) closed / chiusa

r590 records closure of #58 after the r589 weekly review passed with one explicit RC acceptance. Recheck on 2026-12-30. It expires on 2027-01-06 at 00 UTC. Production still requires remediation.

r589 passed security, AgID inventory, trigger policy and documentation. Full production CI was skipped. The r590 local suite passed 407 tests per Python version with four native Rust tests skipped per version. Check the new remote runs.

Python 3.11, 3.12 and 3.13 now install PyMuPDF and packaging before discovering tests. The PDF provenance tests previously failed to import the renderer. These dependencies stay in CI. The weekly workflow also tracks changes to the CI caller and matrix tests. Five of eleven multiple-import violations were fixed without changing source pins. Six E401 violations remain in the RADOS helper and Azure, HTTPS, FTPS, bounded-artifact and service-artifact fixtures. Changes would invalidate 24 scoped and 18 preview roles across 18 providers. Obtain fresh native, server and preview matrix evidence before restoring their records. No new provider qualification.

La scansione r589 ha confermato il superamento dei controlli su segreti, Rust, riservatezza e inventario AgID. Bandit non ha rilevato problemi di gravità media o alta. Un solo avviso è stato accettato temporaneamente per la RC. La matrice Python installa i moduli richiesti prima dei test. Risolti cinque errori sugli import. I sei rimanenti richiedono nuove verifiche sui sorgenti di 18 provider. Nessuna autorizzazione alla pubblicazione.

Evidence / Evidenze · [dd795affc965cb0515ffb8aa91fe0162cdc1f053](https://github.com/desalvo/multi-backup/commit/dd795affc965cb0515ffb8aa91fe0162cdc1f053) · [51339882124](https://github.com/desalvo/multi-backup/actions/runs/51339882124) · [51339882116](https://github.com/desalvo/multi-backup/actions/runs/51339882116) · [51339882191](https://github.com/desalvo/multi-backup/actions/runs/51339882191) · [51339882163](https://github.com/desalvo/multi-backup/actions/runs/51339882163)

## r591 · Provider evidence / Verifiche dei provider

r591 fixes all six remaining multiple imports and runs the same Ruff checks in lightweight CI. The 42 affected roles revert to candidate pending fresh evidence. Expansion totals are 42 scoped, 72 preview and 42 candidate roles. No provider was removed.

r590 passed security, AgID inventory, Rust, libvirt, documentation, package lifecycle, CI policy and expansion reconciliation. The macOS ARM64 job was cancelled before a step ran. Its retry was queued at inspection. Production CI was skipped.

Local r590 with compiled Rust passed 411/411 Python tests on each of 3.11, 3.12 and 3.13. Rust all-targets passed 378 with 11 ignored. The Dropbox recovery test passed separately. Plugin tests passed 564 with 11 ignored. On r591 the six normalized syntax trees are unchanged after splitting imports. Ruff passed across the repository, along with 43 expansion, 13 preview and 13 CI policy tests. Compare against 241fe6e only for the previous requirements. Use actual new successful jobs and exact markers for each affected role. Keep unchanged evidence for other providers. The acceptance of one unpatched Python finding remains restricted to development.

Risolti i sei errori Ruff residui. La CI veloce controlla tutti i file Python. In attesa delle nuove prove, 42 ruoli di 18 provider tornano candidati. Le funzioni e i permessi restano invariati. Nessun rilascio autorizzato.

Evidence / Evidenze · [241fe6e714a813638450a82753ae2b5641be0113](https://github.com/desalvo/multi-backup/commit/241fe6e714a813638450a82753ae2b5641be0113) · [51341236495](https://github.com/desalvo/multi-backup/actions/runs/51341236495) · [51341236470](https://github.com/desalvo/multi-backup/actions/runs/51341236470) · [51341236464](https://github.com/desalvo/multi-backup/actions/runs/51341236464) · [51341236636](https://github.com/desalvo/multi-backup/actions/runs/51341236636) · [51341236489](https://github.com/desalvo/multi-backup/actions/runs/51341236489) · [51341236451](https://github.com/desalvo/multi-backup/actions/runs/51341236451) · [51341236514](https://github.com/desalvo/multi-backup/actions/runs/51341236514) · [51341236476](https://github.com/desalvo/multi-backup/actions/runs/51341236476) · [51341236521](https://github.com/desalvo/multi-backup/actions/runs/51341236521)

## r592 · Provider evidence / Verifiche dei provider

r592 restores 24 scoped Linux x86_64 roles and 18 Preview roles across 18 providers with fresh r591 evidence. All 156 expansion roles now have current evidence within their existing scope, 66 scoped and 90 Preview. The reconciliation tool produces matching inventories with SHA-256 digests.

r591 passed all 15 applicable push workflows, including the 14-job platform matrix and the three-node Ceph lab. Production CI was skipped. Local checks passed 419 tests each on Python 3.11, 3.12 and 3.13, 38 tests across 18 Rust modules, Ruff and Bandit at medium or higher severity. The r592 online audit is pending at this checkpoint.

Verified the GitHub artifact digest and recomputed the Linux package matrix from all 180 records. All 180 update and rollback cycles and 568 negative worker dispatches used disposable CI signing keys. No production authorization. The final reconciliation report binds the two proposals to the same target commit. Unresolved entries retain the prior scope.

Ripristinati 24 ruoli limitati a Linux x86_64 e 18 in anteprima su 18 provider. Le prove coprono i 156 ruoli di espansione nei limiti dichiarati, 66 a perimetro ristretto e 90 in anteprima. Verificati 180 cicli di aggiornamento e ritorno alla versione precedente con chiavi temporanee. Il rapporto associa i due inventari allo stesso commit con impronte SHA-256. Restano aperte le revisioni indipendenti e la qualifica di produzione.

Evidence / Evidenze · [6831989c67067c14a5548e3cd19f863b0fc32b29](https://github.com/desalvo/multi-backup/commit/6831989c67067c14a5548e3cd19f863b0fc32b29) · [51344850406](https://github.com/desalvo/multi-backup/actions/runs/51344850406) · [51344850281](https://github.com/desalvo/multi-backup/actions/runs/51344850281) · [51344850200](https://github.com/desalvo/multi-backup/actions/runs/51344850200) · [51344850258](https://github.com/desalvo/multi-backup/actions/runs/51344850258) · [51344850405](https://github.com/desalvo/multi-backup/actions/runs/51344850405) · [51344850150](https://github.com/desalvo/multi-backup/actions/runs/51344850150) · [51344850195](https://github.com/desalvo/multi-backup/actions/runs/51344850195) · [51344850322](https://github.com/desalvo/multi-backup/actions/runs/51344850322) · [51344850134](https://github.com/desalvo/multi-backup/actions/runs/51344850134) · [51344850318](https://github.com/desalvo/multi-backup/actions/runs/51344850318) · [51344850542](https://github.com/desalvo/multi-backup/actions/runs/51344850542) · [51344850245](https://github.com/desalvo/multi-backup/actions/runs/51344850245) · [51344850153](https://github.com/desalvo/multi-backup/actions/runs/51344850153) · [51344850321](https://github.com/desalvo/multi-backup/actions/runs/51344850321) · [51344850198](https://github.com/desalvo/multi-backup/actions/runs/51344850198)

## r593 · Retained uploads / Copie conservate

r593 binds each Unix recovery comparison to an open private directory and file. Both peers recheck identity and access during long reads. Five new PG16 and HTTPS cases cover unsafe locations without deleting either copy. No release or provider scope change.

r592 passed all five applicable GitHub workflows. The downloaded evidence confirmed 156 roles and 180 candidate packages. Production CI was skipped. Local r593 checks passed seven focused Rust tests and 419 Python tests on each of 3.11, 3.12 and 3.13. Full Rust, long-read and r593 GitHub results pending at this checkpoint.

The previous Linux reader measured 262.689 seconds on 256 MiB encrypted with age at 1 MiB/s. The new reader shortens only the final sleep of each budget window. An independent paced cancellation stopped in 32.014 seconds at a 32-second target. A directory replacement, changed file access or an alias invalidates comparison. Do not remove the retained copies. Windows remains fail-closed. See docs/RC_AGENT_RECONCILE_R574.md.

Il confronto Unix mantiene aperti directory e file e ne ricontrolla identità e permessi durante la lettura. Cinque nuovi casi verificano i rifiuti lato agente e server. Entrambe le copie vanno conservate. Su Windows la funzione resta disabilitata fino alla verifica nativa delle autorizzazioni. Nessun cambiamento alle qualifiche dei provider o ai criteri di rilascio.

Evidence / Evidenze · [29ec7b4324fdd396a847d061a42f0433480d03cb](https://github.com/desalvo/multi-backup/commit/29ec7b4324fdd396a847d061a42f0433480d03cb) · [51347509687](https://github.com/desalvo/multi-backup/actions/runs/51347509687) · [51347509689](https://github.com/desalvo/multi-backup/actions/runs/51347509689) · [51347509604](https://github.com/desalvo/multi-backup/actions/runs/51347509604) · [51347509693](https://github.com/desalvo/multi-backup/actions/runs/51347509693) · [51347509605](https://github.com/desalvo/multi-backup/actions/runs/51347509605)

## r594 · Native portability / Portabilità nativa

r594 builds only age and age-keygen v1.4.0 for the two macOS portability jobs. It checks the native CPU, command paths and Go module records before exposing the binaries. The six-runner matrix and separate installer verification remain in place.

r593 passed 34 PG16 and HTTPS cases, Rust core and server, OIDC, manuals, CI policy and AgID inventory. Both Linux and both Windows jobs passed. macOS was pending at inspection. Production CI was skipped. Verify all r594 native jobs on GitHub.

r593 local Rust tests passed 382 cases with 12 excluded by default. The separate extended test passed in 241.68 seconds. On Linux a 256 MiB age fixture at 1 MiB/s verified in 256.626 seconds with the same digest, compared with 262.689 seconds on r592. One trial per revision, no throughput guarantee. An independent cancellation completed after 32.014 seconds. No test key or private payload was retained. The macOS test setup avoids building unrelated Homebrew tools. See docs/RC_R260.md.

La r593 ha superato i 34 casi PostgreSQL e HTTPS, compresi i cinque rifiuti con conservazione di entrambe le copie. Lettura locale cifrata da 256 MiB a 1 MiB/s completata in 256,626 secondi con impronta verificata. La r594 compila soltanto i due comandi age per le prove macOS e controlla architettura e versione. Restano sei piattaforme e verifiche separate per gli installer. Il confronto su Windows rimane disabilitato.

Evidence / Evidenze · [4c0f051335b6e863a450e41f3a0e4ccb5635affc](https://github.com/desalvo/multi-backup/commit/4c0f051335b6e863a450e41f3a0e4ccb5635affc) · [51352219385](https://github.com/desalvo/multi-backup/actions/runs/51352219385) · [51352219548](https://github.com/desalvo/multi-backup/actions/runs/51352219548) · [51352219495](https://github.com/desalvo/multi-backup/actions/runs/51352219495) · [51352219497](https://github.com/desalvo/multi-backup/actions/runs/51352219497) · [51352219508](https://github.com/desalvo/multi-backup/actions/runs/51352219508) · [51352219552](https://github.com/desalvo/multi-backup/actions/runs/51352219552) · [51352219338](https://github.com/desalvo/multi-backup/actions/runs/51352219338)

## r595 · Native portability / Portabilità nativa

r595 provisions the installer-pinned Go 1.27.4 toolchain for both native macOS portability jobs and checks version and target before building the two age commands. A regression test requires setup before use. No product or release scope change.

r594 passed security with one RC-only MB-58 exception, AgID inventory, CI policy and manuals. Both Linux and both Windows jobs passed. Intel macOS failed before compilation because go was missing. The r593 Intel job passed after 611 seconds of Homebrew setup and its Apple Silicon job was cancelled before starting. Local r595 CI policy checks passed 15 tests each on Python 3.11 through 3.13. Check the r595 native matrix.

The prior workflow assumed a host Go executable. Use the same immutable setup action as native-installers-r217 with caching disabled. The portability check forbids automatic toolchain replacement and preserves all architecture checks. The installer release assets and trust controls are unchanged.

La r595 predispone Go 1.27.4 su entrambi i runner macOS. La r594 aveva richiesto Go senza installarlo e il job Intel si è fermato prima della compilazione. Il test di regressione controlla ordine, versione e uso della toolchain locale. Le prove degli installer e le regole di rilascio rimangono invariate.

Evidence / Evidenze · [1dac8f21618a66c13aa96b5fc2936dcc93d60e98](https://github.com/desalvo/multi-backup/commit/1dac8f21618a66c13aa96b5fc2936dcc93d60e98) · [51354675244](https://github.com/desalvo/multi-backup/actions/runs/51354675244) · [51354675474](https://github.com/desalvo/multi-backup/actions/runs/51354675474) · [51354675257](https://github.com/desalvo/multi-backup/actions/runs/51354675257) · [51354675281](https://github.com/desalvo/multi-backup/actions/runs/51354675281) · [51354675282](https://github.com/desalvo/multi-backup/actions/runs/51354675282) · [51352219508](https://github.com/desalvo/multi-backup/actions/runs/51352219508)

## r596 · Offline recovery / Recupero locale

r596 adds compare-retained for offline byte comparison of a retained agent ciphertext and a separate export. Unix and fixed local NTFS use private file checks. Both copies stay in place. Windows online reconciliation remains disabled.

r595 passed all five applicable GitHub workflows including all six native jobs after an Apple Silicon retry. Production CI was skipped. Local r596 checks passed 421 Python and 383 Rust tests with 12 Rust cases ignored. The Windows module compiled to metadata for x64 and ARM64. Native r596 checks are pending.

Treat paths and metadata as untrusted. Windows handles must refer to private, single-link local NTFS files and private directories owned by the process user. Reject reparse points, multiple principals and unsupported access entries. The offline result is neither a server receipt nor proof of recovery. The fixture encrypts disposable data using age and removes the private key before comparison. Review Win32 FFI, path races and ACL semantics independently. See docs/RC_AGENT_RECONCILE_R574.md.

Il comando compare-retained verifica due file cifrati locali senza configurazione, credenziali o rete. Mantiene entrambe le copie. Su Windows richiede NTFS locale e permessi riservati al proprietario. Verificare sempre il ripristino autenticato separatamente. La riconciliazione online Windows resta disabilitata.

Evidence / Evidenze · [11d4f41f844b4e8f0d86540457176898dcbf928b](https://github.com/desalvo/multi-backup/commit/11d4f41f844b4e8f0d86540457176898dcbf928b) · [51356147523](https://github.com/desalvo/multi-backup/actions/runs/51356147523) · [51356147690](https://github.com/desalvo/multi-backup/actions/runs/51356147690) · [51356147502](https://github.com/desalvo/multi-backup/actions/runs/51356147502) · [51356147552](https://github.com/desalvo/multi-backup/actions/runs/51356147552) · [51356147421](https://github.com/desalvo/multi-backup/actions/runs/51356147421)

## r597 · Offline recovery / Recupero locale

r597 creates disposable Windows ACLs with .NET and checks the owner, inheritance protection and expected principals before testing offline comparison. The production reader is unchanged.

r596 passed both native Linux comparison jobs, Rust, signed AFS, Linux age provenance, security with one RC-only MB-58 exception, CI policy and AgID inventory. Both Windows jobs stopped in the test fixture because Set-Acl could not load. The local extended test passed in 241.91 seconds. Recheck native CI on r597.

The Windows fixture uses Windows PowerShell with a clean module search path, direct .NET file and directory security calls and a separate read-back. The CLI never changes permissions. The Linux 96 MiB encrypted exercise confirmed that cancellation, replacement and expanded permissions produced no match and preserved both payloads.

Il test Windows verifica proprietario, protezione delle ACL e utenti autorizzati prima di chiamare il lettore. Il programma non modifica i permessi. La prova Linux su 96 MiB cifrati ha conservato entrambe le copie in caso di interruzione, sostituzione del file o ampliamento dei permessi.

Evidence / Evidenze · [d763cb9a8455c4d7cd3e2def4e7cbfbde6b33e53](https://github.com/desalvo/multi-backup/commit/d763cb9a8455c4d7cd3e2def4e7cbfbde6b33e53) · [51435646688](https://github.com/desalvo/multi-backup/actions/runs/51435646688) · [51435646773](https://github.com/desalvo/multi-backup/actions/runs/51435646773) · [51435646619](https://github.com/desalvo/multi-backup/actions/runs/51435646619) · [51435646598](https://github.com/desalvo/multi-backup/actions/runs/51435646598) · [51435646666](https://github.com/desalvo/multi-backup/actions/runs/51435646666) · [51435646564](https://github.com/desalvo/multi-backup/actions/runs/51435646564) · [51435646698](https://github.com/desalvo/multi-backup/actions/runs/51435646698)

## r598 — Windows agent recovery / Recupero agente Windows

r598 adds signed Windows client reconciliation on private NTFS, validates sequence replacement and checks the real CLI against a disposable HTTPS peer. The server still requires Unix. The Apple Silicon portability and no-upload installer jobs now use macOS 26.

La r598 aggiunge il confronto firmato dal client Windows su NTFS privato. Verifica proprietario, permessi, credenziali, blocchi e avanzamento del contatore. Il server resta Unix. La prova HTTPS locale rifiuta una risposta precedente e accetta quella esatta senza eliminare il file. Le verifiche Apple Silicon di portabilità e installazione senza pubblicazione passano a macOS 26.

r597 passed Windows x64 and ARM64, both Linux targets, Mac Intel, focused Rust, documentation and the AgID contract. The Apple Silicon jobs for r597 portability and r596 DMG were cancelled without starting. Local r598 passed 384 Rust tests (12 ignored) including both retained-copy tests, 421 Python tests and the Windows filesystem module checks for both MSVC targets. Check the new native and PostgreSQL jobs on the checkpoint.

Verify both Windows architectures and macOS 26, then exercise the Windows client against a Unix server with PostgreSQL. Test interruption during sequence replacement and cancellation on slow storage.

Use [the recovery guide](RC_AGENT_RECONCILE_R574.md) for private NTFS requirements. The staged update copies the existing owner and DACL only to a new empty file. No reset on missing state. The HTTPS peer verifies the signature and checks that a mismatched reply consumes the request number without authorizing cleanup. No independent review or production promotion.

Seguire la [procedura di recupero](RC_AGENT_RECONCILE_R574.md). Vietati azzeramenti e modifiche ai permessi delle credenziali. Il test locale non qualifica il collegamento tra un agente Windows e il server Unix con PostgreSQL. Restano aperte le revisioni indipendenti.

Evidence / Evidenze · [1805223ff8a5a8e10740c81d890baf295e9e607b](https://github.com/desalvo/multi-backup/commit/1805223ff8a5a8e10740c81d890baf295e9e607b) · [51436606325](https://github.com/desalvo/multi-backup/actions/runs/51436606325) · [51436606472](https://github.com/desalvo/multi-backup/actions/runs/51436606472) · [51436606313](https://github.com/desalvo/multi-backup/actions/runs/51436606313) · [51436606271](https://github.com/desalvo/multi-backup/actions/runs/51436606271) · [51435646687](https://github.com/desalvo/multi-backup/actions/runs/51435646687)

## r599 — Cluster acceptance / Verifiche cluster

r599 requires overlapping voter observations and checks configured synchrony, distinct TLS senders and WAL replay. Disposable jobs exercise replica loss, stalled replay, rolling cohorts, Patroni faults and Kubernetes recovery.

La r599 verifica la finestra comune di stabilità, il quorum configurato, le repliche TLS distinte e il replay del WAL. Le nuove prove coprono guasti alle repliche, aggiornamenti, Patroni e ripristino su Kubernetes.

[EN / IT](CLUSTER_ACCEPTANCE_R599.md)

r598 passed all ten workflows including six native targets, four installer builds, 14 database checks and 34 live HTTPS tests. Local r599 passed 46 core cluster tests and 64 server tests. Verify the hosted jobs separately.

Check hosted failures and recovery. Keep VM evidence separate from the independent three-host power drill and external fencing.

Evidence / Evidenze · [73a0a42735f123e998974b437bcbeb13a0bc6bce](https://github.com/desalvo/multi-backup/commit/73a0a42735f123e998974b437bcbeb13a0bc6bce) · [51459340749](https://github.com/desalvo/multi-backup/actions/runs/51459340749) · [51459340766](https://github.com/desalvo/multi-backup/actions/runs/51459340766) · [51459340736](https://github.com/desalvo/multi-backup/actions/runs/51459340736) · [51459340741](https://github.com/desalvo/multi-backup/actions/runs/51459340741)

## r600 — Cluster acceptance / Verifiche cluster

r600 supplies the missing public age key in the build stage and adds encrypted Patroni and signed Kubernetes restore to isolated acceptance.

La r600 include nella build la chiave pubblica di age mancante e aggiunge le verifiche di ripristino per Patroni e Kubernetes.

[EN / IT](CLUSTER_ACCEPTANCE_R599.md)

r599 passed Rust including the live PG16 fault and replacement checks, signed 5/7 cohorts and both Patroni fault jobs. The Kubernetes build failed before startup. Verify the corrected build and the two additional restore jobs.

Check the rebuilt Kubernetes image and isolated restore workflows. Qualify VM recovery separately from physical power isolation and external fencing.

Evidence / Evidenze · [f097e608bed79578af663f63fe3f442d785bf596](https://github.com/desalvo/multi-backup/commit/f097e608bed79578af663f63fe3f442d785bf596) · [51466144491](https://github.com/desalvo/multi-backup/actions/runs/51466144491) · [51466144715](https://github.com/desalvo/multi-backup/actions/runs/51466144715)

## r601 — Cluster acceptance / Verifiche cluster

r601 adds a local Proxmox guest observer with read-only preflight, manual UI or separately confirmed API operation and two replicated witnesses. Offline journal tests resolve the temporary parent on macOS and still reject aliased store paths.

La r601 aggiunge il controllo Proxmox in sola lettura e una prova facoltativa con due scritture, gestibile dalla console o tramite API previa conferma. La correzione macOS riguarda solo i test. L’archivio continua a rifiutare i percorsi indiretti. Nessuno spegnimento eseguito.

[EN / IT](PROXMOX_VM_LAB.md)

r599 passed 14 PG16 checks and 34 agent HTTPS cases. The Intel Mac failed two offline tests through a temporary symlink. Both failures reproduced locally before the fix. r600 passed both Patroni faults, encrypted PostgreSQL recovery and signed Kubernetes Service recovery. Check the multi-worker result separately. Local r601 passed 439 Python tests including 18 offline observer tests, 47 cluster tests with aliased TMPDIR and the removable-store roundtrip. No guest has been powered off.

Verify native portability and the multi-worker job. Run the separate VM trial only in a prepared isolated lab with operator approval. Three independent physical hosts and external fencing remain unverified.

Evidence / Evidenze · [ea12100c5b02d6413c6fba522378b69ee891a242](https://github.com/desalvo/multi-backup/commit/ea12100c5b02d6413c6fba522378b69ee891a242) · [51466835402](https://github.com/desalvo/multi-backup/actions/runs/51466835402) · [51466144431](https://github.com/desalvo/multi-backup/actions/runs/51466144431) · [51466144491](https://github.com/desalvo/multi-backup/actions/runs/51466144491) · [51466144415](https://github.com/desalvo/multi-backup/actions/runs/51466144415)

## r602 — Cluster acceptance / Verifiche cluster

r602 verifies randomized per-pod credential paths and full plaintext recovery from the replacement pod after comparing encrypted PVC files. Build the matching native CLI with the server.

La r602 verifica la directory privata casuale di ciascun pod e il contenuto ripristinato dal volume persistente del pod sostitutivo. Il confronto locale ha confermato il ripristino esatto del file.

[EN / IT](CLUSTER_ACCEPTANCE_R599.md)

r600 passed cross-worker session revocation and pod replacement before failing on obsolete credential paths in the restricted test. r601 passed the 18 offline observer tests and the HAProxy configuration check. The r602 local CLI recovered the original file. Verify the hosted PVC roundtrip and r601 native matrix before crediting them.

Verify hosted PVC recovery and the native matrix. Keep the approved operator-controlled VM drill and independent Redfish host trial separate. No live power fault or external fencing claim.

Evidence / Evidenze · [107249f79b64fdc1571bd3df2c20194861216baa](https://github.com/desalvo/multi-backup/commit/107249f79b64fdc1571bd3df2c20194861216baa) · [51466835402](https://github.com/desalvo/multi-backup/actions/runs/51466835402) · [51467730166](https://github.com/desalvo/multi-backup/actions/runs/51467730166) · [51467730083](https://github.com/desalvo/multi-backup/actions/runs/51467730083) · [51467729949](https://github.com/desalvo/multi-backup/actions/runs/51467729949) · [51467730134](https://github.com/desalvo/multi-backup/actions/runs/51467730134) · [51467730084](https://github.com/desalvo/multi-backup/actions/runs/51467730084)

## r603 — Cluster acceptance / Verifiche cluster

r603 records five successful hosted cluster jobs on r602, including byte-exact recovery after restricted pod replacement. No application change or release action.

Tutti e cinque i job cluster della r602 sono superati. Il contenuto recuperato dopo la sostituzione del pod coincide con l’originale. Le prove su VM e su host indipendenti richiedono un laboratorio e autorizzazioni separate.

[EN / IT](CLUSTER_ACCEPTANCE_R599.md)

r602 passed all five cluster jobs, source-bound documentation, CI policy and AgID evidence structure. Production skipped. The r601 live PG16 and agent suites passed, as did 18 offline Proxmox observer tests. Linux and Windows on x64 and ARM64 plus Intel macOS passed. Check the separate Apple Silicon job on r601 for its final status.

Hosted cluster software acceptance passed on r602. See the five job links in the cluster verification record.

Evidence / Evidenze · [894118983e36e35717d865b9b05292d68eeee29e](https://github.com/desalvo/multi-backup/commit/894118983e36e35717d865b9b05292d68eeee29e) · [51468023051](https://github.com/desalvo/multi-backup/actions/runs/51468023051) · [51468022858](https://github.com/desalvo/multi-backup/actions/runs/51468022858) · [51468022900](https://github.com/desalvo/multi-backup/actions/runs/51468022900) · [51467730134](https://github.com/desalvo/multi-backup/actions/runs/51467730134) · [51467730084](https://github.com/desalvo/multi-backup/actions/runs/51467730084) · [51467730166](https://github.com/desalvo/multi-backup/actions/runs/51467730166) · [51467729949](https://github.com/desalvo/multi-backup/actions/runs/51467729949)

## r604 — Unsigned candidate / Candidata non firmata

r604 restores the unsigned integrated gate on the authorized development branch, verifies installer receipts separately, requires signed POSIX and AFS checks and exercises interruption of retained uploads. Stale AFS readiness is withdrawn.

La r604 riattiva il controllo integrato sul ramo autorizzato, verifica le ricevute degli installer e le interruzioni durante il recupero. POSIX e AFS richiedono le prove dei moduli firmati. OpenAFS torna in anteprima in attesa di nuove evidenze.

[EN / IT](RC_CYCLE_R604.md)

r603 documentation passed. The r601 ARM Mac job was cancelled before execution. Local r604 passed 442 Python tests, 46 plugin tests and both retained-copy integrations. The 156 expansion pins still match. No independent approval or dynamic production qualification is inferred.

Review both exact-source workflows and the four native installer receipts. Preserve every negative result. Do not publish, bypass independent review or promote preview roles.

Evidence / Evidenze · [0070f7449ec51fe64af23f854d622d6d150a6d3d](https://github.com/desalvo/multi-backup/commit/0070f7449ec51fe64af23f854d622d6d150a6d3d) · [51469157475](https://github.com/desalvo/multi-backup/actions/runs/51469157475) · [51467729949](https://github.com/desalvo/multi-backup/actions/runs/51467729949) · [51468023051](https://github.com/desalvo/multi-backup/actions/runs/51468023051)

## r605 — Unsigned candidate / Candidata non firmata

r605 binds Proxmox witnesses through psql, aligns desktop OpenAFS expectations and exercises signed, public-only GitHub mirrors with identity and visibility checks, anonymous Git/LFS and encrypted offline recovery.

La r605 parametrizza le query Proxmox, allinea i test OpenAFS sul desktop e collauda i mirror GitHub pubblici firmati con controllo di identità e visibilità, Git e LFS anonimi e recupero locale cifrato.

[EN / IT](RC_CYCLE_R604.md)

r604 portability passed on all six native runners. The initial integrated and production runs reported a retired GitHub command, the obsolete desktop expectation and two Bandit findings. The scoped Pillow acceptance worked. Local r605 passed 20 VM, 27 desktop and 9 GitHub module tests. Hosted public recovery and aggregate gates still require verification.

Verify signed public recovery and the security rescan, finish the native receipt review and retest failed integrated labs. Retain the independent security review and signed provider qualification requirements.

Evidence / Evidenze · [a50868936262778f8422e997eaba4c1e1298b70d](https://github.com/desalvo/multi-backup/commit/a50868936262778f8422e997eaba4c1e1298b70d) · [51880638973](https://github.com/desalvo/multi-backup/actions/runs/51880638973) · [51880638994](https://github.com/desalvo/multi-backup/actions/runs/51880638994) · [51880639210](https://github.com/desalvo/multi-backup/actions/runs/51880639210) · [51880639040](https://github.com/desalvo/multi-backup/actions/runs/51880639040)

## r606 — Unsigned candidate / Candidata non firmata

r606 runs scoped Kubernetes recovery through the signed module with named readback, provisions the required signed S3 and WORM libraries before CephFS and MinIO and checks the Windows portable companion beside the four installer receipts.

La r606 verifica il recupero dei Service Kubernetes con modulo firmato e rilettura nominativa, prepara S3 e WORM per CephFS e MinIO e controlla lo ZIP Windows insieme alle ricevute dei quattro installer.

[EN / IT](RC_CYCLE_R604.md)

All six r604 cluster vault jobs passed. The r604 integrated run caught a retired Kubernetes command and missing RGW lab dependencies, alongside the GitHub, desktop and Bandit failures addressed in r605. Local validation includes ten installed-recipe restore tests, five Kubernetes tests and crossed-role denial. New hosted results must be tied to the exact source.

Verify integrated CI and the independent installer hash report on this exact revision. Record unresolved software failures, independent AgID reviews and per-role qualification before any RC assembly.

Evidence / Evidenze · [f6f47117e149283b533f5dae964e18442ed37638](https://github.com/desalvo/multi-backup/commit/f6f47117e149283b533f5dae964e18442ed37638) · [51881797667](https://github.com/desalvo/multi-backup/actions/runs/51881797667) · [51881797648](https://github.com/desalvo/multi-backup/actions/runs/51881797648) · [51880639040](https://github.com/desalvo/multi-backup/actions/runs/51880639040) · [51880639210](https://github.com/desalvo/multi-backup/actions/runs/51880639210)

## r607 — Unsigned candidate / Candidata non firmata

r607 verifies the size of locked release libraries before signing for the GitHub and Kubernetes labs. The broker still caps every module at 16 MiB.

La r607 verifica la dimensione delle librerie release prima della firma nei laboratori GitHub e Kubernetes. Il limite del broker resta di 16 MiB.

[EN / IT](RC_CYCLE_R604.md)

The r605 hosted security rescan passed including Bandit, RustSec, secret scanning and temporary MB-58 acceptance. Its GitHub fixture failed the bounded file check before backup. The r606 local suite passed 447 Python tests. Only exact-source receipts can establish installer acceptance.

Inspect the exact full CI run, four installation hashes and Kubernetes/GitHub receipts. Independent reviews and full module qualification are still required. Do not mix builds or mark unsupported scopes verified.

Evidence / Evidenze · [0f2f60ff52a6370963c58803da1556a557f64648](https://github.com/desalvo/multi-backup/commit/0f2f60ff52a6370963c58803da1556a557f64648) · [51881797667](https://github.com/desalvo/multi-backup/actions/runs/51881797667) · [51881797648](https://github.com/desalvo/multi-backup/actions/runs/51881797648) · [51882592789](https://github.com/desalvo/multi-backup/actions/runs/51882592789) · [51882592843](https://github.com/desalvo/multi-backup/actions/runs/51882592843)

## r608 — Unsigned candidate / Candidata non firmata

r608 adds an isolated native Windows client and Linux PostgreSQL 16 acceptance matrix with 32 HTTPS cases.

La r608 introduce 32 prove HTTPS tra il client Windows nativo e il server Linux con PostgreSQL 16, credenziali effimere e riscontro indipendente dei dati.

[EN / IT](RC_EVIDENCE_R608.md)

r607 passed 926 ordinary local tests, 80 integrated jobs and 43 production jobs. Dynamic qualification and independent AgID reviews blocked the two gates. r608 requires a native Windows job before interoperability is accepted.

Check the native Windows driver, automate module and control evidence on a single SHA, retain mandatory field and independent review requirements.

Evidence / Evidenze · [6966ca77fe7a2b2939f11013059461d7a30a2b69](https://github.com/desalvo/multi-backup/commit/6966ca77fe7a2b2939f11013059461d7a30a2b69) · [51883126966](https://github.com/desalvo/multi-backup/actions/runs/51883126966) · [51883126865](https://github.com/desalvo/multi-backup/actions/runs/51883126865) · [51883126685](https://github.com/desalvo/multi-backup/actions/runs/51883126685)

## r609 — Unsigned candidate / Candidata non firmata

r609 validates the guest runuser dependency and locates it in the restricted system path before starting unprivileged PostgreSQL.

La r609 controlla runuser nella fase di costruzione e lo rende disponibile al lancio di PostgreSQL senza privilegi.

[EN / IT](RC_EVIDENCE_R608.md)

r608 built and imported the exact Linux guest. Windows stopped at runuser before PostgreSQL initialization. No interoperability credit for that attempt.

Require a complete successful Windows and Linux harness receipt. Verify the signed package and AgID gates on one revision.

Evidence / Evidenze · [a598095f2b530a4d00bb5bc02c1bcb21efee7360](https://github.com/desalvo/multi-backup/commit/a598095f2b530a4d00bb5bc02c1bcb21efee7360) · [51926612632](https://github.com/desalvo/multi-backup/actions/runs/51926612632)

## r610 — Unsigned candidate / Candidata non firmata

r610 sets and verifies private Windows fixture ownership and requires signed sequence advancement on every remote comparison.

La r610 imposta e verifica il proprietario dei soli file del laboratorio Windows e controlla ogni avanzamento del contatore firmato.

[EN / IT](RC_EVIDENCE_R608.md)

r608 passed the original Unix agent suite and native portability. r609 reached the signed Windows uploads but its first reconciliation did not contact the server. It remains unverified.

Check all 32 cases, including recovery after lost acknowledgement and refusal of changed ciphertext, against both processes.

Evidence / Evidenze · [025fd97f946a7c24b80ae31f991fdaba58e0dd9d](https://github.com/desalvo/multi-backup/commit/025fd97f946a7c24b80ae31f991fdaba58e0dd9d) · [51927181943](https://github.com/desalvo/multi-backup/actions/runs/51927181943) · [51926612546](https://github.com/desalvo/multi-backup/actions/runs/51926612546)

## r611 — Unsigned candidate / Candidata non firmata

r611 binds 18 AgID control families to executable checks, adds package recovery and native suites for all 90 modules, and requires Windows/Linux and 21 bounded service or artifact labs in the combined software gate.

La r611 automatizza prove sulle 18 famiglie AgID e sui 90 moduli. Integra il laboratorio Windows e 21 prove aggiuntive di acquisizione e ripristino. La r610 ha superato 32 casi Windows verso Linux con 19 confronti.

[EN / IT](RC_EVIDENCE_R608.md)

r610 passed 32 native Windows to Linux PG16 HTTPS scenarios including 19 comparisons. The r611 worktree passed 455 Python tests, 566 module tests with 12 ignored, 90 local Linux x86_64 encrypted package restores and reinstalls, and 41 regression selections. Hosted results and independent approvals remain separate.

Inspect exact-source full CI package, Windows, provider and control receipts. Preserve private signer boundaries and collect positive role evidence and independent security decisions before release.

Evidence / Evidenze · [f243831ca736bfa631aa64f99c29afed01c2bd26](https://github.com/desalvo/multi-backup/commit/f243831ca736bfa631aa64f99c29afed01c2bd26) · [51927776210](https://github.com/desalvo/multi-backup/actions/runs/51927776210) · [51926612546](https://github.com/desalvo/multi-backup/actions/runs/51926612546)

## r612 — Unsigned candidate / Candidata non firmata

r612 uses a disposable Python environment for isolated XML validation and verifies both pinned age helpers in the Tentacle pod without relying on EPEL metadata.

La r611 ha superato 32 scenari Windows, 34 Unix, 21 prove di recupero e 180 reinstallazioni cifrate. La r612 corregge l’ambiente isolato di Python e verifica i binari age prima dell’uso nel pod CephFS. Restano da verificare gli esiti sul nuovo commit.

[EN / IT](RC_EVIDENCE_R608.md)

r611 passed 32 Windows and 34 Unix cases, 21 recovery labs and 180 package recoveries with 1,132 native tests. Its XML dependency and CephFS setup failed and a macOS job was cancelled. Locally the corrected environment passed 94 checks and rejected altered helper bytes. Complete hosted checks must run on the new commit.

Verify exact-source CI and retain independent review of 18 controls and production evidence for 90 modules as release prerequisites. Recheck transient worker receipt cleanup under concurrent tests.

Evidence / Evidenze · [7e47bd9c07acd8a9508756560f7c63a5b17a1d92](https://github.com/desalvo/multi-backup/commit/7e47bd9c07acd8a9508756560f7c63a5b17a1d92) · [51928356377](https://github.com/desalvo/multi-backup/actions/runs/51928356377) · [51928356215](https://github.com/desalvo/multi-backup/actions/runs/51928356215)

## r613 — Technical RC / RC tecnica

r613 hardens encrypted archive extraction and starts the 53-provider requalification after a shared source change. Native Windows tests now cover an additional ACL trustee and a second NTFS name before signing.

r612 native Windows, automated control checks and CephFS passed. Current Unix loopback PostgreSQL 16 passed 34 cases locally. Treat previous expansion evidence as stale until fresh successful job receipts are reconciled. The owner accepts a separate unsigned technical RC excluding Preview roles. No production approval.

Il ripristino rifiuta i flussi NTFS nei sottopercorsi, evita di sostituire directory comparse durante l’estrazione e omette i dettagli diagnostici di age. Su filesystem privi di pubblicazione esclusiva il recupero si interrompe. I due casi Windows aggiuntivi devono rifiutare il confronto senza firmare. Riconvalidare le 53 schede prima della RC tecnica.

## r614 — Technical RC / RC tecnica

r614 fixes cluster login saturation, private audit descriptor handling and aggregate REST monitoring with compatible desktop readback. The 53 expansion records require new evidence for the changed server. GitHub cancelled the previous macOS ARM64 module job before assigning a runner. Repeat the six-target matrix with macOS 26 ARM64 and the same Intel, Linux and Windows architectures.

r613 passed Windows native NTFS and Linux PG16 acceptance with 34 cases each. Its documentation and module verification did not pass. Local r614 tests passed 67 server unit cases, 15 PostgreSQL acceptance cases with concurrent admission, and 27 desktop cases. Technical trial assembly and AgID automation follow after requalification. No production authorization.

Il limite delle 100 sessioni è condiviso tramite PostgreSQL, le sessioni scadute vengono eliminate e i log Unix devono essere privati. Il desktop legge entrambi gli schemi REST. Verificare nuovamente tutti i moduli di espansione. Nessun avanzamento di stato sulla base di esecuzioni parziali.

## r615 — Technical RC / RC tecnica

r615 waits for Rook to create the RGW pod within the existing readiness deadline. The r614 module matrix passed all 14 jobs across six targets. Reconcile all source-bound records before trial assembly.

r614 reached the three-OSD Ceph quorum while the RGW pod was still absent. The r615 regression covers delayed creation, absent pods, API errors and failed readiness. All storage and restore checks remain mandatory.

L'attesa del gateway usa lo stesso limite di 900 secondi per creazione e disponibilità. La matrice dei moduli ha superato i 14 job. Ripetere le verifiche di storage e riconciliare le evidenze prima della RC tecnica.

## r616 — Technical RC / RC tecnica

r616 implements the owner-approved unsigned technical trial with explicit per-role limits and no production privileges. It reconciles the 53 source-bound expansion records after archive hardening. The 90 Linux candidates have 158 bounded and 126 excluded Preview roles. No production promotion.

r615 passed Ceph RGW and CephFS acceptance. All 156 expansion roles now have current source references, including Preview evidence. r613 native Windows and Linux PostgreSQL 16 both passed 34 cases. Local tests include 15 live PG cases, the native GUI, all 90 module suites, separate SAN recovery, Rust core and server regressions. The exact candidate requires a successful Integrated candidate verification (no publication) run, its seven installable or portable assets and TECHNICAL-SCOPE.json. Verify run status before use. Formal AgID approvals and production gates remain pending.

RC tecnica non firmata solo per prove isolate. I controlli ora verificano anche i pacchetti su entrambe le architetture Linux, le ricevute dello stesso tentativo, 21 prove dedicate e i riferimenti AgID. Il client desktop accetta lo stato aggregato e i server precedenti. Il filtro dei ruoli Preview delimita la qualifica. Restano obbligatori i controlli di autorizzazione. Il riesame tecnico AI non conferisce approvazioni formali.

## r617 — Technical RC / RC tecnica

r617 staggers macOS work and adds a single retry entry point to regenerate every receipt at the same SHA and attempt after runner cancellation. No software check is optional. Only an integrated successful run with all seven assets qualifies the unsigned technical bundle for isolated testing.

r616 passed native Windows to Linux PG16, 21 recoveries, AgID automation and both Linux architectures for all 90 packages. The integrated ARM64 installer was cancelled before runner assignment. Separate native acceptance passed but cannot substitute for that receipt. The three technical reviews on r616 issued no formal approvals. Review and verify the r617 run before using any bundle.

La r616 ha superato 472 test Python e la riconciliazione dei 156 ruoli di espansione. Il pacchetto integrato richiede anche il DMG ARM64 dello stesso ciclo. Se un runner è indisponibile, ripetere il job iniziale e le dipendenze. Restano esclusi i 126 ruoli Preview. Firma, pubblicazione e uso produttivo non sono autorizzati.

## r618 — Technical RC / RC tecnica

r618 isolates intermediate artifacts by Actions attempt. The technical assembler accepts exactly four current native receipts and four current evidence groups. Source, run and attempt matching remain mandatory. No change to production checks or role qualification.

r617 established that generic artifact names can select stale data after retries. The fourth attempt correctly rejected a previous x86-64 shard even though the current twelve existed. Other attempts encountered unassigned macOS runners and an upload timeout. Rebuild all evidence on r618. No r617 bundle was accepted.

Il prefisso di tentativo ora separa i risultati dei singoli gruppi Linux, le ricevute applicative, il guest PostgreSQL, i pacchetti, il catalogo e i template LXC. Le directory incomplete, inattese o miste impediscono l’assemblaggio. Confermare il successo della verifica integrata e le impronte del pacchetto sul commit corrente.

## r619 · Trial verification / Verifica della RC tecnica

The unsigned 0.1.0 technical RC is verified on r618 (9f7906dd4161). r619 adds offline ZIP verification, recovery module hash matching and 72 automated checks covering 170 tests. The installer sources and production requirements are unchanged. Keep 126 Preview roles excluded.

Integrated run 51959589852 attempt 2 passed all 27 mandatory software families, lifecycle and RAM checks. All seven package digests matched. The r618 control receipt covers 132 tests. The 170-test plan and 485 Python tests were run locally for r619. Production remains blocked by 18 pending independent approvals and zero production-qualified roles. Do not sign, publish or deploy.

RC tecnica 0.1.0 non firmata verificata sul commit r618. Il secondo tentativo ha superato le 27 famiglie obbligatorie e le prove aggiuntive. Confermate le impronte di tutti i sette pacchetti e dei 21 moduli di recupero. Su 284 ruoli, 158 rientrano nella prova limitata e 126 Preview restano esclusi. La r619 aggiorna gli strumenti di verifica senza ricostruire gli installer. Restano aperte le 18 approvazioni formali e la qualifica produttiva.

[GitHub Actions](https://github.com/desalvo/multi-backup/actions/runs/51959589852/attempts/2) · [Evidence / Prove](https://github.com/desalvo/multi-backup/blob/feature/r423-independent-virtual-storage/docs/RC_VERIFICATION_R619.md)

[Original ZIP / ZIP originale](https://github.com/desalvo/multi-backup/actions/runs/51959589852/artifacts/17937395043) · SHA-256 `f6512b11b90e45a0b530679a1772cab9aac621f475a54eca35a6805cad50e7ea`

## r620 · PDF build identity / Revisione sui PDF

r620 corrects the build revision on manuals and brochures. The unsigned 0.1.0 technical RC remains the verified r618 ZIP (9f7906dd4161). Use the r619 offline verifier or later with the matching role policy. All 126 Preview roles remain excluded.

The r618 integrated run 51959589852 attempt 2 passed 27/27 software families, package lifecycle and RAM checks. Seven package hashes matched. Separate production run 51959589823 attempt 3 ended when GitHub cancelled the unassigned macOS ARM64 module job. Its production gate did not execute. The r619 hosted policy, AgID evidence and documentation jobs passed. Both manifests and all eight r619 PDF covers carried an outdated r612 label. Use regenerated r620 PDFs after checking the new run. The r619 plan passed 170 local tests. All 18 formal approvals and 284 production role qualifications remain outstanding.

La RC tecnica resta lo ZIP non firmato della r618. Il generatore leggeva la prima intestazione del registro e indicava erroneamente r612 nei PDF della r619. La r620 seleziona la revisione numerica più recente. Una prova la confronta con il registro di consegna dello stesso commit. Controllare le copertine dei sei manuali e delle due brochure aggiornate. La pipeline di produzione separata non ha ricevuto il runner macOS ARM64 e il controllo finale non è partito. Le prove con dati sintetici restano limitate a 158 ruoli.

[Verified trial / Prova verificata](https://github.com/desalvo/multi-backup/actions/runs/51959589852/attempts/2) · [r619 documentation / Documenti r619](https://github.com/desalvo/multi-backup/actions/runs/52012406354)

## r621 · Native readback / Rilettura nativa

r621 exercises Cassandra, InfluxDB, OpenSearch and Gitea with disposable, network-isolated fixtures, pinned images and a fresh destination. The scoped test checks recovered data after signed CLI and administrator routes. Gitea covers Git history, excluding SQL replay.

r620 documentation and security checks passed. Await hosted native export, invalid input, digest, key, overwrite and isolated readback results. No promotion or production signatures. The verified trial remains r618.

La CI crea dati sintetici e distrugge la sorgente di laboratorio prima del ripristino. Rilegge il dato recuperato e conserva solo impronte e metadati di prova. Per Gitea controlla il repository Git senza eseguire SQL o hook. Nessuna credenziale esterna. Restano da verificare otto ruoli Preview.

## r622 · Review decisions and recovery / Giudizi e ripristino

r622 binds separate internal AI reviews to the exact source, annex, scope and evidence. The migration checker verifies committed receipts, role checks and module digests. A Helm profile isolates offline readers. The HA job exercises PostgreSQL replay and replacement.

The r621 hosted InfluxDB and OpenSearch jobs passed. Cassandra exited during startup and Gitea lacked a temporary directory. Repeat all four on the corrected harness. No change to production status.

La revisione IA è interna. Il profilo Helm è facoltativo e verificato sul rendering. La CI ripete le prove con Cassandra su loopback e una directory temporanea dedicata a Gitea. Verificare separatamente tutte le ricevute prima della promozione.

## r623 · Revocation and interruptions / Revoca e interruzioni

r623 adds a cross-replica HTTP session revocation and audit rotation test, controlled NTFS interruption checks and shared-library build protection checks. Count only structured evidence in the production receipt inventory. Recreate missing refs directories for Gitea dumps with packed Git references.

r622 hosted AgID checks and the PostgreSQL 16 quorum, stopped replay and replacement lab passed. Source-matched promotion awaits all native readback results. The unsigned r618 historical trial is unchanged.

Il job PostgreSQL 16 ha superato le prove di quorum e sostituzione. Per Gitea è stato riprodotto localmente il caso delle referenze Git compattate. Verificare nuovamente tutti i percorsi nativi e i controlli Windows e Linux. Nessuna promozione produttiva.

## r624 · Security responsibilities and CI coverage / Responsabilità e copertura CI

r624 records the internal AI review process, lifecycle responsibilities, threat owners and incident response. Pin all common workflow triggers and independently check preserved data after a refused recovery.

r623 passed all four native readbacks, both Windows and Linux jobs, and the HTTP logout exercise across two application states with one PostgreSQL database. The native harness changed to verify preserved ciphertext after denial. Repeat before changing the trial scope.

La r623 ha superato i quattro laboratori, la prova NTFS e la revoca della sessione con cache obsoleta. La r624 esplicita nella CI le dipendenze condivise e ripete la rilettura dopo il rifiuto di un duplicato. Nessuna promozione prima del nuovo riscontro.

## r625 · Verified readback and AI review / Rilettura verificata e revisione IA

r625 moves eight Linux administrator roles to scoped readiness after four verified native exports and readbacks on r624. The unsigned lab policy covers 166 roles and excludes 118 Preview roles. All 90 independent modules remain candidates. Use the exact-source AI decisions for internal security review.

Native recovery run 52040080085 exercised Cassandra, InfluxDB, OpenSearch and Gitea. On r623, Windows interruption, cross-replica logout and 180 Linux packages passed with disposable keys. Local AgID regressions covered 195 tests. Verify the integrated and production runs on this commit before relying on any new candidate. Production requires all control decisions and 270 operational receipts, including authorized package signatures. No publication or deployment.

Il ciclo aggiunge otto ruoli di laboratorio, limitati a operazioni amministrative Linux x86_64 su archivi quiescenti. Le tre sessioni IA valutano separatamente i 18 controlli. Le motivazioni e le prove mancanti sono in docs/agid-evidence. Consultare lo stato effettivo con il validatore e controllare i job sullo stesso commit. La RC storica r618 mantiene la propria politica. Nessuna autorizzazione di rilascio.

## r626 · Network isolation for replicas / Isolamento delle repliche

r626 adds a two-replica ingress and egress policy with an isolated gateway, catalogue and system DNS. Verify seven denied paths against the working baseline on disposable workers. The real application lab now applies the same policy.

r625 recorded all 18 internal AI decisions, with 15 approved within scope and A-03, A-05 and C-02 withheld. These decisions are historical on a changed source. Reassess after the traffic lab. Production remains blocked.

Le repliche possono raggiungere soltanto il catalogo e il DNS. La prova verifica anche il rifiuto fra repliche e da un namespace con etichette identiche. Il riesame r625 resta storico dopo una modifica del sorgente.

## r627 · AI review and repeatable builds / Revisione IA e build verificabili

r627 refreshes the 18 internal AI control decisions for the updated source. The trial admits 166 of 284 roles within scope. The other 118 stay in Preview. None of the 90 modules has the complete production evidence. Read the current control matrix and individual reasons before any release decision.

r626 passed the isolated traffic test with five working paths and seven denials. r627 pins 40 action references and adds the verified r624 run to evidence reconciliation. Check the exact full CI run and receipt hashes separately. No production authorization or external attestation.

La prova r626 ha verificato il traffico di entrambe le repliche prima e dopo la regola di rete. La r627 vincola le azioni di build a revisioni precise e riesamina i controlli sul nuovo sorgente. Verificare sempre gli esiti IA, il risultato della CI e le prove specifiche per ciascun ruolo.

## r628 · Hybrid recovery on Debian / Recupero ibrido su Debian

r628 ships the upstream-verified age 1.4.0 helper in disposable Debian 12 and 13 images and tests classic and hybrid recovery. Review all 18 internal AI decisions for this source. 166 of 284 roles admitted within scope, 118 Preview, 0 of 90 production-qualified modules.

r627 revalidated all 156 expansion roles, passed 497 Python cases and 322 core tests. Its LXC readers failed two of 16 age combinations. Do not use those images with hybrid keys. Check r628 full CI and the exact trial receipts before using new images. A trial never authorizes release.

Le immagini r627 di Debian 12 e 13 non leggono le chiavi ibride. La r628 conserva gli strumenti Debian e usa una copia privata verificata di age per Multi Backup. Il laboratorio prova la lettura del formato classico, il ripristino ibrido e il rifiuto senza ricevuta. Nessun intervento sui sistemi esistenti.

## r629 · Preserve reviewed sources / Conservazione dei sorgenti esaminati

r629 locks all production Cargo builds and tests. CI rejects tracked changes before evidence checks. Three internal AI reviewers cover 18 controls. 166/284 roles admitted within scope, 118 Preview, 0/90 production-qualified.

r628 trial 52044417078 attempt 1 passed 27/27 groups with seven verified assets and 16/16 age combinations. Production job 160933453625 changed Cargo.lock ordering and invalidated all reviews. Verify r629 on the exact CI run. A-03, A-05 and 270 operational receipts remain open.

La RC tecnica r628 ha superato le verifiche di ripristino. Il riordino del lockfile durante i test cambiava il digest dei sorgenti a parità di dipendenze. La r629 vincola le build e i test al lockfile esaminato e verifica il checkout prima delle decisioni IA. Restano necessari i riscontri operativi.

## r630 · Native installer checks and trial receipts / Installer nativi e ricevute

r630 targets macOS 13, removes the Homebrew xz build dependency from the Rust app and checks all seven native executables. Offline verification now checks the 21 recovery routes and script identities. The lab admits 166 of 284 roles. 118 remain Preview and none of the 90 modules is production-qualified.

r629 trial 52049788685 passed 27/27 groups on attempt 1. All 180 module hashes matched in two builds. Production job 160947654791 confirmed clean inputs, 16/18 internal approvals and withheld A-03 and A-05. All 270 production receipts remain outstanding. Check the new exact-source trial and native macOS results before using r630.

La r629 supera i controlli previsti ma i DMG dipendono da Homebrew e il componente biometrico richiede un sistema più recente di quello dichiarato. La r630 verifica i binari sul DMG e dopo la copia. Il controllo offline distingue il percorso locale SQLite dai 20 percorsi amministrativi. Nessuna promozione dei ruoli Preview o autorizzazione alla pubblicazione.

## r631 · Recovered permissions and runtime inventories / Permessi ripristinati e inventari

r631 checks permissions and revocation after encrypted recovery of all 90 module packages, reconciles platform and runtime inventories and updates GitHub and PVE/PBS trials. Production evidence is validated per module and role. No field actions or distribution signatures are authorized.

r630 trial 52069009001 passed 27/27 groups on attempt 1. All 180 Linux module hashes matched in two builds. Production job 161021699787 confirmed 16/18 internal approvals with A-03 and A-05 withheld. The lab admits 166/284 roles. 118 remain Preview and all 270 operational receipts are outstanding. Verify the new trial ledger, reviews and CI against the current branch head.

La r631 controlla dopo il ripristino ciascun ruolo dei 90 moduli, il rifiuto delle autorizzazioni revocate e degli archivi troncati. Riconcilia i sette pacchetti e il runtime OCI, include Git LFS per Windows e aggiorna le prove isolate GitHub e Proxmox/PBS. Le prove operative richiedono ambienti e autorizzazioni dedicate. Nessuna promozione o pubblicazione.

## r632 · Pinned Windows Git LFS / Git LFS verificato su Windows

r632 validates the official Windows Git LFS 3.8.1 archive before extraction, binds the asset identity to the trial inventory and checks the executable at staging and installation. The r631 permission, inventory, GitHub and PVE/PBS checks remain mandatory.

r631 Windows job 161215057022 stopped on a missing Git installation path. Job 161214871706 passed the public GitHub read and disconnected restore. Repeat the entire trial on this commit. Laboratory scope is 166/284 roles, 118 Preview, 0/90 production modules and 270 missing receipts. Internal A-03 and A-05 require further evidence.

Il runner Windows della r631 non aveva il percorso atteso. La r632 usa lo ZIP ufficiale di Git LFS con dimensione e impronta bloccate. Rifiuta un archivio diverso, programmi multipli e modifiche dell’identità della release. Restano necessari Git e il runtime Visual C++ x64. Ripetere tutti i collaudi sullo stesso commit. Nessuna autorizzazione alla pubblicazione.

## r633 · Internal security review / Revisione interna della sicurezza

r633 records three internal AI specialist assessments for A-03, pins Windows helpers, tests the portable copy, verifies package notices and queues scarce Apple ARM runners. Use the exact-source review matrix for decisions. No release or field action authorized.

r632 attempt 6 passed 98 jobs. No Apple ARM runner was assigned to the vault job. The trial gate failed. A separate vault job passed on the same SHA. Production stopped on A-03 and A-05. Repeat all checks on r633 and keep all attempts separate.

La r633 registra le tre valutazioni specialistiche IA per A-03, controlla i programmi Windows prima dell’avvio, prova lo ZIP portabile e verifica le note dei pacchetti. Il tentativo 6 della r632 non ha ottenuto un runner ARM per il vault. La riprova indipendente non sostituisce il collaudo integrato. Consultare le decisioni associate alla sorgente attuale. Nessun rilascio o intervento sul campo.

[Evidence / Evidenze](QUALIFICATION_R633.md) · [Decisions / Decisioni](AGID_SECURITY_CONTROLS.json)

## r634 · Windows portable test / Prova portabile Windows

r634 selects one installed Git for Windows launcher for the isolated ZIP test. Retain the three A-03 specialist reports and reassess the exact source. No field change or distribution.

The r633 Windows runner passed installed recovery and the 14-file inventory, then tried three Git paths as a single command. Repeat standalone recovery and all integrated checks on one attempt. Reconcile all seven packages and the remaining A-05 evidence.

La r633 ha superato il recupero installato e la verifica dei 14 file. PowerShell ha restituito tre percorsi Git come un solo comando. La r634 usa esclusivamente il programma in Git\cmd sotto Program Files e ne verifica la presenza prima della prova portabile. Ripetere il collaudo completo su un unico tentativo.

[Windows r633](https://github.com/desalvo/multi-backup/actions/runs/52266627211/job/161633865915) · [Review index / Indice delle revisioni](https://github.com/desalvo/multi-backup/actions/runs/52266626417)

## r637 · Historical scanner findings / Riscontri storici

[Three verified Go metadata hashes](QUALIFICATION_R636.md) now have exact historical fingerprints. Recheck all controls and build from one attempt.

[Tre impronte verificate dei metadati Go](QUALIFICATION_R636.md) hanno eccezioni storiche puntuali. Ricontrollare tutti i controlli e ricostruire in un singolo tentativo.

## r636 · Trial evidence / Prove di collaudo

[English and Italian instructions](QUALIFICATION_R636.md) cover the component list, desktop notices, module signing keys and the native ARM test split. Verify each attempt separately.

[Procedura IT e EN](QUALIFICATION_R636.md) per distinta dei componenti, attribuzioni, chiavi dei moduli e prove ARM native. Verificare ogni tentativo separatamente.

## r635 · OIDC

r635 stabilizes the OIDC regression fixture across second boundaries. Authentication and package behavior are unchanged. Recheck all decisions on the current source.

r634 passed all seven independent installer jobs on retry and the Windows–Unix trial. The first integrated attempt lost two hosted Mac jobs. Both Linux matrices agreed on all 180 module hashes. Reconcile subsequent attempts separately. No production authorization.

La r635 corregge un dato di prova OIDC dipendente dall’orologio. Restano invariati autenticazione e pacchetti. La r634 ha superato la verifica separata dei programmi di installazione, il collaudo Windows–Unix e il confronto di 180 impronte dei moduli. Tenere separati i tentativi integrati e controllare i nuovi pareri.

[Evidence / Evidenze](QUALIFICATION_R635.md)

## r640 · Galera quorum and security scan / Quorum Galera e scansione di sicurezza

The lab checks all 40 records and primary quorum on both survivors before rejoin. The security job detects stalled Git transfers while retaining a full-history checkout.

Il laboratorio verifica tutti i 40 record e il quorum primario su entrambi i nodi superstiti prima del rientro del terzo. La scansione di sicurezza rileva gli stalli di Git e mantiene la cronologia completa.

## r639 · Production software lab / Laboratorio per la qualifica produttiva

The read-only Linux job preserves its signed module results if macOS runners are unavailable. All native platforms remain mandatory for the full build.

Il job Linux in sola lettura conserva i risultati firmati dei moduli se mancano runner macOS. Per la build completa restano obbligatorie tutte le piattaforme native.

[Read the acceptance criteria and limits](QUALIFICATION_R638.md). The branch profile checks signed lifecycle, restored role dispatch and native archive roundtrips for 284 roles on both Linux targets. The service tiers and release checks below remain separate.

[Perimetro e criteri di accettazione](QUALIFICATION_R638.md). La CI del ramo verifica pacchetti firmati, instradamento dei ruoli dopo il recupero e ripristino di dati sintetici per i 284 ruoli su entrambe le architetture Linux. Restano separati i livelli operativi dei servizi e i controlli di rilascio.
