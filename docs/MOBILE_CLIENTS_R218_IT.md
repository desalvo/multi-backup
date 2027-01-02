# Multi Backup · Console Mac, iPhone, iPad e Android

Per il [test chiuso su Google Play](GOOGLE_PLAY.md) serve il bundle firmato della console con ID definitivo. Non usare l’APK di anteprima.

La console visualizza la pagina iniziale del server Rust. I lavori, i plugin e le chiavi del deposito restano sul server. L’app usa le autorizzazioni dell’utente che effettua l’accesso. Il programma desktop Rust e l’agente di sistema seguono il percorso [Developer ID](APPLE_SIGNING.md) separato.

| Dispositivo | Prodotto | Modalità di prova |
|---|---|---|
| iPhone e iPad da iOS e iPadOS 16 | MultiBackupMobile | Un solo archivio per entrambi e build separata del simulatore |
| Mac da macOS 13 | MultiBackupMac | App nativa Intel e Apple Silicon con sandbox e connessioni in uscita |
| Android da 8.0 | MultiBackup-Android-preview.apk | APK di prova installabile con chiave temporanea |

La r665 controlla le architetture degli eseguibili sia alla creazione degli archivi sia prima dell’invio a TestFlight. Sono obbligatori arm64 per iPhone e iPad ed entrambe le architetture arm64 e x86_64 per Mac. Se la verifica fallisce, attendere una nuova compilazione riuscita. Non riutilizzare la richiesta TestFlight della r664.

La r666 richiede a codesign i permessi della console Mac in formato XML. La firma deve consentire solo la sandbox e le connessioni in uscita. Per la prova interna usare sempre la richiesta del commit che ha superato la verifica completa della console.

## Primo accesso da iPhone, iPad e Android

Scegli IT o EN in alto a destra oppure segui la lingua del dispositivo. La scelta vale per la schermata iniziale. La console sul server conserva le sue impostazioni. Apri **Guida rapida** per un esempio di indirizzo o **Informazioni** per leggere versione, build e dati conservati. Entrambe funzionano senza accesso al server. Su tablet il pannello si affianca all’immagine quando lo spazio è sufficiente.

Inserisci l’origine HTTPS, ad esempio `https://backup.example.org:8443`. Tocca **Connetti** o il tasto di invio della tastiera. Inserisci le credenziali esclusivamente nella console. Esci dall’account prima di cambiare server.

Per verificare la grafica su un commit con `[welcome-check]`, controlla i risultati di iPhone, iPad e Android in Multi Backup console. Ogni dispositivo salva la propria schermata con lo SHA del sorgente. I simulatori usano la stessa app verificata. Queste prove non inviano build ad Apple.

## Dichiarazione Apple e invii precedenti

