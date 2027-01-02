# Multi Backup · Google Play

`eu.desalvo.multibackup.mobile` · Android 8+ · target API 36 · `ci/google-play`

## Preparazione

La r671 prepara la console HTTPS per Android 16. Il pacchetto Play è separato dall’anteprima e dalle due procedure Apple.

La CI del ramo produce `multi-backup-play-unsigned`. Verifica il contenuto effettivo del bundle, le librerie native a 64 bit e l’avvio su Android 16. Il certificato temporaneo serve solo per la prova. Conserva lo SHA del commit, il numero di versione e le impronte del pacchetto. Il contatore della CI cresce di 100 a ogni nuova esecuzione e di uno a ogni tentativo. Prima di firmare verifica che superi tutti i codici già inviati, anche dopo un cambio di workflow. Evita i tentativi di vecchie versioni.

1. In Play Console crea **Multi Backup** come app gratuita. Scegli i Paesi idonei dopo aver verificato le dichiarazioni regionali. Verifica account e dispositivo.
2. Confronta `SOURCE_SHA` e l’impronta dell’AAB con il commit e il log della CI riuscita. Crea una chiave di caricamento dedicata su un computer fidato. Conservala cifrata con una copia di sicurezza. Firma l’AAB con jarsigner e verifica la firma e il certificato. Attiva Play App Signing. Non caricare APK, chiavi o password in GitHub o in chat.
3. Completa privacy pubblica e in app, sicurezza dei dati, accesso per i revisori, contenuti, età, contatto, immagini originali e verifica delle licenze. Usa dati sintetici e credenziali di prova nel solo campo riservato della console.
4. Avvia il test chiuso dopo le verifiche. Raccogli adesioni e riscontri per questa app. Per un nuovo account personale servono almeno 12 tester iscritti senza interruzioni per 14 giorni. Chiedi l’accesso alla produzione con i risultati reali. Attendi l’approvazione prima del rilascio.

## Engineering and review

r671 prepares the Android 16 Play bundle for the HTTPS console. The separate preview and both Apple distribution routes remain independent. Use an isolated HTTPS review server with synthetic jobs and a restricted account. Verify login, logout, server replacement and denied operations. Do not expose production backup data, tokens, providers or keys.

The candidate job has read-only repository access. It checks an unsigned bundle, rejects a mismatched package, unsafe manifest, APK installer, model payload or inadequate native alignment and tests installation with an ephemeral key. The only retained bundle is unsigned. No publishing token is needed. Verify SHA-256 against the job log and source before signing on a trusted machine. Keep one protected upload key per application. On first enrolment decide how existing direct installations migrate if signing certificates differ. Never uninstall an existing installation without protecting user data.

Intended launch is free in eligible countries after rights, regional declarations, review access, device tests, closed testing and production approval. CI does not approve any of these steps. For new projects independently verify the current API requirement, application ID, release numbering, key, SDKs, privacy, test access and rollout plan.

[Google Play testing](https://support.google.com/googleplay/android-developer/answer/14151465) · [API](https://support.google.com/googleplay/android-developer/answer/11926878) · [Signing](https://developer.android.com/studio/publish/app-signing) · [Review access](https://support.google.com/googleplay/android-developer/answer/15748846)
