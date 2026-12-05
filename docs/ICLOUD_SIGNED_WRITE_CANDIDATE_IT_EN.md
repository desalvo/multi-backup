# iCloud signed write candidate (r410)

## Italiano
B-Out e R-Out sono implementati internamente, non ammessi dal broker.
Il profilo richiede access archive-write/restore-write, config e SHA256,
remote_parent (namespace ASCII dedicato), exclusive_writer_attested,
ram_stage (ramfs o tmpfs noswap) e journal persistente owner-private.
La richiesta include profile, archive, identity, bytes, sha256,
cipher_bytes, cipher_sha256, nonce di 32 byte generato da CSPRNG in hex
minuscolo e confirm NEW-ICLOUD:ACCESS:TARGET. B-Out pubblica
archive-NONCE.age; R-Out restored-NONCE.bin. Il registro conserva
il tentativo prima della scrittura; un esito incerto non si ritenta
automaticamente. Nessun delete, sync o rename esplicito, nessuna
scrittura in chiaro su staging disco. Due letture indipendenti.

La modalità immutable di rclone NON costituisce una primitiva
condizionale atomica del provider. Non usare un namespace con altri
writer o un journal volatile. L'isolamento è attestato, non verificato
dal provider; il journal locale non è fencing distribuito. Resta
necessario un collaudo con account iCloud isolato e una soluzione
dimostrabile per le collisioni fra client prima dell'ammissione.
Le chiavi/credenziali devono essere fornite e gestite separatamente.

## English
B-Out/R-Out internal candidates only, not broker-admitted. Require
role-specific exclusive namespace, pinned dedicated configuration,
non-swappable RAM staging, persistent private journal, authenticated
bounded age data, CSPRNG-generated 32-byte nonce and exact target
confirmation. Durable attempt claim precedes immutable rclone copy;
two independent reads verify length and digest. No automatic retry.
Rclone immutable is not provider-side conditional atomic create.
Operator-attested isolation and local journal are not distributed
fencing. Real isolated Apple account acceptance and a defensible
cross-client collision contract remain necessary before admission.
