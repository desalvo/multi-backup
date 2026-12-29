# r642 · Apple Silicon checks / Prove su Apple Silicon

[Source r641](https://github.com/desalvo/multi-backup/commit/81146a2c78b6d764158298b98e6406501c8d3c89) · [Integrated vault](https://github.com/desalvo/multi-backup/actions/runs/52527156704/job/162515378892) · [Production vault](https://github.com/desalvo/multi-backup/actions/runs/52527156764/job/162514082937) · [Installer](https://github.com/desalvo/multi-backup/actions/runs/52527156704/job/162511642843) · [Module tests](https://github.com/desalvo/multi-backup/actions/runs/52527156764/job/162513538018)

## English

Both macOS 15 ARM vault jobs in r641 attempt 1 ended before runner assignment. Neither ran any steps. GitHub reported capacity limits. The integrated ARM installer and the production signed module tests succeeded on macOS 26. The four integrated installers and the separate Linux module lab passed. These partial results cannot qualify a build.

The vault matrix still requires all six native targets. The macOS 26 ARM runner tests the vault, registry, removable media and desktop in order. It checks Darwin, ARM64, the Rust host and checkout before the desktop test, then checks the checkout again before emitting a result. The production ARM DMG and agent jobs also use macOS 26. Intel stays on macOS 15. The minimum deployment target and existing execution deadlines remain unchanged. This run does not cover macOS 15 ARM specifically.

Both callers require a successful vault matrix. Only its desktop result bound to the same commit, run, attempt and platform removes a second request for a Mac. Without a match, the notification workflow runs its own Apple test. The Linux and Windows desktop tests always remain. The result is a scheduling hint within the reviewed workflow, never a signature or an authorization credential. Review the callers before trusting it. A modified caller or compromised runner could misrepresent an outcome. Keep workflow changes protected and check the native logs. No privileged tokens or new write permissions are needed.

Run `python3 -m unittest discover -s tests -p test_production_restart.py` to exercise the shell guards and scheduling rules. If a hosted machine is unavailable, inspect the assignment and [restart the affected workflow](QUALIFICATION_R641.md). Do not combine attempts. Require both complete workflows on the same commit and verify the original unsigned ZIP, receipts and inventories. [Trial limits](TECHNICAL_RC.md) remain in force.

## Italiano

Nel primo tentativo r641 GitHub ha interrotto entrambe le prove del vault su macOS 15 ARM per mancanza di macchine. Nessun passo è partito. Su macOS 26 ARM sono riusciti l’installer integrato e la prova dei moduli firmati della CI di produzione. Sono passati i quattro installer integrati e il laboratorio Linux separato. Gli esiti parziali non qualificano una build.

Il vault richiede ancora sei piattaforme native. Su macOS 26 ARM lo stesso runner verifica in sequenza il vault, il registro, il supporto rimovibile e il desktop. Prima della prova desktop controlla Darwin, ARM64, il compilatore Rust e il checkout. Dopo la prova verifica di nuovo i sorgenti prima di registrare l’esito. Anche i job ARM per DMG e agente usano macOS 26. Intel resta su macOS 15. Restano invariati versione minima e limiti di esecuzione. Il collaudo non copre specificamente macOS 15 ARM.

Entrambe le CI richiedono il successo dell’intera matrice del vault. Si evita la seconda richiesta di un Mac solo quando l’esito desktop corrisponde a commit, esecuzione, tentativo e piattaforma. Se il valore manca o non coincide, la verifica delle notifiche ripete il test sul Mac. Restano i test desktop Linux e Windows. Il dato vale solo per pianificare i job del flusso esaminato. Un chiamante alterato o un runner compromesso potrebbe falsarlo. Proteggere le modifiche ai workflow e verificare i log nativi. Nessuna nuova autorizzazione di scrittura. Il dato non certifica l’origine del pacchetto.

Per provare i controlli eseguire il comando indicato sopra. Se manca un runner, controllare le annotazioni e [riavviare il flusso interessato](QUALIFICATION_R641.md). Tenere separati i tentativi. Richiedere entrambe le CI complete sullo stesso commit e verificare lo ZIP originale non firmato con ricevute e inventari. Restano i [limiti del collaudo](TECHNICAL_RC.md).
