# Native Linux signed cloud discovery preview — candidate r536

## English

The Linux Plugin panel now accepts an independently prepared owner-private discovery JSON plan and its exact SHA-256. Unlock the vault, enter the absolute canonical path and independent digest, select **Verifica piano discovery**, review provider, number of pre-authorized folders and maximum duration, then explicitly authorize metadata-only access before **Avvia discovery**.

The desktop verifies the packaged coordinator and plugin host and the exact plan again before launching the fixed `discover MANIFEST SHA256` command, with no shell or ambient credentials. The existing r532 coordinator remains responsible for complete profile, module signature, config, account, linked folder and independently reconstructed pagination snapshot validation. The UI validates the returned scope and metadata-only flags, displays counts and a bounded preview of the first 100 names; at most 1 MiB plus newline of output is accepted. No raw stderr or provider credentials are shown. Cancellation requests SIGTERM only for the owned coordinator; no forced unmount or arbitrary process termination. Locking the vault clears pending previews, input and displayed discovery results. There is no implicit mount, scheduler authorization, catalog persistence, new provider support or content hash generation.

This is a candidate preview, not a fully interactive explorer. Export of the exact reviewed catalog, `prepare-tree` and `pin-tree` GUI integration, independently supplied reference digests, and remote account acceptance remain open. No qualification status is promoted. The r535 Linux desktop mount path remains separate. Unit regression tests cover receipt scope, packaged host and lock invalidation; exact-head CI is required before acceptance.

## Italiano

Il pannello Plugin Linux accetta un piano discovery JSON privato, già predisposto e vincolato a SHA-256 indipendente. Sbloccare il vault, indicare percorso assoluto canonico e digest, premere **Verifica piano discovery**, controllare provider, numero di cartelle preautorizzate e durata massima, quindi autorizzare esplicitamente la sola lettura dei metadata prima di **Avvia discovery**.

Il coordinatore firmato già esistente effettua la discovery con il contratto r532, verificando profili, configurazioni, moduli, account, cartelle e snapshot paginati. La GUI verifica nuovamente piano e pacchetto, mostra conteggi e anteprima limitata ai primi 100 nomi, senza mostrare log grezzi o credenziali. Il blocco del vault invalida anteprime e risultati; annullamento e chiusura richiedono l'arresto normale del solo processo coordinatore avviato. Nessun mount, scrittura remota, nuovo permesso scheduler o hash del contenuto implicito.

Restano da implementare il salvataggio esplicito del catalogo, la generazione dei manifest tramite `prepare-tree` e `pin-tree` in GUI, la navigazione interattiva estesa e il collaudo con account reali. Nessun avanzamento della qualificazione produttiva viene dichiarato. I test unitari aggiunti devono passare nella CI del commit esatto.
