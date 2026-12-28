# r636 · Trial components and modules / Componenti e moduli di prova

[Source / Sorgente r635](https://github.com/desalvo/multi-backup/commit/e7da3dd334f23a9510808a69d8cc1ef3f6ed46ca) · [Attempt 2 / Tentativo 2](https://github.com/desalvo/multi-backup/actions/runs/52298522506/attempts/2) · [Measurements / Misure](reviews/r635-supply-chain.json) · [Decisions / Decisioni](AGID_SECURITY_CONTROLS.json)

## English

The internal assessment of A-05 covers the controls mapped to Annex A §§6.4–6.6 (pp. 54, 55, 57). The evidence boundary is the isolated software trial. The owner retains release authority. Follow [security decisions](SECURITY_DECISIONS.md) and the separate [qualification policy](INTERNAL_QUALIFICATION.md).

**Previous build.** The second r635 attempt produced all seven assets. Two ARM checks lacked a runner, so the attempt failed. The review rechecked the file contents of both DMGs, the Windows portable ZIP and the DEB against the four reports (48 files, 24 native files, 14 notices). The Windows job also compared the installation to that ZIP. The three runtime inventories cover 93 OCI packages and 157 and 149 packages in the Debian 12 and 13 LXC images. Reuse these observations to review pins only. Each new trial must pass independently.

**What ships.** All four GUIs contain byte-identical copies of Hack Regular, Ubuntu Light and the egui icon subset from epaint_default_fonts 0.38.1. The [desktop notices](../packaging/trial/THIRD-PARTY-NOTICES.txt) include the corresponding upstream texts. The dispatch 0.2.0 manifest declares MIT and identifies Steven Sheldon. Its archive lacks a separate license text. The notice identifies the attribution source. For objc2 0.5.3 and 0.6.5 the repository notices distinguish bindings from SDK material. Keep Apple terms and the 58 atypical archive notice cases under distribution review, including the two winapi archives without revision metadata. See [prior investigation](QUALIFICATION_R635.md). License declarations are descriptive. No legal clearance is inferred.

**Acceptance.** On each target the collector checks notice content, embedded fonts and the build information in each of the 12 bundled Go tools against [reviewed observations](../packaging/trial/component-pins.json). It records direct imports and digests for every expected application file. The trial compares [555 registry archives and 16 Linux wheels](../packaging/trial/archive-pins.json) against the three lockfiles and measured wheel inventory. Dependency selection, embedded content and system packages are separate evidence classes. A selected crate may have been eliminated by the linker. The build host, GitHub artifact service and isolation of each runner remain trusted.

**Replay.** Check the outer digests, commit, run and attempt independently. Follow [native inventory](NATIVE_PAYLOAD_INVENTORY.md) and the integrated workflow. After verifying the seven assets, six reports and four receipt groups on that checkout, run the following in the workflow layout.

```sh
python3 scripts/ci/trial-sbom.py --bundle qualified-rc --receipts receipts --reports trial-inventories --statuses evidence/qualification.json --output evidence
```

Compare the two output digests and every input binding in the unsigned trial-provenance.json. The CycloneDX 1.6 trial.cdx.json separates build inputs from binary observations. The trial-role-matrix.json tracks all 284 roles on two Linux architectures and rejects mixed or reused keys across the twelve shards. Each restored package must retain its signer. A mismatch, a stale receipt or an unexpected file blocks assembly. Preserve the failing inputs and review changes before updating pins. Never merge attempts.

**Scope.** The 90 independent candidates include 166 roles with limited lab evidence and 118 Preview roles. All 270 production receipts remain separate requirements. Test keys have no deployment authority. Clean Windows checks, runtime loading on deployed systems, authenticated provenance, authorized signing and distribution terms remain open. No tag or publication. ARM vault and notice checks now use macOS 15 while the native installer and module contract use macOS 26. Intel is a separate target.

## Italiano

La verifica interna di A-05 riguarda i controlli associati all’allegato A, §§6.4–6.6 (pagine 54, 55 e 57). L’ambito è il collaudo isolato. Restano valide le decisioni di sicurezza e le condizioni per la qualifica e la pubblicazione.

**Prove precedenti.** Il secondo tentativo r635 ha prodotto i sette pacchetti ma è fallito per due prove ARM prive di runner. La rilettura dei due DMG, dello ZIP Windows e del DEB conferma le impronte di 48 file, compresi 24 binari e 14 note. La prova Windows ha confrontato lo ZIP con l’installazione. Le immagini comprendono 93 pacchetti OCI, 157 LXC Debian 12 e 149 LXC Debian 13. Queste misure servono a verificare i riferimenti. Ripetere tutte le prove per ogni nuova versione.

**Contenuto.** Le quattro interfacce includono gli stessi tre caratteri di epaint_default_fonts 0.38.1. La r636 aggiunge le note originali di Hack, Ubuntu e icone egui. Per dispatch 0.2.0 il manifesto indica MIT e Steven Sheldon e manca un testo separato nell’archivio. Le note identificano la fonte e distinguono i componenti objc2 0.5.3 e 0.6.5 dai materiali SDK. Prima della distribuzione riesaminare i termini Apple e i 58 casi di attribuzione atipica, compresi i due archivi winapi privi di revisione. Le dichiarazioni di licenza non costituiscono un parere legale.

**Ripetizione.** Controllare separatamente le impronte degli archivi, il commit, l’esecuzione e il tentativo. Usare il comando sopra nella struttura del flusso integrato. Verificare in trial-provenance.json le impronte dei due risultati e i collegamenti ai sette pacchetti, ai sei rapporti e ai quattro gruppi di ricevute. La distinta CycloneDX 1.6 separa i 555 archivi Rust e le 16 wheel Linux dai file effettivi, dalle importazioni dirette, dai dati di compilazione dei 12 strumenti Go e dai pacchetti di sistema. Il linker può escludere codice. Restano presupposti di fiducia l’isolamento dei runner e il servizio di gestione degli artefatti.

**Moduli.** Il rapporto per ruolo verifica 284 ruoli su due architetture Linux. Respinge chiavi riutilizzate fra i 12 gruppi, firmatari incoerenti dopo il ripristino, ricevute obsolete e file inattesi. Conservare le prove dei difetti e riesaminare ogni variazione prima di aggiornare le impronte. Tenere separati i tentativi. I 90 moduli hanno 166 ruoli con prove limitate e 118 in anteprima. Le 270 ricevute di produzione richiedono evidenze indipendenti. Le chiavi di prova non autorizzano installazioni operative.

**Limiti.** Restano da verificare Windows pulito, caricamenti a esecuzione avviata, provenienza autenticata, firme autorizzate e condizioni di distribuzione. Nessun tag o pubblicazione. Le prove ARM di vault e attribuzioni usano macOS 15. Il contratto dei moduli e il DMG ARM usano macOS 26. Intel rimane separato.

## r637 · Scanner reconciliation / Verifica della scansione

[Review input](https://github.com/desalvo/multi-backup/commit/d70e736033bab6ee87d6e423c943e06c89019201) · [Failed history scan](https://github.com/desalvo/multi-backup/actions/runs/52343561474/job/161892801037)

Gitleaks 8.30.1 reported three generic-api-key matches at lines 177, 323 and 527 of the historical r635 supply-chain report in r636. The three values are SHA-256 digests of the inline Go build records for age-keygen on Apple ARM, Apple Intel and Windows respectively. For each file in r635 attempt 2, match the executable digest to the native report. Read the metadata with go_info in scripts/ci/trial-components.py and compare the complete record to the pinned helper entry. The recomputed metadata digest must match the value on that line. Each measurement was verified independently. Preserve the measured data. Scope each exception to that historical commit, path, detector and line. Check that the full scan passes and a match in a new revision still fails. Repeat the complete trial from the corrected source.

Gitleaks 8.30.1 ha segnalato le righe 177, 323 e 527 del rapporto sulla r635 aggiunto nella r636. I tre valori identificano i dati di compilazione Go di age-keygen su Apple ARM, Apple Intel e Windows. Per ciascun eseguibile del secondo tentativo r635 è stata verificata l’impronta binaria rispetto all’inventario. I dati Go coincidono con quelli previsti e il ricalcolo SHA-256 riproduce i tre valori. Ciascuna eccezione vale esclusivamente per quel commit storico, percorso, regola e riga. Mantenere inalterate le misure e la rilevazione nelle nuove revisioni. Ripetere la scansione integrale e il collaudo sul nuovo commit.
