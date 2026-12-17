# When to repeat provider checks · r575

## English

The r574 server route changed a source file pinned by every historical expansion record. Only four of the 23 push workflows on the development branch selected that path. The earlier evidence cannot be transferred to changed sources. A green check in one family cannot supply another family's receipt.

The updated filters cover the files required by each provider's historical scope and the common Rust sources, plus the gateway and the private age resolver. They include companion workflows where both are needed. The virtual storage workflow calls the existing signed module matrix. The retired FTPS helper stays excluded from the required source set. Existing job definitions, runners, credentials, permissions and test markers are unchanged. A shared file change can now start 23 suites, increasing CI consumption. Changes to a single provider use the relevant scopes and existing broader filters.

Run `python3 -m unittest discover -s tests -p test_expansion_shared_triggers.py -v` in a full checkout with PyYAML. The test checks the actual 53 proposals and 156 roles, the archived inputs, branch selection, self-triggers, read permissions and companion paths. Review any change to the expected inventory before accepting it. GitHub file limits, cancellation, runner failures or a missed trigger can still leave evidence missing.

Wait for the suites to finish before requesting a fresh read-only audit. Use the complete commit SHA in `.github/ci-requests/expansion-requalification.sha`. The audit must match source blobs, run, attempt, job and actual log markers. It cannot grant operational acceptance, change the backlog or authorize a release. Keep private logs out of the repository.

## Italiano

Il nuovo percorso del server nella r574 ha modificato un file da cui dipendono tutte le prove storiche dei provider di espansione. Solo quattro dei 23 workflow avviabili tramite push sul ramo di sviluppo includevano quel file. Le prove precedenti non valgono per i sorgenti cambiati. Ogni famiglia richiede le proprie verifiche.

I filtri aggiornati includono i file richiesti dal perimetro storico di ciascun provider, i sorgenti Rust comuni, il controllo di accesso del server e la selezione del programma age privato. Includono anche i workflow complementari quando servono entrambe le prove. Il workflow dello storage virtuale richiama la matrice esistente dei moduli firmati. Il vecchio programma FTPS ritirato resta escluso dai sorgenti richiesti. Restano invariati job, runner, credenziali, permessi e marcatori. Una modifica comune può ora avviare 23 suite, con maggior consumo di minuti CI. Le modifiche di un singolo provider seguono i relativi ambiti e gli eventuali filtri più ampi già presenti.

Eseguire `python3 -m unittest discover -s tests -p test_expansion_shared_triggers.py -v` in una copia completa con PyYAML. Il test esamina le 53 proposte e i 156 ruoli, gli input storici, il ramo, l’avvio per modifica dello stesso workflow, i permessi di lettura e i percorsi complementari. Verificare ogni variazione dell’inventario. I limiti dei filtri GitHub, le cancellazioni e i problemi dei runner possono ancora lasciare prove mancanti.

Attendere la fine delle suite prima di richiedere una nuova verifica in sola lettura. Inserire lo SHA completo in `.github/ci-requests/expansion-requalification.sha`. Occorre riscontrare i file dei sorgenti, l’esecuzione, il tentativo, il job e i marcatori effettivi nei log. La verifica lascia invariati il backlog, la qualifica operativa e le autorizzazioni al rilascio. Tenere i log riservati fuori dal repository.
