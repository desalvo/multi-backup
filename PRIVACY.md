# Privacy · Multi Backup

## English

**Windows desktop and agent.** The desktop stores preferences locally. Protect the device, settings, archive paths and keys. Encrypted archives and metadata follow the profiles you configure. A backup can transfer content, paths and identifiers to destinations chosen by you or your administrator. The agent installer needs administrator access and creates shortcuts and uninstall records. It does not enroll or start the agent automatically. Use Windows Settings → Apps → Installed apps to uninstall. Keep protected recovery material separately and remove residual settings and archives only after verifying recovery.

**Release checks.** Starting with the r658 Rust desktop, the normal startup check is off unless explicitly saved in Settings. Use Updates for a manual query. Saving a different choice affects subsequent launches. Older builds including RC3 can contact GitHub on startup. A new Rust server starts with checks off. A saved server choice persists. An administrator can switch checks on or off under Updates. Enabled servers check at startup, after changing the setting and every six hours. Disabling checks cannot retract a request already sent.

Checks query the public [GitHub API](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement) over HTTPS. GitHub receives the source IP, request time, software identifier, repository and release or tag requested. A download may contact GitHub asset hosts. These requests do not upload archives, vault secrets or provider credentials. Checking does not install software.

**Connected services.** Account authorization, backup, restore, monitoring and configured remote services have their own data flows. Review your administrator’s retention rules and the policies of each selected service, including [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement), [Dropbox](https://www.dropbox.com/privacy), [Google](https://policies.google.com/privacy), [Microsoft](https://privacy.microsoft.com/privacystatement), [Apple](https://www.apple.com/legal/privacy/) and any private endpoints. Contact the operator for access, retention, deletion and recovery requests. Never post credentials or raw logs in public issues.

**Apple notarization.** After owner approval the signing jobs send the application bundle, DMG, installer and submission metadata to Apple. They include no user backups or personal configuration. Running the app does not submit software for notarization.

**Signing.** Only a separately authorized CI operation can submit build outputs and origin metadata to [SignPath](https://signpath.io/). End-user files and credentials are outside the signing workflow. Running or installing Multi Backup does not request a signature from SignPath.

## Italiano

**Desktop e agente Windows.** Le preferenze sono locali. Proteggi dispositivo, percorsi, archivi e chiavi. I profili scelti dall’utente o dall’amministratore determinano quali dati, nomi, identificativi e metadati passano ai servizi di backup e ripristino. L’agente richiede diritti amministrativi, crea collegamenti e registra la disinstallazione. Rimane inattivo fino alla configurazione. Per rimuoverlo usa Impostazioni → App → App installate. Conserva separatamente le chiavi. Elimina configurazioni e archivi residui solo dopo una prova di recupero.

**Controlli delle versioni.** Dalla r658 il desktop Rust contatta GitHub all’avvio solo se abiliti il controllo in Impostazioni e salvi. Per una verifica manuale apri Aggiornamenti. Le versioni precedenti, inclusa la RC3, possono interrogare GitHub all’avvio. Nei nuovi server Rust il controllo è disattivato. Le preferenze server salvate restano valide. L’amministratore può modificarle in Aggiornamenti. Quando è attivo, il server controlla all’avvio, dopo la modifica e ogni sei ore. La disattivazione non annulla richieste già partite.

GitHub riceve via HTTPS indirizzo IP, orario, identificativo software, repository, versione o tag richiesti. Il download può usare anche gli host dei file di GitHub. Queste richieste non trasmettono archivi, segreti del vault o credenziali dei provider. Il controllo non installa software.

**Servizi collegati.** Autorizzazione, monitoraggio e operazioni sui dati dipendono dai profili selezionati. Consulta le informative collegate nella sezione inglese e quelle degli altri servizi scelti. Per accesso, conservazione, cancellazione e recupero rivolgiti al gestore della tua installazione. Non pubblicare credenziali o log integrali.

**Notarizzazione Apple.** Dopo l’approvazione del titolare i job inviano ad Apple app, DMG, PKG e metadati della richiesta. Non includono backup o configurazioni personali. L’esecuzione dell’app non invia richieste di notarizzazione.

**Firma.** Soltanto la CI autorizzata può inviare a SignPath i file compilati e i metadati di provenienza. Installazione e utilizzo del programma non richiedono l’invio di dati a SignPath.
