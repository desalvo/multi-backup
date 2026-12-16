# RAM/FUSE RC blocker — r545 candidate

## English

The r542 hosted lab (run 49685036973, job 153044043689) passed dependency installation, disposable no-swap preparation, earlier RAM tests and native Debian payload staging with all three SHA-256 checks. The first genuine lazy single-file FUSE test printed "running 1 test" at 00:39:28 UTC on 16 December 2026 and produced no further test output before cancellation at 01:32:04 UTC (about 52m36s). This is an observed stalled test, not a proven root cause or qualified mount.

The coordinator now closes its response and request pipes before normal verified unmount; an in-flight frontend callback can receive EOF instead of waiting for a response while unmount waits. Identity checking and normal non-forced teardown remain mandatory. The isolated ignored fixture emits phase and synthetic request diagnostics and bounds the wait for its kernel reader after coordinator teardown; on a stuck reader it exits nonzero rather than traversing a potentially mounted temporary tree. The shell runs each late ignored case under a separate 180-second watchdog with a 10-second kill grace, and the complete disposable lab under a 35-minute watchdog. Any timeout fails; no retry or skip. The temporary authority is placed under the disposable fixture workspace; cleanup checks kernel mountinfo for nested mounts and preserves uncertain fixtures instead of recursively walking them. The Production Gate checker requires these safeguards and still requires the real lab success.

The new run must establish whether the teardown change resolves the stall. Synthetic dispatch does not qualify a real cloud provider. No live credentials or provider-side actions are introduced. No RC promotion until the existing gate and acceptance requirements are met.

## Italiano

Il laboratorio hosted r542 (run 49685036973, job 153044043689) ha superato preparazione senza swap, dipendenze, precedenti prove RAM e staging del pacchetto Debian con verifica dei tre digest. Il primo test FUSE lazy si è bloccato dopo "running 1 test" alle 00:39:28 UTC del 16 dicembre 2026; annullato alle 01:32:04 UTC, circa 52m36s dopo. Il blocco è documentato, la causa precisa non ancora dimostrata.

Il coordinatore chiude prima i canali di risposta e richiesta, poi procede allo smontaggio normale verificato. Il callback in attesa può ricevere EOF. Identità e protezioni del mount rimangono obbligatorie. La fixture isolata stampa diagnostica di fase e delle richieste sintetiche, limita l'attesa del reader dopo lo smontaggio e fallisce se il reader non termina. Watchdog separati di 180 secondi con 10 secondi di grace per le prove finali ignorate, e watchdog complessivo di 35 minuti. Nessun timeout viene considerato successo. Cleanup conservativo: se mountinfo mostra mount annidati residui, non attraversare né rimuovere ricorsivamente la fixture. Il Production Gate impone le protezioni e continua a richiedere successo del laboratorio reale.

La CI deve ancora confermare la correzione. Dispatch sintetico non equivale a qualificazione live dei provider. Nessuna promozione RC.
