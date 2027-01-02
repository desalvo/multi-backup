# multi-backup — portable handoff

**UAHP v1.0 • 2027-01-02**

Repository: [desalvo/multi-backup](https://github.com/desalvo/multi-backup)  
Authorized development branch: `ci/google-play`
Baseline source commit: [43427f5f73adeae2bbded518f2347669713c2cdb](https://github.com/desalvo/multi-backup/commit/43427f5f73adeae2bbded518f2347669713c2cdb).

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

## MB-17 · [Console IT](docs/MOBILE_CLIENTS_R218_IT.md) · [EN](docs/MOBILE_CLIENTS_R218_EN.md)

r664 adds a separate installable Android preview and owner-approved internal TestFlight export for the iOS and Mac console on ci/xcode-27. The developer signing workflow remains isolated.

La r664 prepara l’APK di prova separato e gli archivi per iPhone, iPad e Mac. Solo il titolare può approvare un invio interno su TestFlight dopo la verifica della CI della console. Nessuna pubblicazione pubblica o modifica all’ambiente Developer ID.

Local Xcode contract checks passed on r662. Require native Intel and Apple Silicon jobs, both client builds and approved internal testing on this exact revision. No public release or production qualification.

## MB-16 · Xcode 27 · 2027-01-02

r662 selects Xcode 27 on Apple Silicon with separate native Intel tests. Verify the SDK and the device, simulator and universal Mac console archives alongside the existing desktop and agent jobs. No upload to Apple or new signing environment in this checkpoint.

La r662 verifica Xcode 27 e gli SDK su Apple Silicon mantenendo i test Intel. La CI include gli archivi della console per iPhone, iPad e Mac e le prove native del desktop e dell’agente. La console usa il server HTTPS. La firma TestFlight e gli APK di prova restano separati.

The integrated r661 run 53227196652 failed a Linux worker test on ed4b346. No Developer ID retry is eligible. Require new first-attempt qualification on the development branch. Verify the Xcode preview on its own branch and record native test results separately. The cause of the r660 installer failure remains unconfirmed.

r661 checks the exact Developer ID Installer status, certificate chain and leaf fingerprint. A signing failure reports only the exception category and source locations. The first run explains how to sign with existing identities without reading secrets.

Both r660 workflows passed on attempt 1. Twelve original archives and 180 module hashes matched. The owner completed registration, CSR generation and certificate import. Both signing jobs on attempt 4 stopped with ValueError. The exact cause is unknown. Require full CI on r661 and two approved Apple receipts before any distribution. Stable remains blocked.

90 independent providers and 284 candidate roles. No static, bridge or planned roles. Lab qualification does not promote live service operations. Separate expansion evidence covers 53 proposals and 156 roles. No aggregate percentage.

## Project records

- r660 [Production CI](https://github.com/desalvo/multi-backup/actions/runs/53212009948) · [Integrated verification](https://github.com/desalvo/multi-backup/actions/runs/53212010130) · [Apple import](https://github.com/desalvo/multi-backup/actions/runs/53212009731/attempts/3) · [Apple signing failure](https://github.com/desalvo/multi-backup/actions/runs/53212009731/attempts/4)

- [Apple Developer ID](docs/APPLE_SIGNING.md) · [r659 run 53183968609](https://github.com/desalvo/multi-backup/actions/runs/53183968609) · [r659 run 53183968600](https://github.com/desalvo/multi-backup/actions/runs/53183968600) · [r659 run 53183968372](https://github.com/desalvo/multi-backup/actions/runs/53183968372)

- [r658 run 53181944109](https://github.com/desalvo/multi-backup/actions/runs/53181944109) · [r658 run 53181944113](https://github.com/desalvo/multi-backup/actions/runs/53181944113) · [r658 run 53181944227](https://github.com/desalvo/multi-backup/actions/runs/53181944227)

- [Windows signing and consent](docs/SIGNPATH.md) · [Code signing policy](CODE_SIGNING.md) · [Privacy](PRIVACY.md)
- r657 [Production CI](https://github.com/desalvo/multi-backup/actions/runs/53159372704) · [Integrated candidate](https://github.com/desalvo/multi-backup/actions/runs/53159372972)

- [Recovery before use](docs/QUALIFICATION_R657.md)

- [Role results and Rocky Linux build verification](docs/QUALIFICATION_R656.md)

- [Offline provider operations and scope](docs/QUALIFICATION_R655.md)

- [RC3 Early installation and rollback](docs/EARLY_RC3.md) · Verify signed evidence on the authorized source.
- [RC2 Early installation and rollback](docs/EARLY_RC2.md) · Verify signed assets before testing. The 118 lab-only roles still require synthetic data.

- [Paired laboratory verification](docs/QUALIFICATION_R647.md)

- [Two-generation recovery](docs/QUALIFICATION_R646.md)

- [Mac installer retries](docs/QUALIFICATION_R645.md)

- [Native module scheduling](docs/QUALIFICATION_R644.md)

- [Native installations and service labs](docs/QUALIFICATION_R643.md)

- [Apple Silicon checks](docs/QUALIFICATION_R642.md)

- [Restart and acceptance](docs/QUALIFICATION_R641.md)

- [Production software lab](docs/QUALIFICATION_R638.md)

- [Trial components and module evidence](docs/QUALIFICATION_R636.md)

- [OIDC and trial evidence](docs/QUALIFICATION_R635.md)

- [Specialist assessments and inventories](docs/QUALIFICATION_R633.md) · [Current decisions](docs/AGID_SECURITY_CONTROLS.json)

- [Qualification and remaining evidence](docs/QUALIFICATION_R631.md) · [Native inventory](docs/NATIVE_PAYLOAD_INVENTORY.md)
- [GitHub](docs/GITHUB_RECOVERY_FIELD.md) · [Proxmox VE and PBS](docs/PVE_PBS_REAL_FIELD_R205_IT.md)

- [Verified r629 trial and installation limits](docs/RC_VERIFICATION_R629.md)

- [Internal review rules](docs/INTERNAL_QUALIFICATION.md) · [Risk owners and response](docs/SECURITY_DECISIONS.md)
- [A](docs/agid-evidence/r657-a.json) · [B](docs/agid-evidence/r657-b.json) · [C and D](docs/agid-evidence/r657-c.json)
- [Four native readbacks](https://github.com/desalvo/multi-backup/actions/runs/52040080085) · [PG16 replication](https://github.com/desalvo/multi-backup/actions/runs/52038625186/job/160901872195)

- [Verified unsigned r618 ZIP](https://github.com/desalvo/multi-backup/actions/runs/51959589852/artifacts/17937395043) · [Verification and digests](docs/RC_VERIFICATION_R619.md)

- [docs/RC_VERIFICATION_R619.md](docs/RC_VERIFICATION_R619.md)

- [docs/AGID_SECTION_PAGES.json](docs/AGID_SECTION_PAGES.json)

- [docs/TECHNICAL_RC.md](docs/TECHNICAL_RC.md)

- [docs/SERVER_TRIAL_R614.md](docs/SERVER_TRIAL_R614.md)

- [docs/RC_EVIDENCE_R608.md](docs/RC_EVIDENCE_R608.md)

- [docs/RC_CYCLE_R604.md](docs/RC_CYCLE_R604.md)

- [docs/PROXMOX_VM_LAB.md](docs/PROXMOX_VM_LAB.md)

- [docs/CLUSTER_ACCEPTANCE_R599.md](docs/CLUSTER_ACCEPTANCE_R599.md)

- [docs/HANDOFF.md](docs/HANDOFF.md)
- [docs/RC_EXPANSION_AUDIT_R577.md](docs/RC_EXPANSION_AUDIT_R577.md)
- [docs/PROVIDER_EXPANSION_BACKLOG.json](docs/PROVIDER_EXPANSION_BACKLOG.json)
- [docs/PLUGIN_DYNAMIC_MIGRATION.json](docs/PLUGIN_DYNAMIC_MIGRATION.json)
- [docs/RC_RECOVERY_CATALOG_R578.md](docs/RC_RECOVERY_CATALOG_R578.md)

- [docs/AGID_SECURE_DEVELOPMENT.md](docs/AGID_SECURE_DEVELOPMENT.md)
- [docs/SECURITY_CREDENTIALS_AND_RISK.md](docs/SECURITY_CREDENTIALS_AND_RISK.md)

- [docs/MODULE_QUALIFICATION_IT_EN.md](docs/MODULE_QUALIFICATION_IT_EN.md)

## Next steps / Prossimi passi

- **MB-01** (done) Windows native NTFS and Linux PG16 passed 34 cases with 21 comparisons. Repeat on each integrated source.
- **MB-02** (in_progress) On January 1 PyPI still served Pillow 13.0.0. Recheck 13.1.0, both manifests, offline assets and audit results before January 6 UTC. No stable MB-58 waiver.
- **MB-03** (done) Review and consolidate historical drafts. The parallel runtime was deliberately excluded and follow-up scope moved to MB-04.
- **MB-04** (done) Both r646 production laboratory reports match for 90 modules, 284 roles, 568 archives and 1,704 archive denials. Repeat the check on each build.
- **MB-05** (done) Hosted cluster software acceptance passed on r602. See the five job links in the cluster verification record.
- **MB-06** (blocked) Optional field verification only. Use three isolated Proxmox guests for the operator-led trial. Physical Redfish, three independent hosts and external fencing require separate evidence and authorization. No power action approved.
- **MB-07** (done) Verified both full workflows and the original r645 ZIP with all four receipt groups at 37c928f.
- **MB-08** (done) Verify the new commit with verify-lab-pair.py after both workflows succeed. Require 180 matching module digests, 70 full and incremental pairs, 286 denials and six media restores per workflow.
- **MB-09** (done) RC2 published to Early after full workflows and verification of package and image identities.
- **MB-10** (done) r654 published RC3 Early after full CI, two PVE template restores and laboratory Authenticode verification.
- **MB-11** (done) r655 passed offline operations for all 118 restricted roles on two native Linux architectures. Full CI and stable trust tracked by MB-12.
- **MB-12** (in_progress) Verify the corrected pycparser 3.13 inventory. Require both full runs, Rocky 10 desktop and agent RPMs, and twelve matching archives with signed post-recovery operation reports on the same revision.
- **MB-13** (blocked) Stable requires 270 production records, operational scope for 118 restricted roles, resolution of MB-58 and verifiable production signing including Apple and Windows. Rust version tags remain blocked.
- **MB-14** (in_progress) r659 verified both Windows lab stages and negative controls. Foundation submission is outside scope. Require explicit acceptance of both Inno uninstallers, license review and closure of MB-58 before public signing.
- **MB-15** (in_progress) Verify updated Apple package checks in full CI. Reuse the imported identities. Obtain and check Intel and Apple Silicon signing and notarization receipts with owner approval.
- **MB-16** (in_progress) Verify Xcode 27 on Apple Silicon and preserve existing platform checks.
- **MB-17** (in_progress) Verify Mac, iPhone and iPad console archives, internal TestFlight controls and Android preview installation.

## Continuing work / Riprendere
Follow [AGENTS.md](AGENTS.md), [protocol](.handoff/PROTOCOL.md), [structured state](.handoff/state.json), [tasks](.handoff/tasks.json), [history](.handoff/history.jsonl) and [resume prompts](AI_RESUME_PROMPTS.md). Always inspect current GitHub branch, commit differences and exact-commit CI before edits. In ChatGPT, refresh `Multi-Backup-HANDOFF-GitHub.md` from GitHub after verification; never treat it as the source of truth. If another model cannot access ChatGPT Library, defer this refresh and report it.
