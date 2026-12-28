# Native trial payloads / Contenuto dei pacchetti di prova

## r636 · Trial evidence / Prove di collaudo

[English and Italian instructions](QUALIFICATION_R636.md) cover the component list, desktop notices, module signing keys and the native ARM test split. Verify each attempt separately.

[Procedura IT e EN](QUALIFICATION_R636.md) per distinta dei componenti, attribuzioni, chiavi dei moduli e prove ARM native. Verificare ogni tentativo separatamente.

## English

Use these reports to review installed files, license notices and direct dependencies before a trial. The native installer workflow writes one `native-payload.json` per platform. When artifact retention is enabled, the four reports are stored separately as `try-<attempt>-native-payload-<platform>`. Keep the original GitHub archive digests. The evidence applies only to the recorded commit, run and attempt.

| Platform | Inspected files | Check |
|---|---:|---|
| `ubuntu-amd64` | 7 | Read the DEB payload, the declared dependencies and ELF imports of GUI, CLI and agent. Compare the packaged copyright with the project license. |
| `macos-arm64` and `macos-x86_64` | 15 each | Check the copied app, seven Mach-O deployment targets and imports per architecture, the project license and three helper notices. Check the Cargo archive against both lockfiles and record the liblzma source and notice hashes. |
| `windows-x64` | 15 | Compare installed files with the portable ZIP byte for byte. Check seven x64 PE import tables, the project license, the Mesa notice and three helper notices. The generated Inno uninstaller is outside the application manifest. |

