# Riconciliazione scheduler firmato / Signed scheduler reconciliation

## Italiano
Lo scheduler locale esegue solo richieste esplicitamente autorizzate,
con digest esatto del modulo e del file di richiesta. In caso di timeout,
crash o risposta incerta non ritenta automaticamente. Ispezionare il
journal con `multi-backup-signed-scheduler --inspect STATE`.
L'output contiene ID, revisione, tentativo e fase, non token o payload.

Dopo aver verificato separatamente l'esito sul provider, l'operatore
può registrare l'abbandono terminale del tentativo con:
`multi-backup-signed-scheduler --abandon STATE TASK REVISION ATTEMPT EVIDENCE_SHA256 ABANDON:TASK:REVISION:ATTEMPT`.
Il digest identifica l'evidenza conservata separatamente dall'operatore;
non costituisce una verifica automatica dell'evidenza. L'abbandono non
equivale a successo, non abilita dipendenze, non cancella la cronologia
e non ripete il task. Un nuovo task richiede nuova decisione e nuovo ID;
non riutilizzare destinazioni incerte. Non modificare o cancellare il
journal per forzare un retry. Non certifica HA o fencing distribuito.

## English
Use `multi-backup-signed-scheduler --inspect STATE` to inspect the local
journal without executing a provider. Following independent inspection,
`--abandon STATE TASK REVISION ATTEMPT EVIDENCE_SHA256 ABANDON:TASK:REVISION:ATTEMPT`
records a terminal administrative abandonment. The evidence digest is a
reference, not automatic evidence verification. It never grants success,
unblocks dependencies, erases history or retries an uncertain operation.
A new attempt requires a separately approved new task ID and safe target.
The local owner-private journal is not a distributed fencing mechanism.
