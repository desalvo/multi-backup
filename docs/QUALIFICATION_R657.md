# r657 · Recovery before use / Ripristino prima dell’uso

[Source r656](https://github.com/desalvo/multi-backup/commit/569ca94617d68ef0c4413e4910f72aa708e24c41) · [Role trials](https://github.com/desalvo/multi-backup/actions/runs/53139903731) · [Production CI](https://github.com/desalvo/multi-backup/actions/runs/53139903908) · [Integrated trial](https://github.com/desalvo/multi-backup/actions/runs/53139903949)

## English

The r656 offline reports passed on both native Linux targets. Each had 87 positive operations on unmodified modules, 31 on separate test builds, 443 request denials and 31 rejections of simulated endpoints by stock modules. The 236 observation IDs were distinct. The independent RC3 check below matched 70 out of 70 original module digests. The first integrated attempt failed during final reconciliation. Production restarted at source after GitHub cancelled an unassigned Apple Silicon job. The replacement Apple Silicon check passed and production was still running at inspection. These counts describe the baseline only.

### Linux dependency inventory

The [r656 integrated job](https://github.com/desalvo/multi-backup/actions/runs/53139903949/job/164579850295) stopped before uploading its technical bundle. Its original wheel report resolved pycparser 3.13 instead of the reviewed 3.12. The two signed Linux package matrices still agreed on all 180 module identities, with 568 archive restores and 1,704 denials per workflow. These measurements do not repair the missing bundle.

A separate download of all 16 wheels matched the measured GitHub digests. The changed [pycparser distribution](https://pypi.org/project/pycparser/3.13/) declares BSD-3-Clause. The license file has unchanged bytes at the new versioned path. The original archive comparison rejects the old inventory and accepts the corrected one with all 555 Rust checksums intact. The collector now checks names, versions and bytes against the reviewed list before parsing a wheel for its declaration and notices. A missing, extra or altered wheel stops collection before report output. Keep fresh resolution, both independent audits and the final SBOM check. Never auto-approve a new download or use a late report to authorize an earlier build. A compromised source repository or runner remains outside these checks.

Run `python3 -m unittest discover -s tests -p test_python_wheel_inventory.py`. Inspect metadata and license bytes offline before updating a pin. No change to the Pillow exception, runtime grants or release authority.

### Installation and trial boundary

A separate local test checked the GPG signature of the [RC3 Early](EARLY_RC3.md) checksum list against the repository fingerprint, both catalog ZIP digests, the catalog signer pin, catalog signatures, all 180 Ed25519 manifest signatures, the ELF architectures and content hashes. On Debian 13 x86-64, the original CLI and worker installed, backed up, verified, recovered and reinstalled all 90 signed Early packages in private temporary directories. The test rejected the wrong key, truncated data and overwrite for each package. The 35 restricted modules used the new recovery routine with RC3 executables. The remaining 55 used the existing package exercise. ARM64 package inspection did not execute ARM code. These observations concern package recovery only. They are separate from CI results for this revision.

The two full workflows now each run the 118 operations after encrypted recovery and fresh native installation. Each architecture uses 35 original libraries and eight isolated variants. Before accepting a matrix the consumer must match both report digests from the producing jobs, verify disposable Ed25519 signatures, compare all 70 stock identities, and rebuild the exact per-role observations. Denial counts must match each role individually. The three archive refusals require CLI exit 2 with no standard output. A process crash, timeout or a change to the recovered files during replay fails the check. Each package recovery and operation recovery requires fresh ciphertext. AFS and iCloud output roles require a refused server request and separate CLI success. The original signed module must reject each modeled endpoint. The 31 positive operations on models cannot establish vendor behavior. See [the scope table](QUALIFICATION_R655.md).

The runner and checked-out workflows are trusted for production of test data. A compromised runner could sign its own results. Keep approval and distribution keys out of this lab. Do not retain local private material, requests or backup data. Only the bounded reports leave the runner, for 30 days. Changing a module, mount restriction, negative case or role requires reviewing its checks and obtaining fresh evidence. Reject missing or stale reports even if a different attempt succeeded.

### Verification

Run the tests below from the repository. For full verification follow [the restart procedure](QUALIFICATION_R645.md) and [the paired archive procedure](QUALIFICATION_R647.md). On r657 the twelve required digests include the eight original entries and two additional ZIPs per workflow in its own directory, using that workflow’s evidence attempt N.

- `try-N-offline-roles-ubuntu-24.04.zip`
- `try-N-offline-roles-ubuntu-24.04-arm.zip`

Each contains exactly `verified.json`. Both runs must use the same source. The offline verifier checks independent cycles, ciphertexts, observation IDs and signing keys. Reproducible binaries may match across runs. Keep the separately obtained Actions digest map outside the downloads.

```sh
python3 -m unittest discover -s tests -p test_provider_recovery_join.py
python3 -m unittest discover -s tests -p test_qualification_evidence.py
python3 -m unittest discover -s tests -p test_verify_lab_pair.py
python3 scripts/ci/check-agid-security.py --require-complete
python3 scripts/check-production-gate.py
```

### Stable decision

On January 1 the strict migration check on r656 using the RC3 catalog found 166 bounded roles and 118 restricted roles. Production still lacks three records for each of 90 providers. Follow [the production evidence rules](INTERNAL_QUALIFICATION.md) for recovery, signed lifecycle and routing. Do not use Early or disposable signers as production credentials. [The Pillow advisory](https://github.com/python-pillow/Pillow/security/advisories/GHSA-rr9w-vmjp-9cg9) identifies 13.1.0 as fixed. [PyPI](https://pypi.org/project/pillow/) still served 13.0.0. MB-58 expires January 6 at 00:00 UTC and excludes stable. Check both manifests, the offline wheels and their inventories before distribution. The Rust publisher blocks version tags. Require production artifact signing and verification, Apple notarization and trusted Windows Authenticode before enabling stable. A skipped publisher or a successful software lab provides no publication approval.

## Italiano

Il [controllo finale r656](https://github.com/desalvo/multi-backup/actions/runs/53139903949/job/164579850295) ha respinto la distinta dei componenti prima della pubblicazione dello ZIP tecnico. La risoluzione di pycparser è passata da 3.12 a 3.13. Tutte le 16 wheel scaricate separatamente coincidono con le impronte di GitHub. La licenza BSD-3-Clause è invariata, con il file nella directory della nuova versione. Il controllo originario riproduce il rifiuto con il vecchio inventario e accetta quello corretto. Le 555 impronte Rust restano invariate.

Il raccoglitore verifica versioni e impronte prima di leggere le dichiarazioni e i testi delle licenze. Un archivio inatteso, mancante o modificato blocca la ricevuta. Conservare il doppio audit, il controllo finale e la revisione indipendente di ogni aggiornamento. Restano separati i rischi di compromissione del repository e del runner. La correzione locale richiede un nuovo ciclo sui sorgenti aggiornati.

Le due matrici Linux della r656 coincidono su 180 binari, con 568 ripristini e 1.704 rifiuti previsti per flusso. Il controllo Apple Silicon è passato al secondo tentativo. La CI di produzione era ancora in corso alla verifica.

Su r656 le operazioni isolate sono riuscite su Linux x86-64 e ARM64. Per architettura si contano 87 risultati positivi con moduli originali, 31 con modelli, 443 richieste respinte e 31 rifiuti degli ambienti simulati da parte dei moduli originali. I 236 identificativi delle osservazioni sono distinti.

Per la RC3 Early ho verificato la firma GPG delle impronte, i due ZIP dei cataloghi, la chiave e le firme dei cataloghi, le 180 firme Ed25519 dei manifesti, il tipo di ELF e il contenuto. Le 70 impronte dei moduli originali dei due laboratori r656 corrispondono. Su Debian 13 x86-64 ho installato, salvato, verificato, ripristinato e reinstallato i 90 pacchetti originali, con tre rifiuti per pacchetto. Per 35 moduli ho usato la nuova procedura con i binari RC3, per gli altri 55 la prova di recupero esistente. Per ARM64 ho verificato i file senza eseguirli. I risultati riguardano il recupero dei pacchetti RC3. La nuova revisione richiede prove proprie.

Con r657 entrambe le CI complete provano i 118 ruoli dopo il ripristino cifrato e la reinstallazione. Per architettura si usano 35 moduli originali e otto varianti isolate. Prima di accettare la matrice si verificano le impronte fornite dai job, le firme temporanee, la corrispondenza dei binari e i rifiuti per singolo ruolo. Per i tre rifiuti di estrazione si esigono codice 2 e uscita standard vuota. Interruzioni, scadenze, alterazioni dei file dopo il secondo tentativo o riuso degli archivi cifrati fanno fallire la prova. Le quattro scritture AFS e iCloud richiedono un rifiuto lato server e una prova positiva separata da CLI. Restano distinti i limiti dei servizi e i 31 casi positivi con modelli.

Usare i comandi e le procedure di riavvio indicati sopra. Alle otto impronte originarie aggiungere i due ZIP elencati per ciascuna CI, per un totale di dodici. Verificare singolarmente commit, tentativo e identificativo del flusso. Il rapporto contiene unicamente dati di prova e resta disponibile per 30 giorni. Un runner compromesso potrebbe firmare risultati alterati. Escludere segreti di produzione, dati personali, archivi e richieste dalle prove conservate. Ripetere le verifiche dopo ogni variazione rilevante.

Per la stabile mancano le tre attestazioni di produzione per ciascuno dei 90 fornitori, relative a recupero, pacchetti firmati e instradamento. Rimangono 166 ruoli operativi limitati e 118 in laboratorio. Al 1º gennaio PyPI offriva ancora Pillow 13.0.0. Controllare la disponibilità della correzione 13.1.0, entrambi i manifesti, le wheel e gli inventari. La deroga MB-58 scade il 6 gennaio alle 00:00 UTC ed esclude la stabile. Il flusso Rust rifiuta i tag di versione. Prima di abilitare la pubblicazione servono la verifica dei pacchetti firmati per produzione, la notarizzazione Apple e una firma Authenticode attendibile.
