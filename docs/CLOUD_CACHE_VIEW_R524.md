# Local cloud RAM cache FUSE view — r524 / 0.1.0

## English

The optional Linux candidate executable `multi-backup-cloud-cache-view` exposes an exact, pre-materialized set of files through an owner-only, read-only FUSE mount. It uses the system bindfs and fusermount3 helpers; provider data is acquired separately by the five signed r523 modules. There is no provider transport, credential access, static cloud bridge, automatic remote fetch, live directory synchronization or arbitrary path navigation in this executable. It is not a full remote cloud filesystem.

Prerequisites: trusted dedicated non-root Linux user, installed bindfs and fuse3, usable /dev/fuse, no active system swap, canonical owner-private ramfs or tmpfs with explicit noswap, private source parent and target parent, and distinct empty owner-private unmounted target. The cache and all files must already have been created and verified through the independent signed acquisition path. All participating acquisition profiles sharing the cache must use identical configured budgets. The local user is trusted not to modify or replace files/directories outside the application. This is not a sandbox against the same UID or a privileged administrator.

Create a private manifest outside source and target, with independently known hashes and sizes. Example:

```json
{"schema":1,"source":"/private/ram/cache","mountpoint":"/private/views/cloud","files":[{"name":"object.bin","bytes":42,"sha256":"<64 lowercase hex characters>"}]}
```

All names must be safe flat ASCII filenames; exact membership required, no extras, symlinks, hardlinks, nested folders or mount crossings. Each file must be nonempty and at most 8 MiB, owned by the operator with mode 0400. Aggregate manifest maximum: 512 MiB and 4096 files; default writer cache budget 64 MiB/128 files. Independently pin the manifest SHA-256 after reviewing it. Compile the binary from the exact approved source, then invoke:

```bash
multi-backup-cloud-cache-view mount /private/view.json MANIFEST_SHA256 300
```

The foreground process holds a shared lease on the source directory, verifies exact membership, size, SHA-256 and descriptor identity, starts bindfs using read-only/no-allow-other/nodev/nosuid/noexec and a unique filesystem name, verifies kernel mount identity/options, and monitors the mount, source identity and swap state. Duration 1–1800 seconds; SIGINT/SIGTERM requests early teardown. It uses normal bounded unmount only, never force/lazy unmount, and checks exact source again after teardown. If startup/teardown is uncertain or the process is forcibly killed, inspect the mount manually. Do not retry blindly or remove the cache while a view is active. The shared lease blocks participating cache writers, but not unrelated same-UID applications. No automatic eviction or plaintext copying to persistent storage is provided.

Disposable CI lab `scripts/ci/cloud-ram-fuse-lab.sh` exercises real tmpfs noswap, actual Box/iCloud shared RAM publication, budget limits, no-replace semantics, manifest pin and extra file rejection, actual native view mounting, exact checksum read, write/create/unlink/rename rejection, cache lease and normal unmount. An unavailable kernel feature or /dev/fuse is a failure, not a skipped success. Exact lab result and real provider account validation remain pending.

## Italiano

Il nuovo eseguibile candidato Linux monta in FUSE una vista locale in sola lettura dei file già acquisiti in RAM tramite i moduli firmati. Richiede bindfs/fuse3, utente dedicato non root, assenza di swap, directory RAM privata, manifest con dimensioni e SHA-256 indipendenti e digest del manifest. Non scarica file al volo e non espone credenziali o percorsi remoti arbitrari. Limiti: 8 MiB per file, massimo 512 MiB e 4096 file per manifest; cache di scrittura di default 64 MiB e 128 file. Il lock condiviso blocca gli altri writer cooperanti. Il mount dura al massimo 1800 secondi e può essere terminato con SIGINT/SIGTERM; lo smontaggio è normale, mai forzato o lazy. Verifica delle opzioni kernel e dei file prima e dopo il mount. L'operatore rimane responsabile della pulizia RAM, della sicurezza dell'utente locale e della riconciliazione se lo smontaggio fallisce. Il laboratorio effettivo è avviato tramite CI; non costituisce ancora una certificazione produttiva o un mount remoto live. Nessuna integrazione GUI o pacchetto di installazione del nuovo eseguibile ancora verificata.

System dependency reference: https://bindfs.org/docs/bindfs.1.html

## r525 update

The local fixed-manifest view now admits nonempty files up to 64 MiB, still with aggregate 512 MiB/4096-file bounds. The real laboratory includes a 12 MiB object checksum and a seek near its end. These are local seek tests, not remote HTTP Range support. The r524 laboratory run 48246650940 failed at silent preflight before Rust/FUSE execution; r525 names each failed prerequisite explicitly and prepares swap/FUSE only on a disposable GitHub-hosted VM. No swap or kernel module reconfiguration on self-hosted machines is performed by the script. Missing requirements still fail the test. The new lab result is pending.

Italiano: limite di 64 MiB per file nella vista locale. Test con checksum e accesso a offset di un file di 12 MiB. Il laboratorio r524 era fallito nei prerequisiti; ora la CI mostra la causa e prepara solamente la VM hosted temporanea. Nessun bypass o risultato verde simulato. Il nuovo collaudo non è ancora verificato.

## r527 update

The observed bindfs 1.14.7 mount reports the canonical RAM source path, not the requested custom fsname. The coordinator now pins the canonical source, current kernel owner UID and observed mount ID; it retains all read-only/private flags and only unmounts the observed owned matching mount. New local commands assemble and evict, see CLOUD_CACHE_ASSEMBLY_R527.md. The r526 lab passed RAM publication and view unit tests but failed mount identity; r527 actual acceptance pending.