Dalla r669 le console iOS, iPadOS e macOS dichiarano `ITSAppUsesNonExemptEncryption` come booleano falso. Usano HTTPS tramite WebKit di sistema. Il server cifra i backup. La CI legge il valore negli archivi e lo controlla di nuovo dopo l’estrazione. Riesamina la [documentazione Apple](https://developer.apple.com/documentation/security/complying-with-encryption-export-regulations) prima di aggiungere librerie o funzioni crittografiche al client.

Le build già caricate restano invariate. Completa il questionario per iOS 675.1 se richiesto. Il [tentativo 2 della r668](https://github.com/desalvo/multi-backup/actions/runs/53283887625/job/165028651919) ha caricato soltanto Mac 676.1. Controlla l’elaborazione in TestFlight, nella sezione dei caricamenti della piattaforma. Non ripetere l’invio per aggiornare la grafica o i metadati senza una nuova autorizzazione. Il marcatore `[testflight-mac-only]` rimane riservato ai commit di recupero Mac.

## Attivazione da iPhone

1. In Safari apri [Identificatori Apple](https://developer.apple.com/account/resources/identifiers/list) e registra l’App ID esplicito `eu.desalvo.multibackup.mobile` se manca. In [App Store Connect](https://appstoreconnect.apple.com/apps) crea una sola scheda Multi Backup per iOS e macOS con quello stesso ID e uno SKU univoco. Aggiungi un gruppo di tester interni in TestFlight.
2. In [GitHub Environments](https://github.com/desalvo/multi-backup/settings/environments) proteggi `apple-testflight` prima di inserire credenziali. Scegli come unico revisore `desalvo`, consenti la tua approvazione, disabilita il bypass amministrativo e autorizza come unico ramo `ci/xcode-27`. Mantieni `apple-signing` invariato.
3. In [Utenti e accesso](https://appstoreconnect.apple.com/access/integrations/api) conserva in modo sicuro la chiave API di team dedicata con accesso alla firma cloud e alla gestione dei profili. Una chiave di team vale per tutte le app secondo il ruolo. La separazione consente di revocarla singolarmente. Imposta nell’ambiente le variabili `APPLE_TEAM_ID` e `ASC_KEY_ID` di 10 caratteri e `ASC_ISSUER_ID` con l’UUID di 36 caratteri della pagina delle chiavi di team. In Comandi Rapidi usa Seleziona file, Codifica Base64 senza interruzioni e Copia negli appunti sul file .p8. Incolla solo nel secret `ASC_PRIVATE_KEY_BASE64` e svuota gli appunti. Mai inserire questi valori privati in chat, nel codice o in servizi di conversione.
4. Attendi il successo di **Multi Backup console** sul commit scelto. Apri **Multi Backup internal TestFlight** dello stesso commit. In [Variables](https://github.com/desalvo/multi-backup/settings/variables/actions) imposta la variabile di repository `TESTFLIGHT_REQUEST` al valore indicato nel riepilogo del primo tentativo. Usa `mac-ID-2` per il recupero Mac. Riserva `internal-ID-2` agli invii di entrambe le piattaforme autorizzati su altri commit. Seleziona **Re-run all jobs** senza debug, controlla SHA, build e piattaforme nella fase `plan`, quindi **Review deployments → apple-testflight → Approve and deploy**.
5. Verifica l’elaborazione Apple, completa le eventuali domande sulla crittografia e verifica le build assegnate al gruppo. Installa TestFlight sui dispositivi e accetta l’invito. Gli invii interni restano esclusi dalla distribuzione pubblica. L’esito di Xcode da solo non certifica la disponibilità in TestFlight.

## Esecuzioni successive

Le modifiche ai client e alla console web avviano automaticamente le compilazioni. Ogni esecuzione usa un nuovo numero di build. Gli archivi restano disponibili per sette giorni. Per il successivo invio ripeti i punti 4 e 5 con il nuovo ID. Dopo un successo parziale verifica prima lo stato in Apple. Per ritentare sullo stesso commit solo la piattaforma mancante usa `mac-ID-3` oppure `ios-ID-3`, sostituendo 3 con il numero del prossimo tentativo. Il valore per un tentativo precedente non si riutilizza. Per spostare il flusso sul ramo di sviluppo occorrono autorizzazione, aggiornamento del controllo del ramo, nuova CI e sostituzione del singolo ramo ammesso nell’ambiente.

## Installazione Android

In GitHub Actions apri la CI della console e scarica `multi-backup-android-preview-and-unsigned`. Estrai l’archivio, controlla SOURCE_SHA e SHA256SUMS e installa solo `MultiBackup-Android-preview.apk` da un’esecuzione di fiducia. Il pacchetto `.preview` è separato dal definitivo. Ogni runner genera una chiave di prova, quindi potrebbe servire disinstallare la precedente anteprima e riconfigurare il server. L’APK release senza firma resta solo per la verifica tecnica. Nessuna pubblicazione Play.

## Connessione sicura

1. Aprire l'app; configurare **solo** `https://host[:porta]` del server Multi Backup, con certificato TLS pubblicamente valido/trusted. Non accettare URL con utente/password, query, path o HTTP.
2. Accedere alla console del server con i consueti account. I cookie di sessione sono gestiti da WebKit/WebView; chiavi age e token dei provider rimangono sul server.
3. Uscire dal server per invalidare la sessione prima di scegliere **Server**. WebKit usa una sessione temporanea. Su Android il cambio server richiede la cancellazione dei cookie e dei dati WebView.
4. La GUI adatta controlli, griglie, ricerca e scroll a schermi piccoli. Non esegue backup in locale, non accede a filesystem o credenziali nativi del device.

## Restrizioni note della prima preview

- Link esterni espliciti si aprono nel browser di sistema; redirect SSO verso Identity Provider esterni e ritorno automatico nell'app richiedono un flusso OAuth ASWebAuthenticationSession/Custom Tabs ancora da implementare. Il **login locale HTTPS** del server funziona attraverso la WebView. Non aggirare restrizioni di origin per forzare il login.
- Nessuna modalità offline, push notification, biometria mobile, upload foto/file o condivisione di documenti del device.
- Il flusso TestFlight è riservato ai tester interni dopo approvazione. La pubblicazione sugli store e la firma Android definitiva restano escluse.
- Non è stato ancora certificato il comportamento su dispositivi fisici, certificate pinning o session lifetime in background.
- La CI mobile è completamente **non bloccante** per `rc-preflight-r217.yml`: nessun job mobile nel suo `needs`, nessuna firma richiesta, nessun rilascio stable.
- La console richiede un server fidato. Mantenere la Content Security Policy del server anche per i reindirizzamenti. I filtri della WebView da soli non coprono ogni richiesta.
- Il server richiede `MULTI_BACKUP_PUBLIC_ORIGIN=https://...`, TLS vero tramite reverse proxy; non esporre le API senza HTTPS.

## Comandi per riprodurre

Per Android usare Java 17, Android SDK API 35 e Gradle 8.10.2.

```sh
gradle -p mobile/android --no-daemon :app:assembleRelease :app:assemblePreview
# mobile/android/app/build/outputs/apk/release/app-release-unsigned.apk
```

Per iOS e iPadOS usare macOS con Xcode 27 e XcodeGen.

```sh
xcrun swift mobile/ios/icons.swift
xcodegen generate --spec mobile/ios/project.yml
xcodebuild -project mobile/ios/MultiBackupMobile.xcodeproj -scheme MultiBackupMobile \
  -configuration Release -sdk iphoneos -destination 'generic/platform=iOS' \
  CODE_SIGNING_ALLOWED=NO build
```

Le build sono solo preview: prima di chiamare READY un client richiedere test di login/logout effettivi, attacco TLS, UI su schermi piccoli e restore server controllato. Le brochure aggiornate sono generate in workflow separato e mostrano chiaramente questi limiti.


## r218 Cloud Drive

L'app mobile visualizza la stessa console web Rust del server, ora con sezione **Cloud Drive** per navigare directory, scaricare file e, solo se abilitate dal server, effettuare upload di nuovi oggetti o cancellazioni puntuali autorizzate. I mount FUSE/WinFsp POSIX non sono disponibili nativamente su iPhone/iPad/Android; il client vi accede attraverso il server. Il browser di un cloud remoto non è l'elenco dei file interni a un archivio age: quello richiede import verificato, manifest e selezione di restore. Vedi [guida cloud](CLOUD_DRIVES_MOUNT_RESTORE_R218_IT.md).
