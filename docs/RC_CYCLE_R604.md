# 0.1.0 unsigned candidate verification / Verifica della candidata non firmata

## English

On the named r423 development branch, a push with `[full-ci]` runs the integrated candidate workflow alongside the existing Production CI. The candidate invokes the existing exact-source gate with read-only permissions. It receives no publishing credentials. Do not mix artifacts between attempts or use the name of the historical r217 packaging recipe as a source version. Verify the commit in each installer receipt. A separate job verifies the four installer inventories even when an unrelated lab fails. These individual installers are for testing. Only the aggregate workflow may assemble a candidate after every mandatory lab and the complete dynamic migration check pass.

The retired direct POSIX dispatcher must refuse generic execution. Signed POSIX now has its own full and incremental roundtrip. The earlier OpenAFS cell fixture and adapter no longer match their historical hashes. The 37-entry native planning catalog therefore lists 28 bounded READY providers and 9 previews. All four AFS roles are Preview until an authenticated current-module cell test verifies full and incremental recovery into a new volume. The signed offline AFS check remains mandatory. This does not change the separate 90-provider migration inventory or the 156 expansion roles.

To verify a retained upload, stop the test process during a paced read. Require an unchanged ciphertext and request counter, no connection, and a released worker lease before resuming. On Windows, hold a validated handle that prevents sequence replacement. Verify failure, unchanged bytes and no leftover staged file before allowing a subsequent signed request. Keep both encrypted copies after comparison. This client test uses a local HTTPS peer. Windows interoperability with a live Unix server remains separate.

The release policy treats physical equipment as optional. No host power action is authorized. Publication still requires independent security reviews bound to the exact source, reviewed module evidence, artifact trust and separate owner authorization. MB-58 remains limited to the single reviewed unresolved finding on the named development branch until 6 January 2027 UTC at the latest.

## Italiano

Sul ramo di sviluppo r423 un push con `[full-ci]` avvia la verifica integrata e la Production CI. La verifica della candidata usa il controllo esistente sullo stesso commit, con permessi di lettura e senza credenziali di pubblicazione. Verificare il commit nelle ricevute dei quattro installer e non mescolare tentativi diversi. La sigla storica r217 identifica la procedura di confezionamento. Gli installer individuali servono al collaudo. Solo dopo tutte le prove obbligatorie e la qualifica completa dei plugin è possibile assemblare la candidata.

Il percorso POSIX diretto deve rifiutare l’esecuzione generica. Il modulo firmato deve superare il ciclo completo e incrementale. Il codice OpenAFS e la procedura della prova storica sono cambiati. Nel catalogo di pianificazione a 37 voci, 28 fornitori hanno una qualifica circoscritta e 9 sono in anteprima. I quattro ruoli AFS restano in anteprima fino alla prova autenticata del modulo attuale con recupero completo e incrementale in un nuovo volume. Il test offline firmato resta obbligatorio. Gli inventari separati dei 90 fornitori e dei 156 ruoli di espansione restano invariati.

Per verificare un caricamento sospeso interrompere il processo di prova durante la lettura rallentata. Prima della ripresa verificare che file e contatore siano invariati, che non vi siano connessioni e che il blocco sia stato rilasciato. Su Windows impedire la sostituzione del contatore con un file aperto, verificare il rifiuto e l’assenza di residui, poi riprovare la richiesta firmata. Conservare entrambe le copie cifrate. La prova client usa un servizio HTTPS locale. Rimane separata la verifica Windows con server Unix reale.

Le prove su hardware fisico sono facoltative. Nessuno spegnimento autorizzato. La pubblicazione richiede ancora revisioni indipendenti sul sorgente esatto, evidenze per i moduli, garanzie di integrità e autorizzazione separata. La deroga MB-58 riguarda il solo avviso già esaminato sul ramo di sviluppo indicato e scade al più tardi il 6 gennaio 2027 alle 00 UTC.

## r605 · Signed public GitHub source and cluster probes

The hosted runner uses a short-lived read-only installation token. It cannot provide the personal identity required for account backup or remote restore. For a public mirror, install and approve only the GitHub B-In role. Use a private profile with provider `github`, access `public-backup-read` and an absolute `config` path. The private configuration holds `repository`, numeric `repository_id`, numeric `owner_id` and a separate owner-only `token_file` for repository metadata. Use the typed request `github-public-backup-v1` with that profile, the exact repository and ID, an unused output path, an age identity file and its recipient. The hosted example is in [the public lab](../scripts/ci/github-real-repo-source-r207.sh). Never pass token contents in the request.

The adapter checks public visibility and both identities before and after the mirror. Git and LFS run anonymously and redirects are disabled for Git. Changes of visibility, repository substitution or existing output must fail without replacing data. An isolated provider test additionally checks ciphertext reuse in the same store. Personal backup and write privileges require their original distinct grants. This fixture does not establish private account access, remote restoration or a nonempty LFS history.