The five native packages comprise two disk images, one DEB, the Inno installer and its portable companion. The 52 measured files count the Windows payload once. The inventory includes 24 native files and 18 notices. Source links are Git blob IDs for selected build inputs. The Windows comparison handles casing and refuses colliding names. Earlier Windows media included the small Git for Windows launcher. The runner in trial 52136389712 lacked the expected Git for Windows subdirectory. The corrected build reads [Git LFS 3.8.1](https://github.com/git-lfs/git-lfs/releases/download/v3.8.1/git-lfs-windows-amd64-v3.8.1.zip) from the official release. It verifies the 5,870,805-byte archive and SHA-256 before parsing, extracts only one bounded executable to a fixed fresh path and checks its version during staging and installation. Verify Git for Git LFS and the Visual C++ x64 runtime on a clean Windows host.

### Review and limits

1. Obtain the original evidence from the installer jobs. Verify archive digests and the trusted source, run and attempt independently. Decode each report with duplicate-key rejection.
2. On the exact checkout, use `validate_reports(reports, manifest)` from `scripts/ci/native-payload-inventory.py`. Key the decoded reports by the four platform names above and supply the independently checked `RC-MANIFEST.json`. The collector matches package digests, source inputs, expected file sets, direct import records, license contents and macOS package inputs.
3. For regression tests run `python3 tests/test_native_payload_inventory.py`. On an inventory mismatch preserve the original evidence, investigate the build inputs and rebuild after review. Keep production approval withheld while distribution evidence is incomplete.

Treat installed files and archives as untrusted inputs. The inventory uses bounded regular files, checks expected names and rejects links, unexpected files and mixed attempts. It reads binaries without launching them. Separate installation tests run the application on isolated CI hosts. The build host, checkout, compiler, delivery of the original evidence and runner isolation remain trust boundaries.

XZ Utils 5.2.5 comes from the locked lzma-sys 0.1.20 source archive for the static macOS build. Review the crate pin, build recipe, licenses and minimum OS when updating it. The source record does not enumerate linked object files. Remaining work includes runtime-loaded components, deployment environment checks, license review of transitive components, verified origin of externally provisioned helpers, release signing and authenticated build provenance. The native reports alone issue no A-05 approval.

## Italiano

Il workflow degli installer produce un file `native-payload.json` per ciascuna piattaforma. Se la conservazione è abilitata, i rapporti hanno nome `try-<tentativo>-native-payload-<piattaforma>`. Conservare le impronte originali di GitHub e associare ogni prova a un solo commit, esecuzione e tentativo.

- **Ubuntu amd64.** Il controllo legge i sette file del DEB, le dipendenze dichiarate e le librerie importate da GUI, CLI e agente. Confronta il file di copyright con la licenza del progetto.
- **Mac ARM64 e Intel.** Su ciascuna architettura verifica i 15 file dell’app copiata dal DMG. Per i sette binari controlla sistema minimo e librerie importate. Confronta la licenza del progetto e le tre licenze degli strumenti inclusi. XZ Utils 5.2.5 proviene dall’archivio di lzma-sys 0.1.20 verificato rispetto ai due lockfile. A ogni aggiornamento riesaminare sorgenti, procedura di compilazione, licenze e sistema minimo.
- **Windows x64.** I 15 file installati devono coincidere con lo ZIP portabile. Sono compresi i sette binari PE e le sei licenze o note di attribuzione. Il confronto ignora le differenze di maiuscole e rifiuta i nomi duplicati. È escluso il programma di disinstallazione generato da Inno. Nel collaudo 52136389712 mancava il percorso atteso nel runner. La build corretta verifica dimensione e SHA-256 dello ZIP ufficiale di Git LFS 3.8.1 prima della lettura, estrae solo il programma completo in un percorso fisso libero e controlla la versione prima e dopo l’installazione. Sulle macchine pulite controllare anche la disponibilità di Git e del runtime Visual C++ x64.

Per verificare le quattro ricevute controllare prima le impronte degli archivi su GitHub e l’identità della prova. Sul checkout esatto passare a `validate_reports(reports, manifest)` i quattro rapporti indicizzati per piattaforma e il manifesto verificato separatamente. Rifiutare chiavi JSON duplicate. I cinque pacchetti corrispondono a 52 file, contando una volta i file comuni ai due formati Windows. Sono inclusi 24 binari e 18 licenze o note. Per ripetere i test eseguire `python3 tests/test_native_payload_inventory.py`.

Il controllo tratta gli archivi e i file installati come dati da verificare. Rifiuta collegamenti, file inattesi, inventari incompleti e tentativi diversi. Le prove di avvio sono separate. Restano da verificare i componenti caricati a runtime, le dipendenze transitive e le loro licenze, l’origine degli strumenti forniti dal sistema, il collegamento effettivo delle librerie statiche, gli ambienti di distribuzione, le firme e la provenienza autenticata delle build. In caso di discordanza conservare i riscontri e ripetere la compilazione dopo il riesame. La raccolta automatica non approva A-05.

Git LFS 3.8.1 · Windows amd64 · GitHub asset 666389255 · SHA-256 `5bb771c12b3dacc535e912d0270a010c209d4da2e63819c5918e3547c2defed9`

## r633 · Windows

[Trial evidence and rerun / Prove e ripetizione](QUALIFICATION_R633.md)

| Helper / Strumento | Release | Archive asset / Archivio | Executable SHA-256 / Impronta eseguibile |
|---|---|---:|---|
| age | 1.4.0 | 817765409 | `9524968f96e3295ff5366c722aa60270e6833f3e4f6886660558fba34fc377a7` |
| age-keygen | 1.4.0 | 817765409 | `79a2c0a7be8146525a883ce1e2614289f158bc33607e4d5d7f9b4cad6056ef43` |
| gh | 2.107.0 | 862567091 | `76f889ffbbae5ea459b92e11208bcf1d88a60f915655b5c39100e4033d900cf3` |
| git-lfs | 3.8.1 | 666389255 | `7b38b496056a452ef1ce7df3e3b5f18ef5e252c943f754cf22bfddb59ca4db1c` |

Update both source pins and file identities after reviewing new upstream releases. Verify the ZIP and installer independently. / Per aggiornare gli strumenti verificare le release originali e aggiornare sia le impronte degli archivi sia quelle degli eseguibili. Verificare separatamente ZIP e installer.
