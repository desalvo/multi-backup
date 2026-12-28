# r633 · Internal security review and build evidence / Revisione interna e prove di build

## Evidence and limits / Evidenze e limiti

[Source r632](https://github.com/desalvo/multi-backup/commit/d81ae29da49ca122ed78addfb5aa1d9f90ac8d02) · [Trial 52138806662, attempt 6](https://github.com/desalvo/multi-backup/actions/runs/52138806662/attempts/6) · [Production job 161296672212](https://github.com/desalvo/multi-backup/actions/runs/52138806500/job/161296672212)

| Check / Verifica | Verified on r632 / Verificato sulla r632 |
|---|---|
| Internal specialist reviews / Revisioni specialistiche interne | [Client and agents / Client e agenti](reviews/r632-client.md) · [API, cluster and network / API, cluster e rete](reviews/r632-server.md) · [Providers and storage / Moduli e archivi](reviews/r632-modules.md) |
| Trial / Prova | 98 successful jobs, one redundant NVMe job skipped by design, one cancelled and the final gate failed. / 98 job superati, un duplicato NVMe escluso come previsto, un annullamento e controllo finale fallito. |
| Evidence / Riscontri | 88 checks, 266 test executions, Windows–PG16 34 cases and 21 comparisons. / 88 verifiche, 266 esecuzioni, 34 casi Windows–PG16 e 21 confronti. |
| Modules / Moduli | 180 matched digests in two builds, 180 package recoveries, 568 role checks, 1,704 denials before worker entry and 21 signed recovery routes. / 180 impronte identiche in due build, 180 pacchetti ripristinati, 568 verifiche dei ruoli, 1.704 dinieghi prima dell’avvio e 21 percorsi di recupero firmati. |
| Packages / Pacchetti | All five desktop assets and both LXC archives rehashed. Four native reports cover 48 files, 24 executables or libraries and 14 notices. / Ricalcolate le impronte dei cinque pacchetti desktop e dei due archivi LXC. Quattro inventari nativi coprono 48 file, 24 binari e 14 note. |

### English

**A-03.** The owner authorized three AI specialists for internal verification. Each evaluated a different interface and documented tests, outcomes, corrections and exclusions. These reports cover the tested interfaces of the unsigned lab trial. They are tracked source inputs. A positive A-03 decision must cite all three. Reviewers assess changes against the new digest independently. This is an internal assessment with defensive regression evidence. It does not attest an external penetration test, public authority approval or deployed security. Repeat after any source change and before operational use. Never put private findings or raw service logs in these files.

[Vault job 161457780718](https://github.com/desalvo/multi-backup/actions/runs/52138806662/job/161457780718) acquired no macOS ARM runner. The same source passed that native suite in [job 161294027512](https://github.com/desalvo/multi-backup/actions/runs/52138806500/job/161294027512). Keep the runs separate. No trial bundle can be assembled from those combined results. r633 queues ARM installer builds separately from ARM contracts. The signed module caller reserves a contract slot so the qualified child workflow stays unchanged. All target architectures, mandatory checks and attempt boundaries remain in force. A queue cannot guarantee hosted capacity.

**A-05.** An upstream change, mismatched archive or substituted program can affect backup and restore. The r632 Windows helper bytes were compared with upstream ZIPs. r633 replaces mutable runner copies with pinned age 1.4.0 and GitHub CLI 2.107.0 releases and retains Git LFS 3.8.1. Check archive and executable sizes and SHA-256 before use. Verify all four programs again in the Inno installation, in the standalone portable copy and at report collection. Launch the portable GUI self-test with a restricted search path and run a separate hybrid recovery. Check Git and the Visual C++ DLL on the hosted runner. A hosted environment cannot establish clean-host compatibility.

The two original LXC inventories had five missing notice hashes each. The new reader reprocessed both archives and accounted for 157/157 and 149/149 packages, with unchanged package database and executable hashes. It resolves a single Debian documentation alias in memory using a regular notice from the same package version. It refuses conflicting identities, links outside the directory, chains and missing notices. The earlier OCI inventory included 93 packages, two without direct notices. Verify the fresh OCI export independently.

The r632 lockfiles contain 272, 332 and 436 rows including local packages and repeated components. Independent offline inspection verified all 555 distinct registry archives and all 16 resolved Linux wheels. All had license declarations. 58 crates lacked separately recognized notice files. For 54 of these, root notice files were located at the archive’s recorded upstream revision. Review applicability individually. Two winapi archives lack a pinned revision. The dispatch and r-efi archives need manual notice review. These counts include conditional build inputs. Distribution still requires actual linked and loaded component analysis, redistribution review, build provenance and authorized signatures. The release gate retains its independent authority.

### Italiano

**A-03.** Il titolare ha autorizzato tre revisori IA per il controllo specialistico interno. Le sintesi riportano prove, esiti, correzioni ed esclusioni per interfaccia. Fanno parte della sorgente verificata e devono essere citate tutte e tre per approvare A-03. I revisori valutano separatamente le modifiche rispetto all’impronta precedente. Il parere riguarda il collaudo tecnico interno e le regressioni difensive. Sono esclusi il penetration test esterno, la certificazione di un ente e il funzionamento in produzione. Ripetere il riesame al cambio di sorgente. Conservare in sede privata eventuali rilievi riservati e log.

Il job 161457780718 non ha ottenuto un runner macOS ARM. La stessa prova è riuscita sullo stesso sorgente nel job indipendente 161294027512. È vietato unire tentativi per assemblare il pacchetto. La r633 accoda separatamente installazioni e verifiche dei contratti su ARM. La chiamata dei moduli prenota il posto in coda, mantenendo invariato il workflow qualificato. Restano obbligatorie tutte le prove e le architetture. La disponibilità dei runner dipende da GitHub.

**A-05.** Una copia diversa degli strumenti può alterare la copia o il ripristino. Le quattro utilità Windows della r632 coincidono con gli ZIP ufficiali. La r633 blocca origine, dimensioni e impronte di age 1.4.0, GitHub CLI 2.107.0 e Git LFS 3.8.1. Ripete il controllo dopo installazione, estrazione e raccolta dei rapporti. Avvia la GUI portabile con percorsi limitati e verifica separatamente il ripristino ibrido. Verifica Git e la DLL Visual C++ sul runner. Resta distinto il collaudo su Windows pulito.

La rilettura degli archivi LXC ha risolto cinque riferimenti condivisi per immagine. Le note coprono 157 pacchetti su Debian 12 e 149 su Debian 13. Restano invariate le impronte di database e programmi. Il controllo usa solo l’indice in memoria, limita i collegamenti alla stessa directory e versione e rifiuta catene, conflitti e note assenti. Verificare di nuovo l’immagine OCI, che in precedenza aveva 93 pacchetti e due note senza impronta diretta.

Il controllo fuori linea ha confrontato con i tre lockfile 555 archivi Rust distinti e con la ricevuta Linux 16 wheel. Tutti dichiarano una licenza. Per 58 crate manca un file di attribuzione separato riconosciuto. Per 54 di questi sono state trovate note nella radice del progetto alla revisione indicata nell’archivio. Due archivi winapi non riportano la revisione. Per dispatch e r-efi verificare le note a mano. Il conteggio include le dipendenze condizionali. Per la distribuzione verificare componenti effettivamente collegati e caricati, diritti, provenienza e firme autorizzate.

## Reproduction / Riproduzione

Supply a flat local directory of the locked registry archives and the exact wheels from the validated trial receipt. No installation or network requests. Use the commit, run and attempt from the independently authenticated source. / Fornire una directory locale con gli archivi dei lockfile e le wheel esatte della ricevuta verificata. Il comando non installa nulla e non accede alla rete. Verificare separatamente identità del commit, esecuzione e tentativo.

```sh
python3 scripts/ci/component-notices.py --cache "$CACHE" --wheels "$WHEELS" \
  --source-commit "$SOURCE" --run-id "$RUN" --run-attempt "$ATTEMPT" \
  --output "$OUT/component-notices.json"
python3 -m unittest tests.test_component_notices tests.test_native_payload_inventory \
  tests.test_windows_helpers tests.test_runtime_inventory tests.test_agid_security
python3 scripts/ci/check-agid-security.py
```

## r634 · Windows portable test / Prova portabile Windows

r634 selects one installed Git for Windows launcher for the isolated ZIP test. Retain the three A-03 specialist reports and reassess the exact source. No field change or distribution.

The r633 Windows runner passed installed recovery and the 14-file inventory, then tried three Git paths as a single command. Repeat standalone recovery and all integrated checks on one attempt. Reconcile all seven packages and the remaining A-05 evidence.

La r633 ha superato il recupero installato e la verifica dei 14 file. PowerShell ha restituito tre percorsi Git come un solo comando. La r634 usa esclusivamente il programma in Git\cmd sotto Program Files e ne verifica la presenza prima della prova portabile. Ripetere il collaudo completo su un unico tentativo.

[Windows r633](https://github.com/desalvo/multi-backup/actions/runs/52266627211/job/161633865915) · [Review index / Indice delle revisioni](https://github.com/desalvo/multi-backup/actions/runs/52266626417)