The Proxmox witness uses fixed statements and psql literal binding of a 32-digit hexadecimal value through standard input. Reject unknown statements and malformed identifiers before SSH. The VM preflight remains read-only. The Windows desktop expectation now enforces the same four OpenAFS Preview roles as the native catalog.

## r605 · Sorgente GitHub pubblica firmata e prove cluster

Il runner usa un token di installazione temporaneo in sola lettura. Per un mirror pubblico abilitare solo il ruolo GitHub B-In. Nel profilo privato indicare il provider `github`, il permesso `public-backup-read` e il percorso assoluto `config`. La configurazione protetta contiene `repository`, gli identificatori numerici `repository_id` e `owner_id` e il percorso separato `token_file` per i metadati. La richiesta `github-public-backup-v1` specifica profilo, repository e ID esatti, destinazione nuova, file di identità age e destinatario. Seguire [la prova pubblica](../scripts/ci/github-real-repo-source-r207.sh) senza inserire il token nella richiesta.

Prima e dopo il mirror si controllano la visibilità pubblica e le due identità. Git e LFS operano in forma anonima. La sostituzione del repository e la sovrascrittura devono essere rifiutate. Una prova separata verifica il riuso dello stesso archivio cifrato. Restano distinti i permessi personali e di scrittura. La prova non certifica account privati, ripristino remoto o contenuti LFS reali.

Il test Proxmox usa query fisse e un parametro esadecimale di 32 caratteri passato tramite lo standard input di psql. I valori errati vengono rifiutati prima di SSH. Il controllo preliminare resta in sola lettura. Il test desktop di Windows ora controlla che i quattro ruoli OpenAFS siano in anteprima.

## r606 · Cluster services, object storage and installer integrity

The disposable Kind lab installs the signed Kubernetes module. The reader can list Services in the source namespace. The restoring account can create in the destination and read back only the Service named `internal`. Refuse a wrong confirmation, swapped role, read-only principal, duplicate and denied namespace. Check the original UID after duplicate refusal. Neither PVC data nor workloads are part of this test.

CephFS acceptance first exercises a real RGW bucket. Build the signed S3 and anti-ransomware libraries and check all four libraries before allocating the cluster. The production MinIO lab uses the same host, modules and TLS dependencies. No lab receives publishing permissions.

The Windows portable ZIP travels beside the EXE with its own SHA-256. Reject an unpaired, altered or unexpected file. The four installed products remain DEB, two DMGs and EXE. The verified hash report is retained for 21 days as a separate test artifact. The report carries the source SHA and never authorizes release. Both ARM Mac installer modes use the same macOS 15 runner.

## r606 · Servizi cluster, storage a oggetti e integrità degli installer

Il laboratorio Kind installa il modulo Kubernetes firmato. L’account di lettura può elencare i Service nel namespace di origine. Quello di ripristino può creare nel namespace di destinazione e rileggere soltanto il Service `internal`. Il test rifiuta conferma errata, ruolo scambiato, account in sola lettura, duplicati e namespace vietato. Dopo il rifiuto del duplicato controlla che lo UID resti invariato. La prova esclude dati dei PVC e avvio dei carichi.

Il test CephFS verifica prima un bucket RGW reale. Compila i moduli S3 e antiransomware e controlla la presenza delle quattro librerie prima di creare il cluster. Il test MinIO usa gli stessi moduli e prerequisiti TLS. I laboratori non hanno permessi di pubblicazione.

Lo ZIP portabile Windows accompagna l’EXE con un proprio SHA-256. File mancanti nella coppia, alterati o estranei causano il rifiuto. I quattro installer restano il DEB, i due DMG e l’EXE. Il rapporto degli hash, conservato per 21 giorni, identifica il commit e non autorizza il rilascio. Entrambe le prove Mac ARM usano macOS 15.

## r607 · Module installation / Installazione dei moduli

The GitHub and Kubernetes labs sign the locked release libraries. Check that the library exists and fits the existing 16 MiB broker limit before installation. Debugging symbols depend on the build environment. The local debug build omitted them, while the hosted build retained them. Never raise the broker limit to accommodate the test. The CLI and host still run their debug checks.

I laboratori GitHub e Kubernetes firmano le librerie compilate in modalità release con dipendenze bloccate. Prima dell’installazione verificano esistenza e dimensione rispetto al limite di 16 MiB del broker. La configurazione locale ometteva i simboli di debug che il runner includeva. Il limite del broker resta invariato. La CLI e il processo che ospita i moduli mantengono le verifiche di debug.

Local Linux check / Verifica locale Linux · 448 Python tests passed. Signed GitHub (2,187,904 bytes) and Kubernetes (6,029,072 bytes) release fixtures installed and refused incorrect profiles. Le prove locali escludono la rete. Le prove di recupero con servizi reali richiedono i risultati dei runner.
