# r256 documentation review

The core-only dependency migration replaces chrono with time 0.3.55.
No user-facing command, archive layout, retention policy, date syntax, identity,
plugin version or compatibility claim changes. Wire formats are explicitly
regression-tested: archive/journal RFC3339 AutoSi +00:00 and six-digit Z,
compact microsecond names, AWS date/stamp, and Object Lock expiry comparisons
in UTC. The previous qualification of source and destination providers is unchanged.
The architecture manual's release security gate remains blocked pending server OIDC
chrono/RSA and desktop GUI dependencies. Do not mark the RC qualified.

## r258 server audit timestamp
Direct server chrono use is removed by reusing the r256 core UTC formatter. The audit timestamp wire representation is unchanged; no CLI, UI, auth flow, retention policy or provider readiness changes. OIDC's transitive chrono/RSA remain explicitly unresolved. No advisory is waived. The CI checks locked resolution, audit/auth/security tests and the remaining dependency tree.

## r260

Four cloud DAV roles are scoped READY after real r259 provider tests. Manual provider workflows identify the new limits. Linux-only PBS backup command has matching compile guard; no Windows/macOS PBS native capability claimed. The Kind fixture now provisions service-owned 0700 private directory and 0600 files, preserving the strict secret validator. No security waiver.


## r423 — signed virtual storage / storage virtuale firmato

EN: RBD, PBS and PVE signed execution is now module-local. Request JSON and bounded scope remain unchanged. Local recovery is staged privately and published with kernel no-replace semantics. Legacy static callers remain pending migration; actual Ceph/PBS four-role signed laboratory and PVE offline media tests must pass before any new readiness claim. HDFS r422 signed four-role acceptance is historical bounded evidence, not production release qualification.

IT: L'esecuzione firmata RBD, PBS e PVE è ora interna ai moduli. Il formato delle richieste JSON e il perimetro operativo restano invariati. Il recupero locale usa uno staging privato e pubblicazione atomica senza sovrascrittura. I chiamanti statici preesistenti restano da migrare; occorrono i collaudi reali Ceph/PBS nei quattro ruoli e il recupero PVE offline prima di ulteriori qualificazioni. Il collaudo HDFS r422 è un'evidenza limitata al laboratorio, non una certificazione di produzione.
