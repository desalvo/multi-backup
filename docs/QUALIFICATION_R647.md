# r647 · Verifying both lab runs / Verifica dei due laboratori

## Evidence at the start / Evidenze iniziali

[r646](https://github.com/desalvo/multi-backup/commit/ad80e6a9445e8798578536c8ac58c3f88c3d116a) · [Laboratory](https://github.com/desalvo/multi-backup/actions/runs/52665566317/job/162999386708) · [Production Gate](https://github.com/desalvo/multi-backup/actions/runs/52665566317/job/163000014629) · [Ubuntu](https://github.com/desalvo/multi-backup/actions/runs/52665566498/job/162993871115) · [ARM DMG](https://github.com/desalvo/multi-backup/actions/runs/52665566317/job/163002468653) · [ARM PKG](https://github.com/desalvo/multi-backup/actions/runs/52665566317/job/163002469755)

The first production attempt passed both Linux checks. Their reports match byte for byte (SHA-256 `9416746619e32cd532d022291d6cc3efe9793f89609d9702aa355e48a2dd6e57`). Replaying the original signed matrix confirmed 90 modules, 284 roles, 568 archives, 1,704 archive denials, 70 full and incremental pairs, 286 further denials and six offline media restores. Of the 118 additional roles, 33 cover backup input, 25 backup output, 25 restore input and 35 restore output. The two ARM installers received no runner. The integrated Ubuntu dependency step exhausted its 65-minute job. Production retried packaging and the integrated run restarted at source. These observations refer to r646 only.

Nel primo tentativo di produzione i due rapporti Linux coincidono byte per byte. La matrice firmata conferma 90 moduli, 284 ruoli, 568 archivi, 1.704 rifiuti sugli archivi, 70 coppie completo e incrementale, 286 ulteriori rifiuti e sei recuperi offline. I 118 nuovi ruoli comprendono 33 ingressi e 25 uscite di backup, 25 ingressi e 35 uscite di ripristino. Nessun runner ha preso in carico i due installer ARM. Le dipendenze Ubuntu hanno esaurito i 65 minuti del job integrato. La ripresa riguarda gli installer nella CI di produzione e l’intera verifica integrata dai sorgenti. I dati si riferiscono alla sola r646.

## English

Use a clean trusted Linux checkout of the exact tested commit with Python 3.11 or later, Git and OpenSSL 3. Require both completed successful GitHub runs on the authorized branch and check their individual jobs. Use the actual attempt that generated the evidence, including after a [packaging retry](QUALIFICATION_R645.md). Never substitute another run or a partial lab. Verify that every ID, attempt and digest came from the corresponding original GitHub Actions record. Keep the eight original ZIPs in a new private directory with the layout below. Use the artifact name with a single added `.zip` suffix. Create an independent JSON object mapping the eight relative paths to the 64 lowercase digits of their GitHub SHA-256 digests, without the algorithm prefix. Keep that map outside the untrusted downloads.

- `production/try-P-production-module-lab.zip`
- `production/try-P-production-software-lab.zip`
- `production/try-P-signed-candidate-package-matrix.zip`
- `integrated/try-I-signed-candidate-package-matrix.zip`
- `integrated/try-I-automated-control-evidence.zip`
- `integrated/try-I-scoped-provider-recovery.zip`
- `integrated/try-I-windows-unix-pg16-proof.zip`
- `integrated/multi-backup-0.1.0-technical-rc-unsigned.zip`

Replace P and I with the corresponding evidence attempt numbers. Pass the same values to the command below.

```sh
python3 -I scripts/ci/verify-lab-pair.py "$DIRECTORY" --source "$COMMIT" --pins "$DIGEST_MAP" \
  --production "$PRODUCTION_RUN" "$P" --integrated "$INTEGRATED_RUN" "$I"
```

The check compares both production reports, rebuilds them against the trial scope, verifies both signed matrices and the [original unsigned trial](TECHNICAL_RC.md) with all four receipt groups, and requires identical hashes for each of the 180 module and architecture pairs. Each workflow needs 12 fresh signing identities. The Ubuntu step limits network stalls and retries acquisition, fails on incomplete index updates and retains APT authentication. Its 12-minute limit leaves installer compilation and restore tests inside the 65-minute job.

The trust boundary includes the checker's source, controlled host, workflow metadata and hosted runners. An attacker controlling these could substitute both the evidence and expected digests. Perform independent run checks, restrict writes to the private directory and retain the original records before expiration. The checker reads small bounded receipts and writes only expected filenames to temporary storage. It never runs an installer. A successful comparison grants no service access, signing rights or publication. Preserve [the 118 synthetic-only roles](QUALIFICATION_R646.md) and 166 bounded service roles. AFS and iCloud writes remain local.

On 30 December the [Pillow advisory](https://github.com/python-pillow/Pillow/security/advisories/GHSA-rr9w-vmjp-9cg9) identifies 13.1.0 as fixed. [PyPI](https://pypi.org/project/pillow/) still offers 13.0.0. This clarifies the earlier review. Recheck both manifests before 6 January 2027 at 00:00 UTC. Keep the branch exception and distribution block unchanged.

## Italiano

Usare un checkout Linux pulito e fidato del commit in prova con Python 3.11 o successivo, Git e OpenSSL 3. Verificare su GitHub il ramo, il successo di entrambe le CI e i singoli job. Se si ripetono [solo gli installer](QUALIFICATION_R645.md), usare il tentativo che ha prodotto le prove. Conservare gli otto ZIP originali in una directory privata con i nomi elencati sopra. Sostituire P e I con i numeri dei tentativi di produzione e integrazione. Creare separatamente un oggetto JSON associando a ciascun percorso relativo le 64 cifre esadecimali minuscole dell’impronta SHA-256 letta su GitHub, senza prefisso. Controllare le identità delle esecuzioni e avviare il comando sopra indicato.

Il controllo confronta i rapporti di produzione e li ricalcola con il perimetro della [RC non firmata](TECHNICAL_RC.md). Verifica le due matrici firmate, i quattro gruppi di ricevute, i sette pacchetti e le impronte delle 180 combinazioni di modulo e architettura. Ogni flusso richiede 12 identità di firma temporanee distinte. Su Ubuntu la preparazione delle dipendenze limita le attese, riprova il trasferimento, blocca gli aggiornamenti incompleti degli indici e mantiene l’autenticazione di APT. Il limite di 12 minuti per questo passo lascia spazio alla compilazione e al ripristino entro i 65 minuti del job.

Proteggere il codice del verificatore, la macchina, i metadati e i runner. Chi li controlla potrebbe sostituire insieme le prove e le impronte. Verificare le esecuzioni separatamente, limitare le scritture e conservare gli originali prima della scadenza. Il programma limita le dimensioni, scrive solo i nomi previsti in una directory temporanea e non avvia gli installer. Restano [118 ruoli su dati sintetici](QUALIFICATION_R646.md) e 166 ruoli con operazioni circoscritte sui servizi. Scritture AFS e iCloud solo locali. Nessun nuovo accesso, firma o permesso di pubblicazione.

Il 30 dicembre l’avviso di Pillow indica la correzione nella 13.1.0, mentre PyPI offre ancora la 13.0.0. La precisazione aggiorna il riesame precedente. Verificare entrambi i manifesti prima delle 00:00 UTC del 6 gennaio 2027. Restano invariati la deroga per il ramo e il blocco della distribuzione.
