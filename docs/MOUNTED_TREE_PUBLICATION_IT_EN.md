# Ripristino alberi su filesystem montati / Mounted tree recovery

## Italiano

Il percorso firmato `tree-restore-v1` conserva la modalità predefinita
`publication: "atomic-rename"`: pubblica un nuovo albero intero con
`RENAME_NOREPLACE`, oppure nega l'operazione.

Su NFS, GlusterFS e altri client senza tale primitiva, utilizzare
`publication: "auto"` o `publication: "reserved-directory-v1"` e
`exclusive_writer_attested: true`. L'attestazione deve corrispondere a
una share realmente isolata: directory radice del mount canonico di
proprietà del worker e senza permessi di gruppo/altri; ACL/server e
altre sessioni devono impedire a terzi di scrivere. Non è un sistema
di fencing contro un amministratore del server o un altro processo
con lo stesso UID/credenziali.

`auto` tenta la modalità atomica; soltanto EINVAL/EOPNOTSUPP/ENOSYS,
con staging ancora identico e destinazione assente, permette la
modalità alternativa. La collisione, l'errore I/O o la risposta
ambigua non permettono fallback. La modalità alternativa prenota il
nome con mkdir esclusivo, crea ciascun file con O_EXCL, sincronizza
e verifica i byte riletti prima della creazione atomica della directory
vuota `.multi-backup-complete`. Non utilizza rename ordinario
per pubblicare il nome finale.

La visibilità dell'albero **non è atomica** nella modalità alternativa.
Non utilizzare il risultato prima del marker e della ricevuta positiva.
Il marker non è una firma crittografica. Un errore o crash può lasciare
una destinazione parziale o di esito incerto; non viene cancellata,
ripresa o sovrascritta automaticamente. Ispezionare e scegliere un
nuovo nome per un nuovo tentativo. Una directory esistente, anche
vuota, non è mai riutilizzata. Il nome del marker è riservato alla
radice del ripristino. Nessuna garanzia di fedeltà ACL/xattr/UID/GID,
failover o protezione da un server compromesso.

## English

The signed `tree-restore-v1` default remains `publication: "atomic-rename"`:
whole-tree RENAME_NOREPLACE or refusal. On a client without it, request
`publication: "auto"` (native first) or `"reserved-directory-v1"` and
`exclusive_writer_attested: true`. This requires an owner-private pinned
mount root and an independently isolated server share/ACL. A hostile
same-UID process or server administrator is outside the trust model.

Only EINVAL/EOPNOTSUPP/ENOSYS with intact staging and absent final name
allow automatic selection of the reservation protocol. Exclusive mkdir,
O_EXCL file creation, fsync and independent byte readback precede the
atomic creation of an empty `.multi-backup-complete` directory. No
overwrite-capable final rename is used. Whole-tree visibility is **not
atomic** in reservation mode; require the marker and a successful
receipt before consumption. The marker is not a cryptographic signature.
Failures or crashes may retain incomplete/uncertain destinations; no
automatic cleanup, overwrite or resume. Inspect and choose a new name.
The marker name is reserved at the restored root. No full metadata,
failover, or compromised server guarantee.

## Limiti aggiuntivi / Additional boundaries

Il client deve supportare anche la sincronizzazione dei file e delle
directory; gli errori non sono ignorati. Una terminazione forzata può
lasciare staging in chiaro nella share privata: l'operatore deve
ispezionarlo e rimuoverlo in sicurezza, senza considerarlo un risultato
completo. Il processo di restore non può promettere il cleanup dopo
SIGKILL o perdita del server.

File and directory synchronization must also be supported; errors are
not ignored. A forced termination can leave plaintext staging within
the private share: inspect and securely remove it manually, never treat
it as a completed restore. Cleanup cannot be guaranteed after SIGKILL
or server loss.
