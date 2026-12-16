# RAM/FUSE first-read isolation — r546 candidate

## English

The r545 laboratory run 49819381591/job 153497278951 failed reproducibly: mount visible, correct read-only flags, reader reaches cross-segment read, no synthetic range dispatch, 180-second watchdog exits 124. Nested mount preservation worked. This narrows the observed failure to the first read path; it does not prove which call stalled.

Replace coordinator RAM proof using external findmnt path resolution with direct opened-directory mount ID, fstatfs magic, bounded /proc/self/mountinfo parsing and exact superblock noswap option. This avoids a mount-table utility potentially touching a busy single-thread FUSE filesystem during the callback. Require canonical owner-private directory, exact mount identity before/after, no active swap before/after, and explicit ramfs or tmpfs noswap. There is no fallback. The frontend duplicates its request/response descriptors with CLOEXEC before libfuse setup, so its binary pipe protocol is independent of stdio setup. Protocol MBR2 and the existing signed provider admission are unchanged. Test-only trace points distinguish frontend callback, request write, coordinator frame receipt, RAM proof, cache membership and response. No credential, object content or path is logged by these new traces. Existing bounded watchdog and cleanup refusal remain.

Tests cover exact mount ID, magic, noswap option and mismatched or duplicate mount IDs. New hosted laboratory must confirm or further localize the failure. No live provider qualification or RC promotion.

## Italiano

Il laboratorio r545 (run 49819381591/job 153497278951) ha riprodotto il blocco: mount visibile e protetto, primo accesso cross-segment, nessuna richiesta sintetica, timeout 180 secondi con codice 124. Il cleanup ha preservato il mount residuo. La causa esatta non è ancora dimostrata.

La verifica RAM del coordinatore usa direttamente il descrittore della directory, mount ID del kernel, fstatfs e mountinfo limitato, con opzione noswap del superblocco, invece di findmnt. Evita una possibile dipendenza circolare dalla risoluzione dei mount durante un callback FUSE single-thread. Rimangono obbligatori identità, permessi privati, filesystem RAM esplicito e assenza di swap prima/dopo. Il frontend duplica i descrittori del protocollo con CLOEXEC prima di libfuse. MBR2 invariato. La diagnostica di test distingue ingresso callback, invio frame, ricezione coordinatore, verifica RAM/cache e risposta; non registra contenuti o credenziali. Watchdog e cleanup conservativo invariati. Nuovi test unitari su mount ID, magic e noswap. La nuova CI deve confermare la correzione; nessuna promozione RC.
