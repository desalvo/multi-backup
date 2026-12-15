# Native Linux guided pin-tree plan builder — r539 candidate

## English

After signed discovery, select up to 32 nonempty files in the local catalog. Selection persists across local filters and pages. Export the exact catalog first; the builder fills the catalog path on successful export. Enter the existing approved module directory, policy, private mountpoint, session and segment timeouts, and hashing segment size (1–8 MiB). For each selected object enter a valid relative mount path, separately pinned owner-private RAM profile, dedicated cache path, independent reference file and independently established whole-file SHA-256. The source provider, account, drive, object ID, version, length, parent and module digest are inherited from the reviewed catalog, not editable fields.

The builder checks bounded selection and segment counts, path collisions and cache/authority separation, exact catalog and RAM profile digests, profile provider/access/cache and reference metadata. It does not read reference contents, create a profile, install modules, create directories or download cloud files. Reference independence is an operator assertion; the existing pin-tree coordinator must subsequently verify the whole digest and enforce no swap. The preview is generated in memory, with SHA-256; explicit private no-clobber export fills the existing pin-tree panel without running it. A separate plan verification, hashing confirmation, final manifest export, mount review and mount confirmation remain necessary. Editing the builder invalidates its preview. Vault lock or replacement of the discovery clears selections and builder state, but not exported files. Metadata and plan paths are plaintext owner-private files.

No new authority, provider route, scheduler grant, static bridge or production qualification. Exact-head CI and live GUI/provider acceptance are required.

## Italiano

Dopo la discovery firmata, selezionare fino a 32 file non vuoti dal catalogo, anche su pagine e filtri diversi. Esportare il catalogo esatto: il percorso viene inserito nel generatore. Indicare directory dei moduli approvati, policy, mountpoint privato, timeout e segmenti da 1–8 MiB. Per ogni file fornire nome relativo, profilo RAM privato e relativo digest indipendente, cache dedicata, reference indipendente e SHA-256 completo stabilito separatamente. Provider, account, drive, cartella, ID, versione, dimensione e digest del modulo sono ereditati dal catalogo verificato.

Il generatore verifica i limiti, le collisioni, la separazione dei percorsi, i digest di catalogo e profili, il ruolo RAM e i metadati della reference. Non legge il contenuto della reference, non crea directory o profili e non scarica file remoti. Il coordinatore pin-tree verifica poi contenuti, digest completo e assenza di swap. L'anteprima in memoria deve essere esportata esplicitamente in un nuovo JSON privato; il pannello pin-tree viene compilato senza avvio automatico. Verifica, hashing, esportazione del manifest e autorizzazione mount rimangono separati. Modifiche, cambio catalogo e blocco vault invalidano lo stato pertinente; i file esportati restano.

Nessun bridge statico, nuova autorità o qualificazione produttiva. Test CI sul commit esatto e collaudo reale ancora necessari.
