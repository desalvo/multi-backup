# Isolated provider writer journal — r522 / 0.1.0

## English

AFS and iCloud candidate writes remain local-only. A signed ABI role, an isolated-write policy capability and a successfully tested local journal do not prove cross-client atomicity, distributed fencing, or production readiness.

Before any provider mutation the common journal now takes an exclusive, nonblocking flock on its already pinned local persistent directory descriptor. It retains that lease for the writer lifetime. Other processes sharing the same journal are refused promptly, even if they target different objects. It validates all existing record pairs, bounded to 32,768 members, while holding the lease. A partial, missing, malformed, tampered, orphaned or unexpected record fences the entire journal; no new write or automatic retry is authorized. Directory replacement also fails closed. The existing per-target create-only claim and independently verified completion remain necessary.

Use exactly one owner-private journal per exclusive provider namespace on local ext4, XFS or Btrfs. Do not copy, clear, rotate, or substitute a journal to circumvent fencing. A second journal on another host does not share the lease. No remote lock or distributed fencing is implied. Each writer retains all existing provider-specific isolation, pinned profile, identity, encrypted input and independent readback requirements.

Inspection (Linux, as the same dedicated owner; no network or modification):

```bash
python3 scripts/ci/inspect-provider-write-journal.py /absolute/private/journal
```

Exit 0: internally consistent record pairs only. Exit 2: unresolved, malformed, orphaned or unexpected records. Exit 3: inspection unavailable (including active writer, unsafe path or unavailable lock). Output contains opaque journal keys, issue categories and counts, not credentials, object names or file content. It does NOT prove that a remote object exists, is intact or is safe to retry. An authorized operator must independently verify provider object identity and content, preserve the original journal and reconcile the uncertain state under the site's incident procedure. No automatic journal repair or reset is provided.

In the web administrator task inventory the four local-only candidate write roles are explicitly marked non-runnable; the request is denied before a service journal claim. Pinned/scheduled/cluster routes remain blocked. Genuine isolated multi-client OpenAFS and Apple account field acceptance with independent readback and collision/failure tests, followed by exact-source integrated qualification, are still required.

## Italiano

Le scritture candidate AFS e iCloud restano esclusivamente locali. Il journal persistente acquisisce un lock esclusivo non bloccante sul descrittore della directory e verifica le coppie di record esistenti prima di ogni scrittura. Un tentativo incompleto, un record alterato, un completamento orfano o una voce sconosciuta bloccano anche nuovi target nello stesso journal. Il lock viene rilasciato all'uscita dal processo; i record restano persistenti. Il journal va condiviso fra i writer della stessa namespace esclusiva e non sostituito per aggirare il blocco; non garantisce fencing tra host differenti o atomicità del provider.

Il comando di ispezione sopra è in sola lettura: codice 0 indica consistenza dei record, 2 anomalie, 3 ispezione non disponibile. Non verifica lo stato remoto e non autorizza un retry. Conservare il journal originale e verificare separatamente identità e contenuto del target remoto prima della riconciliazione secondo le procedure del sito. La GUI indica i quattro ruoli come non eseguibili via web; nessuna promozione allo scheduler o alla produzione.

Self-test: `python3 scripts/ci/inspect-provider-write-journal.py --self-test`. Rust regression tests cover concurrent lease refusal/release, uncertain attempts, corrupt completion records and orphan/unknown entries. Exact r522 CI and real provider field tests are pending.
