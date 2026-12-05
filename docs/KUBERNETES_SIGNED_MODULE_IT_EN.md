# Kubernetes signed-only resource module (r412)

## Italiano
I vecchi comandi cluster-resource-backup e cluster-restore-services
non eseguono più operazioni. Usare il modulo firmato kubernetes con
profilo owner-only {provider:"kubernetes",access:"backup-read" oppure
"restore-write",config:"/percorso/privato/config.json"}.
B-In conserva l'allowlist originale di manifest namespaced e supporta
paginazione e TLS con CA attendibile. Non legge la risorsa Secret;
i manifest possono comunque contenere dati sensibili inline, perciò
si archiviano cifrati. R-Out ricrea esclusivamente Service ClusterIP
interni, in un namespace differente e con conferma NEW-SERVICES:SOURCE:DEST.
Non ricrea workload o dati PVC/VM, non modifica servizi esistenti.
Usare due token RBAC separati: list per le risorse autorizzate in lettura,
create/get services per il ripristino. La lettura completa del bundle
autenticato precede qualsiasi scrittura remota; dalla r417 il lettore
mantiene anche il lease di lettura/GC del core durante la preparazione.
Il laboratorio Kind usa CRD di fixture, non controller OKD/KubeVirt.

## English
The former static commands now terminate without execution. Use the
approved signed kubernetes module with owner-private role profile and
separate least-privilege tokens. B-In preserves the namespaced
allowlist, encrypted paginated manifests and verified TLS; Secret API
is excluded but inline manifest data can still be sensitive.
R-Out only creates sanitized internal ClusterIP Services in another
namespace, exact confirmation, dry-run and independent GET, no overwrite.
Complete authenticated bundle validation precedes remote writes;
r417 also holds the generic store read/GC lease during preparation.
Kind fixture CRDs do not qualify actual OKD/KubeVirt controllers.
