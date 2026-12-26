# Multi Backup 0.1.0 · Trial verification / Verifica della prova tecnica

## Read before using the package / Prima di usare il pacchetto

**EN** Use only a successful [integrated verification](https://github.com/desalvo/multi-backup/actions/workflows/rc-qualification.yml) on `feature/r423-independent-virtual-storage`. Obtain the full commit, run, attempt and artifact digest independently from that run. Use the original Actions ZIP in a private directory on a trusted host. Internal checksums alone cannot authenticate a repacked or locally assembled bundle. The unsigned trial permits synthetic data on isolated systems under trusted administration. Keep independent copies. Follow [the scope and recovery instructions](TECHNICAL_RC.md).

**IT** Usare esclusivamente una [verifica integrata](https://github.com/desalvo/multi-backup/actions/workflows/rc-qualification.yml) conclusa con successo sul ramo indicato. Ricavare da GitHub il commit completo, l’esecuzione, il tentativo e l’impronta dell’artefatto. Conservare lo ZIP originale in una directory privata su un sistema fidato. Le impronte interne da sole non autenticano un archivio ricostruito. Per la prova non firmata usare dati sintetici su sistemi isolati con amministratori fidati. Conservare copie indipendenti e seguire le [istruzioni di recupero](TECHNICAL_RC.md).

```sh
python3 scripts/ci/verify-technical-rc.py "$ZIP" \
  --source "$COMMIT" --run "$RUN_ID" --attempt "$ATTEMPT" \
  --sha256 "${ACTIONS_DIGEST#sha256:}"
```

**EN** Run from this trusted checkout with Python 3.11+ and the matching role policy. The checker reads the archive without extraction or execution. It verifies the external digest first, then the exact member list, file types, size limits, checksums, manifest, gates, catalog, 90 provider records and per-role exclusions. It rejects duplicate JSON keys, unexpected paths, links, incomplete families and unsupported claims. A successful check alone cannot prove who built the software.

For deeper verification, use a fresh working directory containing `receipts/try-N-automated-control-evidence`, `receipts/try-N-scoped-provider-recovery`, `receipts/try-N-signed-candidate-package-matrix` and `receipts/try-N-windows-unix-pg16-proof` from the same attempt N. Check each original Actions digest before unpacking. Normalize the four directory names once with the following command and add `--receipts "$WORK/receipts"` to the ZIP check. Without that argument, `external_receipts_checked` is false. With it, seven JSON digests are compared and the verifier checks the Windows case list, the package matrix and the module hashes for the 21 recovery routes. The CI additionally rebuilds the exact-source index and validates the control and component inventories. Save the original receipts before retention expires.

**IT** Eseguire dal checkout fidato con Python 3.11 o successivo e la stessa politica dei ruoli. Il verificatore legge l’archivio senza estrarlo né eseguirlo. Dopo l’impronta esterna verifica i nomi, i tipi, le dimensioni, le impronte dei file, il manifesto, i controlli obbligatori, il catalogo e i limiti per ciascun ruolo dei 90 fornitori. Respinge chiavi JSON duplicate, percorsi imprevisti, collegamenti, prove incomplete e dichiarazioni di qualifica indebite.

Per la verifica estesa scaricare le quattro ricevute sopra indicate dal tentativo N. Controllare le singole impronte GitHub prima di estrarle nelle rispettive directory. Normalizzare i nomi una sola volta con il comando seguente e aggiungere `--receipts "$WORK/receipts"` al comando di verifica. In assenza delle ricevute esterne l’esito riporta `external_receipts_checked=false`. Con le ricevute, il verificatore confronta le sette impronte JSON, i casi Windows, la matrice dei pacchetti e le impronte dei 21 moduli usati nel recupero. La CI verifica anche l’indice dei sorgenti e gli inventari dei controlli e dei componenti. Conservare le ricevute prima della scadenza.

```sh
CHECKOUT=$PWD
(cd "$WORK" && GITHUB_RUN_ATTEMPT="$ATTEMPT" python3 "$CHECKOUT/scripts/ci/attempt-artifacts.py" receipts)
```

## Technical review of r618 / Revisione tecnica della r618

Three separate AI reviews examined [the r618 source](https://github.com/desalvo/multi-backup/commit/9f7906dd4161bdc401e4bc43c0b45281591e2ec6) and available [first-attempt evidence](https://github.com/desalvo/multi-backup/actions/runs/51959589852/attempts/1). That attempt failed. Its individual results are diagnostic only. The table groups the findings by [the project controls](AGID_SECURITY_CONTROLS.json). All 18 formal reviews remain pending. The [annex page map](AGID_SECTION_PAGES.json) covers 69 headings in the four pinned documents.

Tre revisioni tecniche separate con assistenti IA hanno esaminato lo stesso commit r618 e le prove disponibili del primo tentativo. Quel tentativo è fallito. I riscontri sono esclusivamente diagnostici. Le 18 approvazioni formali restano aperte. La mappa dei quattro documenti di riferimento comprende 69 intestazioni verificate.

| ID | Evidence and limits | Riscontro e limite |
|---|---|---|
| A-01 | 158 roles eligible within the documented scope. 126 excluded. The list alone cannot enforce access. | 158 ruoli ammessi con limiti, 126 esclusi. Servono anche i controlli di accesso. |
| A-02 | The review index binds a clean checkout. Each independent approval still needs its own evidence. | L’indice identifica il checkout pulito. Ogni approvazione richiede prove proprie. |
| A-03 | Automated scans and regression tests cover selected paths. Specialist testing remains open. | Scansioni e regressioni mirate. Restano le prove specialistiche. |
| A-04 | Recheck the bounded #58 exception on 2026-12-30. It expires on 2027-01-06 UTC. | Riesaminare il 30 dicembre la deroga limitata #58, in scadenza il 6 gennaio 2027 UTC. |
| A-05 | Three Rust lockfiles and 16 Linux wheel entries describe build inputs. Obtain final binary and container inventories separately. | Tre lockfile Rust e 16 voci wheel Linux documentano gli input. Mancano gli inventari finali di binari e container. |
| B-01 | Path and XML checks now have a companion test for parameterized Proxmox witness queries. | Ai controlli su percorsi e XML si aggiunge la prova sui parametri SQL del testimone Proxmox. |
| B-02 | Session limits and scope checks exist. Extend HTTP evidence across sites after revocation. | Verificati limiti di sessione e ambiti. Estendere le prove HTTP tra siti dopo la revoca. |
| B-03 | The public Git and LFS test checks inherited privileges. Review credential rotation separately. | La prova Git e LFS pubblici verifica i privilegi ereditati. Resta la rotazione delle credenziali. |
| B-04 | 34 Windows cases and 21 comparisons with a Linux PostgreSQL 16 peer. The test agent is built separately from the installer. | 34 casi Windows e 21 confronti con Linux e PostgreSQL 16. L’agente di prova è compilato separatamente dall’installer. |
| B-05 | Two local NTFS denials cover permissions and a second hard link. Extend tests to interruption during writes. | Due rifiuti locali NTFS per permessi e collegamento fisico. Estendere alle interruzioni durante la scrittura. |
| B-06 | Aggregate counters limit disclosure. Protect operator logs and verify rotation. | Contatori aggregati per limitare la divulgazione. Proteggere i log e verificarne la rotazione. |
| B-07 | Test timeout isolation for a silent process. Review native ABI, inherited OS privileges and child cleanup separately. | Provato il timeout di un processo silenzioso. Restano ABI nativa, privilegi ereditati e chiusura dei processi figli. |
| B-08 | Compare 21 x86-64 module hashes. Four disposable services and 17 exported artifacts have different recovery coverage. | Confrontare 21 impronte x86-64. Quattro servizi temporanei e 17 esportazioni offrono coperture diverse. |
| C-01 | The Kubernetes fixture uses a single database. [Three-node evidence](CLUSTER_ACCEPTANCE_R599.md) is separate. | Il laboratorio Kubernetes usa un solo database. La prova a tre nodi è separata. |
| C-02 | Isolated test configurations leave deployment network policies and host ACLs to be verified. | Le configurazioni isolate lasciano da verificare politiche di rete e permessi sugli host finali. |
| C-03 | 180 package recovery, upgrade and rollback cases use temporary keys. 1,132 tests passed, 24 ignored. | 180 combinazioni di recupero, aggiornamento e ritorno alla versione precedente con chiavi temporanee. 1.132 test superati e 24 ignorati. |
| D-01 | Partition and lease tests exercise stale writer denial. Physical fencing remains outside the trial. | Le prove di partizione e scadenza negano scritture obsolete. Escluso il fencing fisico. |
| D-02 | Monitoring hides user identifiers. Check access to actor logs, retention and incident handling at each site. | Il monitoraggio omette gli identificativi. Verificare per sito accessi ai log, conservazione e gestione degli incidenti. |

## r619 · Additional tests / Test aggiuntivi

On Linux, 485 Python tests passed. The updated automation executed 170 tests across 72 distinct checks. This includes six explicitly selected recovery tests that require age and that ordinary Cargo runs ignore. The tests use temporary files for a pinned Dropbox archive, a Fibre Channel image and four checks of nonblank destination refusal across FC, iSCSI, LVM and NVMe-oF. They do not change the counts in earlier CI receipts. The 18 dynamic integration tests, 15 PostgreSQL 16 scenarios and 34 loopback HTTPS cases also passed locally. The PostgreSQL fixture supplied the age tool directory to the disposable plugin host. The shipped plugin configuration is unchanged.

Su Linux sono passati 485 test Python. L’automazione aggiornata ha eseguito 170 test in 72 verifiche distinte. Sei prove di recupero con age, normalmente escluse da Cargo, usano file temporanei per un archivio Dropbox vincolato alla revisione, un’immagine Fibre Channel e quattro rifiuti di destinazioni non vuote per FC, iSCSI, LVM e NVMe-oF. I conteggi delle ricevute CI precedenti restano invariati. In locale sono passati anche 18 test di integrazione dinamica, 15 scenari PostgreSQL 16 e 34 casi HTTPS su loopback. Il laboratorio PostgreSQL ha reso disponibile age al processo temporaneo dei plugin senza modificare la configurazione distribuita.

## Interpreting the evidence / Interpretazione delle prove

The macOS DMGs use ad hoc signatures. The Windows test installs the EXE and inspects the portable ZIP. The Debian LXC checks run in a chroot. These tests establish neither Apple notarization nor Authenticode, Proxmox boot, live cloud access or production qualification. No provider or role is promoted by this review.

I DMG macOS usano firme ad hoc. Windows prova l’installazione dell’EXE e controlla lo ZIP portatile. Le prove LXC Debian usano un chroot. Restano esclusi notarizzazione Apple, Authenticode, avvio reale su Proxmox, accesso al cloud di produzione e qualifica produttiva. Nessun ruolo o fornitore cambia stato per effetto di questa revisione.

## r619 · Trial verification / Verifica della RC tecnica

The unsigned 0.1.0 technical RC is verified on r618 (9f7906dd4161). r619 adds offline ZIP verification, recovery module hash matching and 72 automated checks covering 170 tests. The installer sources and production requirements are unchanged. Keep 126 Preview roles excluded.

Integrated run 51959589852 attempt 2 passed all 27 mandatory software families, lifecycle and RAM checks. All seven package digests matched. The r618 control receipt covers 132 tests. The 170-test plan and 485 Python tests were run locally for r619. Production remains blocked by 18 pending independent approvals and zero production-qualified roles. Do not sign, publish or deploy.

RC tecnica 0.1.0 non firmata verificata sul commit r618. Il secondo tentativo ha superato le 27 famiglie obbligatorie e le prove aggiuntive. Confermate le impronte di tutti i sette pacchetti e dei 21 moduli di recupero. Su 284 ruoli, 158 rientrano nella prova limitata e 126 Preview restano esclusi. La r619 aggiorna gli strumenti di verifica senza ricostruire gli installer. Restano aperte le 18 approvazioni formali e la qualifica produttiva.

[GitHub Actions](https://github.com/desalvo/multi-backup/actions/runs/51959589852/attempts/2) · [Evidence / Prove](https://github.com/desalvo/multi-backup/blob/feature/r423-independent-virtual-storage/docs/RC_VERIFICATION_R619.md)

[Original ZIP / ZIP originale](https://github.com/desalvo/multi-backup/actions/runs/51959589852/artifacts/17937395043) · SHA-256 `f6512b11b90e45a0b530679a1772cab9aac621f475a54eca35a6805cad50e7ea`

### r618 · Asset digests / Impronte dei pacchetti

The GitHub ZIP contains 403,790,928 bytes. Its retention ends on 25 January 2027 at 21:35 UTC under the current policy. Download it from the successful run while available. The [gate evidence](https://github.com/desalvo/multi-backup/actions/runs/51959589852/artifacts/17936374059) and [native manifest](https://github.com/desalvo/multi-backup/actions/runs/51959589852/artifacts/17935559906) are separate. Individual inputs can expire sooner. The package matrix rebuilt from the twelve downloaded shards matched the Actions matrix byte for byte. The original bundle was checked with all four external receipt groups, including the seven receipt digests. Both LXC streams passed decompression checks and all six portable Windows executables had AMD64 PE headers.

La conservazione dello ZIP GitHub è prevista fino al 25 gennaio 2027 alle 22:35 italiane. Le prove intermedie possono scadere prima. La matrice ricostruita dai dodici gruppi scaricati coincide byte per byte con quella di Actions. Lo ZIP è stato controllato con le quattro serie di ricevute esterne e le relative sette impronte. Entrambi i flussi LXC hanno superato la verifica di decompressione. Tutti i sei eseguibili Windows portatili hanno intestazioni PE AMD64.

| File | Bytes | SHA-256 |
|---|---:|---|
| `multi-backup-r217-rc-preview-macos-arm64.dmg` | 39535327 | `2ffe50fe3076bf058d4c47d87b87072db03938f947e3374db8de8f2617f5ad48` |
| `multi-backup-r217-rc-preview-macos-x86_64.dmg` | 43694336 | `a3e6ef56d71c4b91ccb13170711e181993b5ddd79d982be10fcfc4bbb9151ee3` |
| `multi-backup-rust-preview-windows-x64.exe` | 39842300 | `ab302f6bd20a06e1f6a8dae9c5cdc39e5041777a7da2fdee79ea0a602681da23` |
| `multi-backup-rust-preview-windows-x64.zip` | 56099833 | `d42a064a24f1bf2e6836978cd62aeb01f365d51aa6b11c1c2d05f2f9d4413274` |
| `multi-backup-rust-rc-0.1.0~rc0.r217+ubuntu24.04-amd64.deb` | 9473786 | `1340eb594477ea18475d47ca31bedcdc5be75fabfd01cef94607961d7869f54a` |
| `multi-backup-server_0.1.0-r224-debian12_amd64.tar.zst` | 105633684 | `428d827d5c50266601e6537dd60bba1e641fb0291d47b649fdff48cac2656e08` |
| `multi-backup-server_0.1.0-r224-debian13_amd64.tar.zst` | 113084507 | `5f0d6b1ff0f5aab4887cd26a6e1f72825310f8884b85998d01e33f3e68b65506` |
