# SSH/SFTP signed-only module (r419)

## Italiano
I vecchi comandi ssh-backup, ssh-output-backup, ssh-output-restore e
ssh-source-restore ora terminano senza esecuzione. Provisionare e
approvare esplicitamente il modulo firmato ssh. I profili SSH mantengono
host key fissata, chiave privata, endpoint e percorso esatto; il
modulo B-In accetta limits (ExecutionLimits), B-Out/R-In/R-Out rate
opzionale che può soltanto ridurre il limite del profilo.
R-In pubblica una directory nuova tramite renameat2 RENAME_NOREPLACE,
dopo verifica e staging privato; nessun fallback con rename ordinario.
I payload di esempio sono in scripts/ci/signed-ssh-task.sh, esclusivamente
per fixture disposable. La directory remota deve essere dedicata e non
scrivibile da writer ostili dello stesso account. R-Out conserva il
lettore autenticato a due passaggi e il lease GC, con apertura SFTP EXCL.
Il modulo mail include direttamente i sorgenti del trasporto, non usa
più i servizi statici SSH; l'import nativo resta nel perimetro del provider.
Le vecchie voci di catalogo sono solo alias di ammissione.

## English
All four old SSH CLI entrypoints terminate without execution. Provision
and approve the signed ssh module explicitly. B-In accepts explicit
ExecutionLimits; optional rate for other roles can only tighten profile
bandwidth. R-In stages privately and publishes through Linux
RENAME_NOREPLACE, never ordinary rename fallback. R-Out keeps two-pass
authenticated streaming, GC lease and exclusive SFTP OPEN. The mail
module compiles the shared transport source itself. Dedicated remote
directory and no hostile same-account writers remain required.
Historical admission alias is nonoperational.
