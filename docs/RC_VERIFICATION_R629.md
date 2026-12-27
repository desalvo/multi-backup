# Multi Backup 0.1.0 · r629 trial verification / Verifica della prova r629

[Source / Sorgenti](https://github.com/desalvo/multi-backup/commit/a5f291adb17bf0c01ed1f67b09c2475569deab08) · [Trial / Prova](https://github.com/desalvo/multi-backup/actions/runs/52049788685) · [Original ZIP](https://github.com/desalvo/multi-backup/actions/runs/52049788685/artifacts/17953730450) · [Production gate / Blocco di produzione](https://github.com/desalvo/multi-backup/actions/runs/52049788548/job/160947654791)

## Decision / Decisione

The unsigned lab trial passed 27 mandatory groups on attempt 1. Independent inspection found two macOS portability problems. Do not use the r629 DMGs to test installation on a clean Mac. The r630 correction requires new native results. No later build may reuse these receipts. Keep current backups and the previous recovery point.

La prova tecnica non firmata ha superato i 27 gruppi obbligatori al primo tentativo. L’ispezione ha rilevato due problemi di portabilità sui Mac. Escludere i DMG r629 dalle prove di installazione su Mac puliti. Per valutare la correzione r630 occorrono nuove prove native. Conservare i backup e il punto di recupero precedente. Ogni build richiede ricevute proprie.

| r629 observation | Riscontro e limite |
|---|---|
| 100 jobs passed. The duplicate NVMe/TCP job was skipped. All seven package digests and four external evidence groups matched. | 100 job riusciti e un duplicato NVMe/TCP escluso. Verificati 7 pacchetti e 7 ricevute JSON di 4 gruppi. |
| 180 matching module digests across two CI builds. Each matrix recorded 180 recoveries, upgrades and rollbacks, 1,132 tests passed and 24 ignored. | 90 moduli Linux su due architetture. Le chiavi temporanee della CI servono solo alle prove. |
| 21 recovery modules matched the x86-64 packages. Four disposable services, 17 artifact checks, 20 admin routes and one local SQLite CLI. | La verifica offline r630 ricontrolla ruoli, percorso, ambito e versione dello script. Le prove su archivi non attestano un servizio reale. |
| 166 of 284 roles admitted with limits. 118 excluded across 35 modules. No production qualifications. | 55 moduli coperti nel perimetro di prova, GitHub e PBS parziali, 33 interamente Preview. Mancano 90 ricevute per ciascuna delle tre categorie produttive. |
| Production CI recorded 43 successful jobs, one failure and 18 skipped. Cargo left tracked files unchanged. | Il controllo obbligatorio ha confermato 16 decisioni favorevoli su 18. Restano sospesi A-03 e A-05. La migrazione produttiva richiede ancora prove operative, firma autorizzata e instradamento. |

## Service coverage for A-03 / Copertura dei servizi per A-03

| Component and observed test | Boundary and remaining work / Limiti e verifiche residue |
|---|---|
| [OCI and Kind](https://github.com/desalvo/multi-backup/actions/runs/52049788685/job/160937910580) · Gateway access, CSRF, logout across replicas, pod replacement and encrypted PVC recovery. | Real pods, fixture Route and VM definitions. Verificare a parte controllo degli ingressi e autorizzazioni dell’ambiente finale. |
| [Linux agent](https://github.com/desalvo/multi-backup/actions/runs/52049788685/job/160937914518) and [Windows](https://github.com/desalvo/multi-backup/actions/runs/52049788685/job/160941134334) · 34 Windows cases and 21 comparisons with PostgreSQL 16 on Linux. | Test agent and isolated peer. Verificare le piattaforme finali con i binari distribuiti e le autorizzazioni effettive. |
| [Database replicas](https://github.com/desalvo/multi-backup/actions/runs/52049788475/job/160937866357) · TLS tunnel, revoked peer denial, WAL replay and controlled promotion. | Old primary stopped first. Restano escluse la perdita simultanea degli host e la verifica fisica del fencing. |
| [Debian 12 and 13](https://github.com/desalvo/multi-backup/actions/runs/52049788685/job/160937909400) · HTTPS, origin checks, classic and hybrid recovery, missing proof refusal. | Chroot service tests. All 16 isolated helper combinations worked after the r628 fix. Nessun avvio su Proxmox. |
| [Security checks](https://github.com/desalvo/multi-backup/actions/runs/52049788685/job/160937909639) and [control tests](https://github.com/desalvo/multi-backup/actions/runs/52049788685/job/160937910402) · 202 tests in 82 distinct checks. | Internal evidence only. Registrare per ogni superficie le prove specialistiche ancora mancanti, i risultati e il riesame delle correzioni. |

## Package inspection for A-05 / Ispezione dei pacchetti per A-05

The two CycloneDX 1.6 inventories distinguish the 648 Rust source components from selected shipped files. The trial inventory covers 76 files including 45 native executable occurrences and 306 installed Debian package entries across both images. All eleven Windows Inno payload files match the portable ZIP. GUI and CLI import VCRUNTIME140.dll. Verify the x64 runtime and Git availability on the test host. Release-specific dynamic dependencies, OCI layers, licensing and authenticated build provenance remain open.

La distinta delle 648 componenti dei sorgenti Rust include dipendenze condizionali e di prova. La distinta dei file distribuiti censisce 76 file selezionati, fra cui 45 occorrenze di binari nativi, e 306 voci di pacchetti Debian nelle due immagini. Gli 11 file installati da Inno coincidono con lo ZIP portabile. Su Windows verificare la disponibilità del runtime x64 per VCRUNTIME140.dll e di Git. Restano da riconciliare dipendenze effettive, livelli OCI, licenze e attestazioni delle build di rilascio.

The r629 GUI and CLI load Homebrew liblzma on both architectures. The biometric adapter declares minimum macOS 26 on ARM64 and 15 on Intel. The r630 packaging script selects the locked lzma-sys 0.1.20 sources (XZ Utils 5.2.5) and targets macOS 13 for Rust and Swift. Include this native component in dependency maintenance. The import check examines all seven Mach-O files, rejects external library paths and compares the embedded minimum with the bundle requirement. It does not cover runtime discovery, a physical Mac running macOS 13, biometric enrollment or notarization.

Su entrambi i DMG r629 interfaccia e CLI richiedono liblzma di Homebrew. Il componente biometrico richiede macOS 26 su ARM64 e 15 su Intel. La r630 compila liblzma dai sorgenti vincolati nel lockfile e imposta macOS 13 per Rust e Swift. Mantenere anche questa libreria nell’inventario degli aggiornamenti. Il controllo esamina i sette file Mach-O. Restano da provare il caricamento a runtime, un Mac con macOS 13, l’uso effettivo di Touch ID e la notarizzazione.

## Verification / Verifica

Use the clean r629 Git checkout and original Actions ZIP (416555768 bytes). Check the digest in GitHub first. Normalize the four receipt directories as in [offline verification](RC_VERIFICATION_R619.md). Per ripetere la verifica utilizzare il checkout Git pulito della r629, lo ZIP originale e le quattro cartelle delle ricevute dello stesso tentativo.

```sh
python3 scripts/ci/verify-technical-rc.py "$ZIP" \
  --source a5f291adb17bf0c01ed1f67b09c2475569deab08 --run 52049788685 --attempt 1 \
  --sha256 090a7a701cb136ee964a379e8d4d790aff5e3e6a182f0200c1f8d4350c80f101 \
  --receipts "$EVIDENCE/receipts"
```
