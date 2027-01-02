# Apple Developer ID · Multi Backup r667

[GitHub Actions](https://github.com/desalvo/multi-backup/actions/workflows/apple-signing.yml) · [Environments](https://github.com/desalvo/multi-backup/settings/environments) · [Actions variables](https://github.com/desalvo/multi-backup/settings/variables/actions) · [Apple certificates](https://developer.apple.com/account/resources/certificates/list) · [Team](https://developer.apple.com/account) · [App Store Connect](https://appstoreconnect.apple.com/access/integrations/api)

## Italiano · Procedura da iPhone

Usa Safari, se necessario nella versione desktop. Usa solo il repository `desalvo/multi-backup` e la voce **Apple Developer ID** di GitHub Actions. La prima esecuzione registra l’ambiente vuoto. Nessuna chiave viene generata al push. GitHub può creare automaticamente un ambiente vuoto, mentre il proprietario deve configurare le protezioni prima di aggiungere credenziali.

### Se hai già importato i certificati

Con `MB_APPLE_IDENTITIES` presente, passa al punto 4. Dopo un nuovo push con CI completa usa l’esecuzione del nuovo commit. Se entrambe le pipeline hanno avuto successo al primo tentativo, copia il valore `sign-ID-2` dal riepilogo di **instructions** per il secondo tentativo. Mantieni i segreti della notarizzazione e il Team ID. Non ripetere la generazione delle chiavi. In caso di errore controlla le righe di codice indicate sul commit eseguito. Non attivare i log di debug. Se la firma si interrompe durante l’invio ad Apple, controlla prima lo stato delle richieste già inviate.

### Controllo di Gatekeeper

Sulla r663 la notarizzazione dell’app e la convalida del ticket sono riuscite su Intel e Apple Silicon. Il controllo successivo con `spctl` si è fermato sulla riga 290. Mancano le ricevute finali. I log non identificano il motivo. Conservare le identità già importate e usare solo il nuovo commit verificato.

La r667 usa la build 667, prepara i file pubblici con i permessi previsti e ripristina la ricerca dei portachiavi del runner durante le verifiche. La CI monta in sola lettura un’immagine di prova senza credenziali Apple. Nel tentativo autorizzato, verificare nel log i risultati per `app`, `dmg`, `mounted-app` e `pkg`. Le applicazioni devono anche superare `syspolicy_check distribution`. Per ogni architettura controllare la ricevuta con i quattro passaggi, le tre notarizzazioni e le impronte del DMG e del PKG.

Se il processo si arresta, annotare solo il passaggio, il codice e la categoria riportati. Verificare catena e ticket se appare `signature` o `ticket`. Per `policy-disabled` o `policy-override` occorre un runner con criteri di sistema attivi e senza eccezioni locali. Non disabilitare Gatekeeper, non modificare gli attributi di quarantena e non distribuire risultati parziali.

### 1 · Proteggi l’ambiente

1. Apri **Settings → Environments → apple-signing**. Seleziona **Required reviewers** e aggiungi solo `desalvo`. Per un titolare unico lascia disattivata l’opzione **Prevent self-review**. Disattiva **Allow administrators to bypass configured protection rules**. Salva.
2. In **Deployment branches and tags** scegli **Selected branches and tags**. Aggiungi un’unica regola di tipo **Branch** con il nome esatto `feature/r423-independent-virtual-storage`. Nessun tag o carattere jolly. Verifica di nuovo le due sezioni dopo il salvataggio.
3. Il ramo di sviluppo è usato anche da altri workflow. Controlla che l’accesso in scrittura resti limitato. Riesamina workflow e script a ogni modifica. Approva solo l’operazione attesa sul commit verificato nella scheda della singola esecuzione. Rifiuta qualunque altra richiesta per questo ambiente.
4. Genera un [token GitHub temporaneo](https://github.com/settings/personal-access-tokens/new?name=Multi-Backup-Apple-setup&target_name=desalvo&expires_in=1&environments=write). Controlla **Only select repositories → multi-backup** e **Environments → Read and write**. Lascia solo il permesso di lettura metadati obbligatorio oltre a questo. Nessun permesso amministrativo. Il token può gestire i segreti di tutti gli ambienti del solo repository selezionato. Limita la validità a un giorno. Salvalo come **Environment secret** `APPLE_SETUP_TOKEN` dentro `apple-signing`.
5. Verifica che i nomi sotto non siano già usati a livello repository o organizzazione. Non inserire mai file privati, token o password in issue, codice, chat, input del workflow o variabili in chiaro.

### 2 · Ottieni le due richieste

Apri l’esecuzione di **Apple Developer ID** relativa all’attuale commit di sviluppo con `[full-ci]`. Prendi l’ID numerico dopo `/actions/runs/` nell’indirizzo. Gli esempi sotto usano l’ID fittizio `12345`. Il suffisso deve sempre corrispondere al **prossimo tentativo**. Il primo tentativo è il push. Cambia la variabile prima di ogni tentativo, anche dopo un errore.

| Fase | Variabile di repository `APPLE_REQUEST` per l’esempio | Risultato |
|---|---|---|
| Prima generazione | `csr-12345-2` | Due chiavi custodite da GitHub e due richieste pubbliche |
| Recupero facoltativo | `recover-12345-3` | Stesse richieste, solo se esiste ancora la coppia in attesa |
| Importazione senza tentativi intermedi | `import-12345-3` | Verifica dei due certificati e creazione delle identità |
| Firma dopo l’importazione | `sign-12345-4` | Candidati notarizzati per i due processori |

1. Crea **Settings → Secrets and variables → Actions → Variables → New repository variable** con nome `APPLE_REQUEST` e valore `csr-ID-2` sostituendo ID. Nessun dato sensibile. Il riepilogo della prima esecuzione riporta il valore.
2. Nell’esecuzione scelta premi **Re-run all jobs** senza log di debug. Il controllo iniziale verifica ambiente, revisore, attore, ramo corrente e richiesta. Controlla il commit e usa **Review deployments → apple-signing → Approve and deploy**. Questa approvazione consente al job di accedere ai segreti. Non distribuisce software su un server.
3. Scarica `apple-csr-2` e apri lo ZIP in File. Le richieste sono pubbliche. Verifica i nomi e le impronte del job. In caso di perdita usa `recover` con il numero di tentativo aggiornato. Non sovrascrivere `MB_APPLE_PENDING`.
4. Come titolare dell’account apri **Certificates → +** sul portale Apple. Seleziona **Developer ID Application** e carica `Application.certSigningRequest`. Salva il file .cer in File. Ripeti con **Developer ID Installer** e `Installer.certSigningRequest`. Tieni distinti i due file. Non installare profili su iPhone. Se Safari propone di aprire il certificato, usa il download del file collegato.

### 3 · Importa le identità

1. In Comandi Rapidi crea una sequenza locale con **Seleziona file → Codifica Base64 → Copia negli appunti**. Codifica i byte del file, senza interruzioni di riga. Evita convertitori web. Pulisci gli appunti dopo ogni trasferimento. Per file privati usa appunti solo locali e disabilita la condivisione degli appunti tra dispositivi.
2. Dentro `apple-signing` aggiungi i due **Environment secrets** `APPLE_APPLICATION_CER` e `APPLE_INSTALLER_CER` usando i rispettivi file .cer in Base64. Aggiungi **Environment variable** `APPLE_TEAM_ID` con il Team ID di dieci caratteri dell’account Apple Developer.
3. Modifica la variabile di repository `APPLE_REQUEST` in `import-ID-3` o usa il tentativo corretto. Ripeti **Re-run all jobs** e l’approvazione. I controlli richiedono corrispondenza tra chiavi e certificati, emittente, ruolo, Team ID, validità e fiducia del sistema.
4. Controlla il successo, le due impronte e la presenza di `MB_APPLE_IDENTITIES`. Questo segreto contiene i due PKCS#12 con password casuali. Il job elimina `MB_APPLE_PENDING` dopo aver verificato la scrittura. Se entrambi restano presenti a causa di un’interruzione, verifica l’esito e rimuovi il residuo solo dopo la verifica delle nuove identità. Il flusso rifiuta la sovrascrittura.
5. Revoca subito il token su GitHub e rimuovi `APPLE_SETUP_TOKEN` e i due segreti .cer. Se il token scade prima dell’importazione, sostituisci solo il token. Il recupero dei CSR usa le chiavi già salvate. GitHub non consente di rileggere i segreti dalla pagina web. La perdita delle identità può richiedere nuovi certificati.

### 4 · Firma e notarizzazione

1. In App Store Connect apri **Users and Access → Integrations → App Store Connect API → Team Keys**. Se necessario il titolare richiede l’accesso alle API. Crea una chiave dedicata alla notarizzazione con il ruolo minimo idoneo. Conserva al sicuro il .p8, scaricabile una sola volta. Dentro `apple-signing` imposta i tre segreti `APPLE_NOTARY_API_KEY_BASE64` (file .p8 codificato localmente), `APPLE_NOTARY_API_KEY_ID` e `APPLE_NOTARY_API_ISSUER_ID`. L’Issuer ID è l’UUID del team API e differisce dal Team ID.
2. Scegli un commit corrente con una singola Production CI e una singola verifica integrata riuscite al primo tentativo sullo stesso sorgente. Controlla autore e codice. Gli input di CI scadono dopo 14 giorni e GitHub limita i nuovi tentativi a 30 giorni. Se scaduti serve un nuovo push autorizzato con `[full-ci]`. Le identità restano valide per il nuovo sorgente.
3. Imposta `sign-ID-4` adattando il tentativo, ripeti l’avvio e approva i job attesi. Solo questa operazione invia i pacchetti e i metadati ad Apple. I due job lavorano su Intel e Apple Silicon. Ciascuno firma i programmi interni, l’app, il DMG, il binario dell’agente e il PKG. Richiede tre accettazioni Apple, applica e convalida i ticket e verifica Gatekeeper. Controlla entrambe le ricevute. Scarta eventuali risultati parziali.
4. Cancella `APPLE_REQUEST`. I candidati firmati restano per tre giorni negli artifact di Actions, accessibili agli utenti autorizzati a leggere gli artifact del repository pubblico. Non vengono creati tag o release. Usa il risultato solo per il collaudo autorizzato. La qualifica stabile resta distinta.

## English · Operator checklist

With existing `MB_APPLE_IDENTITIES`, skip creation and import. Retain the Team ID and notarization secrets. On the new commit wait for both full runs to pass at the first attempt. Copy `sign-ID-2` from **instructions** to request signing on the first re-run. Check source locations against the exact run commit on failure. Keep debugging off and check any previous Apple submissions before retrying.

1. In Safari use the desktop view as necessary. A push marked `[apple-init]` registers the empty environment. Require only `desalvo` to review `apple-signing`, allow the sole maintainer to review their own operation, turn off administrator bypass, and allow exactly one selected branch `feature/r423-independent-virtual-storage`. Review the source and reject unexpected deployments. Reserve all credential names for this environment.
2. Create a one-day fine-grained token restricted to this repository with **Environments read and write** plus mandatory metadata read. It can write secrets across environments in this repository. Store it as `APPLE_SETUP_TOKEN` in this environment only. Never send credentials in issues, logs, chat or workflow inputs.
3. Use the **Apple Developer ID** run from the latest full development push. Set the repository variable `APPLE_REQUEST` to `operation-runID-nextAttempt`, for example `csr-12345-2`. Select **Re-run all jobs** with debugging off and approve only the verified commit. Each attempt needs a new request. No default branch change is required. Download the two public CSRs. Use `recover` to regenerate the same public requests if the pending pair exists.
4. As Apple Account Holder submit each CSR in Certificates for the matching Developer ID Application or Installer. Save both .cer files. In Shortcuts use **Select File → Base64 Encode → Copy to Clipboard** locally without line breaks. Avoid third-party converters and clipboard sharing. Set environment secrets `APPLE_APPLICATION_CER`, `APPLE_INSTALLER_CER` and environment variable `APPLE_TEAM_ID`. Use `import` with the next attempt and review both certificate fingerprints. Verify `MB_APPLE_IDENTITIES` exists and `MB_APPLE_PENDING` has been removed. Revoke the writer and delete the setup token and temporary certificate secrets. The private pair cannot be retrieved from the UI.
5. Add a dedicated App Store Connect team key as `APPLE_NOTARY_API_KEY_BASE64`, `APPLE_NOTARY_API_KEY_ID` and `APPLE_NOTARY_API_ISSUER_ID` environment secrets. Keep a secure backup of the one-time .p8 download. The `sign` operation requires one successful first-attempt full Production CI run and integrated run for the same current source. Approve both architecture jobs only if submission to Apple and three-day Actions retention of the candidates in this public repository are intended. Check both receipts. Remove `APPLE_REQUEST`. Re-runs expire after 30 days and build inputs after 14 days.
6. Stop on any failure. Freeze environment access, cancel jobs and revoke affected Apple credentials and the writer after suspected exposure. Preserve audit data. Rotation requires deliberate removal of obsolete identities after review, then fresh keys and certificates. No automatic regeneration, distribution or release authorization.

## Trust boundaries / Confini

The CI jobs prepare a separate native Preview input. Their disposable tests include PKCS#12 and Keychain import, code signing without Apple credentials, a tamper check, package expansion and comparison. The app retains the Rust Preview identity. The inert lab-only Pillow wheel is excluded from both signing inputs. Credentialed jobs verify GitHub artifact digests and read only allowed regular files. They never run project binaries. GitHub stores one encrypted secret per stage. The approved runner temporarily has access to the private material. No key is placed in an artifact. Never disable Gatekeeper.

Gli input Preview sono separati dai pacchetti storici. La prova usa certificati temporanei senza dare loro fiducia, verifica i file alterati ed espande il PKG. Il percorso di firma esclude lo ZIP di Pillow riservato al laboratorio. Non modifica la deroga MB-58. I job con credenziali controllano le impronte degli artifact senza eseguire il software ricevuto. Il runner autorizzato accede temporaneamente alle chiavi. Le chiavi rimangono fuori dagli artifact. Non disattivare Gatekeeper.

[Developer ID](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/) · [Notarization](https://developer.apple.com/documentation/security/customizing-the-notarization-workflow) · [GitHub environments](https://docs.github.com/en/actions/how-tos/deploy/configure-and-manage-deployments/manage-environments) · [Re-runs](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs)

### Gatekeeper assessment

On r663 both apps passed notarization, stapling and ticket validation. Both app assessments failed before packaging finished. The logs do not establish why. Keep the existing identities. Use only a new verified source and its matching request.

Build 667 declares APPL, normalizes public files and uses the original user keychain search list during assessments. Ordinary CI verifies the ad hoc image on a read-only mount. After owner approval, require fresh notarized Developer ID verdicts for the app, DMG, mounted app and PKG. Both app locations also require the macOS distribution check. Compare each receipt with the source, both CI IDs, three notarization IDs and two file digests. A missing receipt blocks use.

Record only the failed stage, exit code and fixed category. Check signatures and tickets for signing or ticket failures. Use a runner with active system assessments and no local exceptions for disabled or overridden policies. Never disable Gatekeeper or change quarantine attributes.

[Apple bundle metadata](https://developer.apple.com/documentation/bundleresources/information-property-list/cfbundlepackagetype) · [Apple distribution checks](https://developer.apple.com/forums/thread/774247)
