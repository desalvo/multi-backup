# Native Linux reviewed cloud catalog — r537 candidate

## English

After a successful signed discovery in the Linux Plugin page, the desktop retains the exact bounded catalog bytes and shows all already admitted metadata, with a folder selector, name/ID search, 100-item pages, object ID, provider version and size. Filtering and paging are purely local; they do not call a provider or authorize additional folders. Metadata is not an independent content digest. No file data is retrieved by this interface.

An explicit export writes the **entire unfiltered catalog**, exactly as returned by the coordinator (including its final newline). Select a new absolute canonical .json path in an existing owner-private directory (0700), review the SHA-256 and confirm the plaintext metadata export. The file is staged with 0600 permissions in the same descriptor-pinned directory, synced and published without overwrite, then read back against the exact byte count and SHA-256. Existing files and symlinks are refused. No shell is invoked. A final verification failure after publication is reported as uncertain, not as success; inspect the file locally. Protect the exported metadata, which may contain private names, account IDs and versions. The vault lock removes the in-memory catalog, filter, path and confirmation; explicitly exported files are not automatically deleted. No credential entry, scheduler authority, mount approval or content verification is added.

The displayed SHA-256 binds the exported metadata bytes for the existing prepare-tree and pin-tree coordinator commands; it is not an independent reference digest for file contents. GUI generation of these manifests and the independent reference mapping remain open. No live provider or new role qualification is claimed. Exact-head tests and real desktop/package acceptance are required.

## Italiano

Dopo la discovery firmata, il pannello Plugin Linux consente di filtrare localmente l'intero catalogo per cartella, nome o ID, con pagine da 100 elementi, identificativo, versione e dimensione. Non vengono effettuate nuove richieste al provider né autorizzate altre cartelle.

L'esportazione esplicita salva **l'intero catalogo non filtrato** esattamente come restituito dal coordinatore, inclusa la newline finale. Indicare un nuovo percorso assoluto canonico .json in una directory privata dell'utente (0700), verificare il digest visualizzato e confermare la scrittura dei metadata in chiaro. Pubblicazione senza sovrascrittura, permessi 0600, sincronizzazione e rilettura con SHA-256 e lunghezza esatti; file esistenti e link simbolici vengono rifiutati. Se la verifica successiva alla pubblicazione fallisce, l'esito è incerto e il file va controllato localmente. Il blocco del vault cancella catalogo, filtri, percorso e conferma dalla GUI, non elimina i file esportati esplicitamente.

Il digest del catalogo può essere usato nei comandi prepare-tree e pin-tree esistenti, ma non costituisce un hash indipendente dei contenuti remoti. Restano aperte la generazione dei manifest dalla GUI, la mappatura delle reference indipendenti e la qualificazione con account reali. Nessun nuovo permesso, bridge statico o avanzamento della qualificazione produttiva.
