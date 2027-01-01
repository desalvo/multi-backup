# Code signing policy

[Developer ID](docs/APPLE_SIGNING.md) · [Privacy](PRIVACY.md) · [Windows build and verification](docs/SIGNPATH.md) · [Releases](https://github.com/desalvo/multi-backup/releases)

## macOS · Developer ID

Only the repository owner can request the two Apple identities and approve signing on the reviewed development branch. Verify both native architecture receipts and Gatekeeper before use. The job creates candidates without publishing them. Existing Early packages retain their original trust status.

Solo il titolare può richiedere le identità Apple e approvare la firma sul ramo di sviluppo verificato. Controllare le ricevute per le due architetture e Gatekeeper. I pacchetti Early esistenti conservano lo stato originario.

## English

**Current status.** Early Windows RC3 uses a temporary laboratory certificate. The project has no approved SignPath subscription or public Windows signature. An internal trial may use a private signer only with a separately verified fingerprint and an explicit deployment policy. Never add a test certificate to trusted roots or disable OS protections. Stop if Windows policy rejects the software. Verify the signed manifest and file digests before testing with disposable data.

[desalvo](https://github.com/desalvo) maintains this repository, reviews outside contributions and is responsible for approving signing requests. Treat CI, installers and dependency edits as code changes. Contributors without commit authority require review. The CI identity may submit only. It cannot approve. All team members must use MFA on GitHub and SignPath. Before submitting, the release operator must verify membership and MFA, the exact commit, repository, branch, dependency notices, credentials and both CI runs. Each request requires manual approval. The repository owner separately decides whether to publish.

Only the desktop, command line and agent built here and the two project installers are candidates. Include the two project-specific Inno uninstallers only after written confirmation of eligibility. Never sign upstream helpers, libraries, wheels or arbitrary uploads. Review the [Foundation conditions](https://signpath.org/terms) before activation. Stop on missing trust, incomplete inventory, changed bytes or a revoked signer. Report incidents privately to the maintainer, freeze distribution, notify the signer and replace compromised credentials.

**Attribution reserved for accepted releases only**
Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

## Italiano

**Stato attuale.** La RC3 Early usa un certificato temporaneo di laboratorio. La firma pubblica SignPath è in preparazione. Nelle prove interne una firma privata richiede un’impronta verificata su un canale indipendente e una politica esplicita di distribuzione. Non aggiungere certificati di prova alle radici attendibili. Rispettare i blocchi di Windows. Verificare manifesto firmato e impronte prima di usare dati sacrificabili.

[desalvo](https://github.com/desalvo) mantiene i sorgenti, revisiona i contributi esterni e approva manualmente ogni richiesta di firma. La revisione comprende script, workflow e dipendenze. La CI può solo presentare le richieste. Chi opera sul progetto deve usare MFA su entrambi i servizi. Prima della firma verificare ruoli, MFA, sorgente, ramo, credenziali, inventario, licenze e risultati delle CI. La pubblicazione richiede la decisione separata del titolare.

La richiesta comprende le tre applicazioni compilate dal progetto e i due installer. Includere i due disinstallatori personalizzati soltanto con accettazione esplicita della Foundation. Sono esclusi componenti esterni, wheel e file caricati a mano. In caso di anomalia sospendere firma e distribuzione, avvisare privatamente il manutentore e il firmatario e revocare le credenziali interessate. L’attribuzione inglese si applicherà solo alle versioni effettivamente firmate dalla Foundation.
