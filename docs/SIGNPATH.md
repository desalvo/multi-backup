# Windows Authenticode · 0.1.0-r658 · 2027-01-01

[Code signing policy](../CODE_SIGNING.md) · [Privacy](../PRIVACY.md) · [Workflow](../.github/workflows/signpath-windows.yml) · [Foundation rules](https://signpath.org/terms) · [GitHub connector](https://docs.signpath.io/trusted-build-systems/github)

## Current boundary / Perimetro

Development preparation only. No application, subscription, public certificate, stable publication or deployment. [RC3 lab](https://github.com/desalvo/multi-backup/actions/runs/52899735660/job/163823893673) remains historical. This workflow creates no releases. The source is the exact workflow SHA. Read the run ID, attempt and hashes in the receipt. Run the tests on disposable machines.

Predisposizione sul ramo di sviluppo. Nessuna candidatura, firma pubblica, modifica alla RC3 già distribuita o pubblicazione stabile. La ricevuta collega commit, esecuzione, tentativo e impronte. Provare gli installer solo su macchine temporanee.

## r659 · CI

r659 corrects the r658 Windows lab metadata check. Accept only the exact Rust fields or Inno 6.7.1 space padding and require the four matching numeric product fields. The package under test stays at 0.1.0.658. No public signing or publication.

La prima prova Windows si è fermata prima della firma. Il nuovo controllo ammette solo i campi esatti o il riempimento di Inno e richiede anche la versione numerica completa. Versione del pacchetto invariata. Nessuna candidatura o pubblicazione.

See the [failed trial](https://github.com/desalvo/multi-backup/actions/runs/53181944109/job/164687450724), [engine fields](https://github.com/jrsoftware/issrc/blob/is-6_7_1/Projects/Res/Setup.version.rc), [loader fields](https://github.com/jrsoftware/issrc/blob/is-6_7_1/Projects/Res/SetupLdr.version.rc) and [in-place writes](https://github.com/jrsoftware/issrc/blob/is-6_7_1/Projects/Src/Compiler.ExeUpdateFunc.pas). Verify handling of the fixed-width fields with SignPath before activation. Keep the product restrictions in both configurations.

Verificare anche la lettura dei campi a larghezza fissa con SignPath prima di abilitare la firma pubblica. Mantenere i vincoli sul prodotto nei due XML.

## Before onboarding / Prima dell’attivazione

1. Review the [application](https://signpath.org/apply) with the repository owner. Supply the public repository, EUPL-1.2, release page, externally verifiable adoption, roles and MFA. Do not claim existing sponsorship. Obtain explicit Foundation acceptance for both project-specific Inno Setup engines. If excluded, redesign packaging before enabling signatures.
2. Resolve MB-58 before public signing. Update the reviewed Windows wheel, hashes, notices, file list, tests and signing gate together. The existing lab payload contains Pillow 13.0.0. Its local exception cannot authorize a public signature. Review upstream rights and vulnerability reports for each new build.
3. Review the build inputs. The desktop and agent use the same pinned age and age-keygen binaries. Check age, gh and git-lfs license copies, compiler version, Microsoft system prerequisites, the original Mesa 26.3.0 archive and extracted DLL, and LLVM notices. Go metadata and font hashes come from the trial inventory. Inspect all Cargo declarations for both lockfiles. The 434 distinct registry inputs include other targets and build dependencies. Reconcile platform-specific use, attribution and, in particular, Unicode, CDLA, Ubuntu fonts, Inno and Mesa with the Foundation. A matching digest does not settle license eligibility. Third-party files must retain upstream bytes.
4. Put the reviewed workflow on the default branch before using GitHub’s manual dispatch. The candidate must be on the protected development branch named in the workflow. Require owner review of changes to CI, installers, scripts, lockfiles, privacy and approval rules. Configure environment protection before adding credentials.

Il titolare verifica identità, MFA, licenze, uso pubblico e condizioni prima di presentare domanda. Servono accettazione esplicita per i due disinstallatori personalizzati, chiusura di MB-58 e riesame di avvisi, dipendenze e licenze. Le 434 dichiarazioni Rust coprono anche altri sistemi e dipendenze di compilazione. Confrontare l’uso effettivo in Windows, inclusi font, Unicode, CDLA, Mesa, LLVM e Inno. I componenti esterni rimangono invariati. Per il futuro avvio manuale il workflow deve essere presente sul ramo predefinito. Proteggere il ramo candidato e l’ambiente prima di configurare le credenziali.

## Configuration / Configurazione

Link GitHub.com as a trusted build system to the SignPath project. Require origin verification for this repository and branch, GitHub-hosted runners and manual approval for each request. Register [apps.xml](../packaging/signpath/apps.xml) and [setup.xml](../packaging/signpath/setup.xml) as separate versioned configurations. Use the reviewed name Multi Backup and the same numeric version in the RC resource, both Inno scripts, workflow parameters and verifier. Confirm the Foundation's exact certificate name and SHA-256 independently before activation. A change of publisher or certificate stops the workflow pending review.

Configurare GitHub.com come sistema di compilazione attendibile e richiedere verifica dell’origine, runner GitHub, approvazione umana per ciascuna richiesta e le due configurazioni XML versionate. Allineare il nome Multi Backup e la versione numerica in risorse, installer, parametri e verificatore. Verificare su canale indipendente intestazione e impronta SHA-256 del certificato. Ogni rotazione richiede riesame.

| GitHub setting | Value / Valore |
|---|---|
| Environment secret · windows-production-signing | SIGNPATH_API_TOKEN · dedicated submitter only / solo invio |
| Repository variables | SIGNPATH_PROJECT_SLUG, SIGNPATH_ORGANIZATION_ID, SIGNPATH_SIGNING_POLICY_SLUG |
| Repository variables | SIGNPATH_APPS_CONFIG_SLUG, SIGNPATH_SETUP_CONFIG_SLUG · distinct / distinti |
| Repository variables | SIGNPATH_CERT_SHA256 · 64 hex digits, SIGNPATH_REVIEWED_SHA · exact reviewed commit |
| Repository variables | SIGNPATH_INNO_APPROVED and SIGNPATH_FOUNDATION_ENABLED · absent until accepted, then true |

Use an environment limited to the exact protected branch. Protect it with a human reviewer. Keep all non-secret settings at repository scope, without environment overrides. Never place a signing key, PFX, personal token or administrator token in a job. Record each approval in SignPath. In an incident disable SIGNPATH_FOUNDATION_ENABLED, cancel active requests and runs, revoke the CI token, freeze artifacts, contact the Foundation and investigate before rotation and a new review.

Limitare l’ambiente al ramo protetto e richiedere revisione umana. Mantenere le variabili non segrete a livello repository, senza ridefinirle nell’ambiente. La chiave privata rimane presso il firmatario. In caso di incidente disabilitare SIGNPATH_FOUNDATION_ENABLED, annullare richieste e job, revocare il token dedicato, sospendere gli artefatti e avvisare la Foundation. Riesaminare il sorgente prima della riattivazione.

## Operator checks / Controlli operativi

- A full push runs only the local-key lab on an ephemeral Windows runner. The lab installs trust on that runner temporarily and deletes the private key and trust entry in cleanup. It publishes only inventory and check receipts to Actions. No credential or signed package leaves the job.
- For a future authorized candidate use Windows signing preparation → Run workflow with the full successful production, integrated and laboratory push run IDs for one reviewed SHA. The submitter jobs have no checkout or custom scripts. Review origin and exact file names in both requests. The first includes the three Rust EXEs and two approved Inno uninstallers. The second includes only the desktop and agent installers. Each approval window lasts one hour. Rejection, timeout, invalid origin, changed inventory, wrong signer, missing timestamp or digest mismatch stops the chain.
- Verify Windows trust and payload identity, install and uninstall both packages, test corruption, inspect the signed portable files and compare the final receipt. The ZIP is a container with signed programs. An independently approved release process must authenticate the final manifest. A successful signing test never opens the stable gate.

Con un push completo il laboratorio crea un certificato temporaneo sul runner, verifica le firme e rimuove chiave e fiducia locale. Salva solo i rapporti. Per una futura prova autorizzata inserire gli ID delle tre CI riuscite sullo stesso commit. Controllare nomi e origine e approvare separatamente i cinque eseguibili interni e i due installer. La finestra è di un’ora per fase. Per la firma pubblica verificare anche la marca temporale. Controllare il rifiuto della copia alterata, la rimozione dei programmi, le firme interne allo ZIP e gli hash finali. La pubblicazione e la firma del manifesto sono operazioni separate.

For a controlled Windows pilot, distribute a private signer only through managed trust and verify its fingerprint independently. For external testers, document Windows limitations and provide independently authenticated checksums. Do not install a lab root on user systems. Linux requires separate project OpenPGP keys for stable RPM, repository metadata and APT Release files. Keep Early keys and production credentials separate.

Per prove Windows gestite distribuire la fiducia in un firmatario privato con strumenti amministrativi e impronta indipendente. Per i tester esterni descrivere i limiti di Windows e pubblicare hash autenticati. Non chiedere di installare radici di laboratorio. Per Linux separare le chiavi OpenPGP di produzione da quelle Early e verificare RPM, metadati e indici APT.
