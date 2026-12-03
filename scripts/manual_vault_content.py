# -*- coding: utf-8 -*-
"""Public planned Vault operator guide. Diagrams are conceptual, never UI captures."""
VAULT_CHAPTERS = {
  "IT": [
    [
      "Vault locali e Clustered Vault",
      "Due cluster distinti, partecipazione opzionale.",
      [
        "Il cluster applicativo gestisce i servizi e i job; il cluster Vault conserva i dati cifrati. Un server può non offrire alcun Vault, offrire uno o più Vault locali, aderire al Clustered Vault, oppure combinare Vault locali e distribuiti.",
        "Solo i server che dichiarano un'offerta clustered contribuiscono allo storage distribuito. Più Vault o dischi sullo stesso server non aumentano la ridondanza."
      ],
      [
        "Decidi per ogni server quali Vault locali mantenere e se offrire storage clustered.",
        "Verifica la capacità e i domini dei soli membri clustered."
      ],
      "membership",
      "I server senza Vault possono eseguire i servizi applicativi autorizzati. La configurazione illustrata è prevista, non ancora operativa."
    ],
    [
      "Failure domain: hostname o sito DNS",
      "Una scelta per membro, coerente all'interno di ciascun sito.",
      [
        "In modalità server ogni hostname canonico conta come dominio indipendente. In modalità site tutti i membri clustered del medesimo dominio DNS contano come un unico failure domain, anche se hanno più server o dischi.",
        "Nello stesso sito le modalità sono mutualmente esclusive tra membri clustered: site + site e server + server sono ammesse; site + server è rifiutata. Siti differenti possono usare modalità differenti. I membri offline e in dismissione restano nel controllo di coerenza; i server senza offerta clustered non contano."
      ],
      [
        "Dichiara hostname, dominio DNS del sito e modalità per ogni membro.",
        "Controlla la coerenza del sito prima di abilitare l'offerta."
      ],
      "domains",
      "I domini DNS devono rispecchiare i guasti reali; la modalità hostname non garantisce la sopravvivenza alla perdita dell'intero sito."
    ],
    [
      "Erasure coding: da 2+1 a 8+4",
      "Dimensiona il profilo sui failure domain disponibili.",
      [
        "Una stripe contiene k shard di dati cifrati e m shard di parità; k=2…8 e m=1…4 danno 28 profili. Ogni stripe richiede k+m domini distinti, uno shard per dominio. La capacità utile teorica è k/(k+m), prima di padding, metadati e riserve.",
        "Per leggere occorrono almeno k shard autentici per ogni stripe richiesta e metadati affidabili. La scrittura di una nuova stripe richiede tutti i k+m domini; non ridurre automaticamente la parità."
      ],
      [
        "Conta i domini effettivi e scegli un profilo compatibile con capacità e rischio.",
        "Prevedi domini di riserva per ricostruire shard mancanti."
      ],
      "ec",
      "Esempi: 2+1 richiede 3 domini e tollera 1 perdita per stripe; 8+4 richiede 12 domini e tollera 4 perdite. L'EC non sostituisce una copia offline."
    ],
    [
      "Disponibilità e recupero",
      "Non confondere server online e shard validi.",
      [
        "Uno shard mancante o corrotto non è disponibile. Con almeno k shard autenticati per stripe e catalogo affidabile il recupero è possibile; con meno di k deve essere bloccato. La perdita di un sito in modalità site può eliminare al massimo uno shard di ogni stripe.",
        "In caso di degradazione, verifica catalogo e integrità, ripristina i domini e ricostruisci i dati prima di tornare allo stato integro. La lettura degradata non implica la possibilità di scrivere."
      ],
      [
        "Controlla lo stato di ogni stripe e dei suoi domini.",
        "Esegui il ripristino di prova verso una destinazione nuova e confronta i dati."
      ],
      "health",
      "Non cancellare copie residue per tentare di riparare il Vault. Se si perdono chiavi o catalogo, la sola parità non basta."
    ],
    [
      "Resharding e modifica della topologia",
      "Conserva la vecchia generazione fino alla verifica della nuova.",
      [
        "Il resharding previsto cambia k/m o distribuzione degli shard quando mutano i membri. Se un sito cambia modalità, tutti i suoi membri devono coordinare la transizione; una variazione non deve reinterpretare le stripe esistenti.",
        "Un membro che esce dal Vault deve prima evacuare i dati necessari. Valuta capacità temporanea, domini disponibili e limiti di banda/parallelismo; mantieni una copia recuperabile fino al completamento."
      ],
      [
        "Simula il nuovo profilo e verifica lo spazio per le due generazioni.",
        "Migra, verifica e attiva il nuovo layout; solo dopo rimuovi quello precedente secondo retention."
      ],
      "reshard",
      "Le generazioni di configurazione possono essere preparate separatamente nel core; la procedura distribuita e la sua interfaccia non sono ancora disponibili. Non disabilitare membri con shard senza una procedura verificata."
    ],
    [
      "Dischi locali e rimovibili",
      "Backup e restore su supporti collegati e autorizzati.",
      [
        "Il percorso previsto usa il motore cifrato di Multi Backup anche se il filesystem è già cifrato. Linux: LUKS2; macOS: APFS Encrypted; Windows: BitLocker To Go dove supportato. Questi formati non sono necessariamente interoperabili; per un disco condiviso tra piattaforme usa un filesystem compatibile e cifratura applicativa.",
        "Un disco non presente non deve essere sostituito automaticamente da una directory sul disco di sistema. La creazione di partizioni richiede identificazione e conferma esplicita: non formattare il disco sbagliato."
      ],
      [
        "Verifica dispositivo, capacità, spazio e destinazione; conserva la chiave separatamente.",
        "Esegui backup, verifica e rimozione sicura; al restore scegli una destinazione nuova."
      ],
      "disk",
      "Il plugin firmato, la gestione nativa dei dispositivi e il provisioning delle partizioni sono previsti. Il core per storage montato non equivale a supporto USB qualificato."
    ],
    [
      "Detachable Vault e copia offline",
      "Un backup indipendente dal cluster originale.",
      [
        "Un dump manuale previsto può contenere l'intero Clustered Vault o soltanto i namespace autorizzati. La copia deve contenere tutti i dati cifrati, i metadati e le parità necessari al recupero autonomo. La ridondanza locale protegge da corruzioni recuperabili, non dalla perdita fisica del disco.",
        "Il supporto potrà essere trasferito su un altro server e aperto con la chiave originale, senza contattare il cluster sorgente. Conserva più supporti offline indipendenti."
      ],
      [
        "Seleziona il perimetro autorizzato; verifica la copia completa, quindi espelli e scollega il disco.",
        "Conserva la chiave fuori dal supporto e prova un recupero isolato."
      ],
      "dump",
      "Se perdi la chiave di cifratura e gli eventuali fattori necessari, perdi l'accesso ai dati. Nessuna chiave universale di recupero."
    ],
    [
      "Chiavi e blocco dei tentativi",
      "Proteggi la chiave primaria e l'eventuale fattore di sblocco.",
      [
        "Il blocco software previsto dopo dieci errori consecutivi limita l'accesso tramite l'app, ma non può impedire tentativi offline su una copia del disco. Un blocco resistente alla clonazione richiede hardware compatibile con chiavi non esportabili e protezione anti-rollback.",
        "Il secondo fattore previsto sblocca il contatore, non sostituisce la chiave di cifratura. Non è prevista la cancellazione automatica dopo errori."
      ],
      [
        "Conserva separatamente chiave primaria e fattore di sblocco; verifica la procedura di recupero.",
        "Non usare il blocco software come unica difesa contro attacchi offline."
      ],
      "keys",
      "Il blocco e il supporto hardware devono essere ancora implementati e qualificati. Non usare dati reali per prove di blocco."
    ]
  ],
  "EN": [
    [
      "Local vaults and Clustered Vault",
      "Two independent clusters, optional membership.",
      [
        "The application cluster runs services and jobs; the Vault cluster stores encrypted data. Each server can offer no vault, one or more local vaults, clustered storage, or both local and clustered storage.",
        "Only servers declaring a clustered offer contribute distributed storage. Multiple vaults or disks on one server do not increase redundancy."
      ],
      [
        "Decide which local vaults to retain and whether each server will offer clustered storage.",
        "Assess capacity and failure domains only for participating members."
      ],
      "membership",
      "Servers without vaults can run authorized application services. This illustrated configuration is planned, not operational yet."
    ],
    [
      "Failure domain: hostname or DNS site",
      "Per-member selection, consistent within each site.",
      [
        "In server mode each canonical hostname counts as one independent domain. In site mode all clustered members in the same registered DNS domain count as one failure domain, regardless of server or disk count. Different sites may select different modes.",
        "Within one site, modes are mutually exclusive among clustered members: site + site and server + server are accepted; site + server is rejected. Offline and draining members remain subject to consistency checks; servers without clustered offers do not count."
      ],
      [
        "Declare hostname, DNS site and mode for each member.",
        "Check site consistency before enabling the offer."
      ],
      "domains",
      "DNS domains must reflect real failure boundaries; hostname mode does not guarantee survival of an entire site outage."
    ],
    [
      "Erasure coding: 2+1 through 8+4",
      "Size the profile using available failure domains.",
      [
        "A stripe contains k encrypted data shards and m parity shards; k=2…8 and m=1…4 yield 28 profiles. Each stripe requires k+m distinct domains, one shard per domain. The theoretical usable capacity is k/(k+m), before padding, metadata and reserves.",
        "Reading requires at least k authentic shards per required stripe and trusted metadata. New stripes require all k+m domains; do not silently reduce parity."
      ],
      [
        "Count effective domains and choose a profile that fits capacity and risk.",
        "Reserve spare domains for rebuilding missing shards."
      ],
      "ec",
      "Examples: 2+1 requires 3 domains and tolerates 1 loss per stripe; 8+4 requires 12 domains and tolerates 4. EC does not replace an offline copy."
    ],
    [
      "Availability and vault recovery",
      "Distinguish online servers from valid shards.",
      [
        "Missing or corrupted shards are unavailable. Recovery is possible with at least k authenticated shards per stripe and trusted catalogue data; below k it must be blocked. Loss of a site in site mode can remove at most one shard from each stripe.",
        "When degraded, verify the catalogue and integrity, restore domains and rebuild data before returning to healthy status. Degraded read access does not imply write availability."
      ],
      [
        "Check the status of each stripe and its domains.",
        "Perform a test restore into a new destination and compare the recovered data."
      ],
      "health",
      "Do not delete remaining copies to attempt repair. Parity alone cannot compensate for lost keys or catalogue data."
    ],
    [
      "Resharding and topology changes",
      "Keep the old generation until the new one is verified.",
      [
        "Planned resharding changes k/m or shard distribution as members join or leave. When a site changes mode, all its members must coordinate the transition; existing stripes must not be reinterpreted in place.",
        "A departing member must first evacuate required data. Assess temporary capacity, available domains, bandwidth and parallelism; keep a recoverable copy until completion."
      ],
      [
        "Simulate the new profile and check space for both generations.",
        "Migrate, verify and activate the new layout; retire the previous one only according to retention."
      ],
      "reshard",
      "Configuration generations can be staged separately in the core; the distributed workflow and its interface are not available yet. Do not disable members holding shards without a verified procedure."
    ],
    [
      "Local and removable disks",
      "Backup and restore on attached authorized media.",
      [
        "The planned path uses Multi Backup encryption even on an encrypted filesystem. Linux: LUKS2; macOS: encrypted APFS; Windows: BitLocker To Go where supported. These formats are not necessarily interoperable; for cross-platform disks use a compatible filesystem and application encryption.",
        "Missing media must not be silently replaced by a system-disk directory. Partition creation requires explicit device identification and confirmation: never format the wrong disk."
      ],
      [
        "Check the device, capacity, free space and destination; keep the key separately.",
        "Back up, verify and safely eject; restore into a new destination."
      ],
      "disk",
      "Signed plugin, native device management and partition provisioning are planned. Mounted-storage core support is not qualified USB support."
    ],
    [
      "Detachable Vault and offline copy",
      "An independent backup of the original cluster.",
      [
        "A planned manual dump can include the entire Clustered Vault or only authorized namespaces. It must include all encrypted data, metadata and parity necessary for autonomous recovery. Local redundancy covers recoverable corruption, not physical loss of the disk.",
        "The disk can be moved to another server and opened with the original key without contacting the source cluster. Keep multiple independent offline media."
      ],
      [
        "Choose the authorized scope, verify the entire copy, then eject and disconnect.",
        "Keep the key off the medium and test isolated recovery."
      ],
      "dump",
      "If the encryption key and required recovery factors are lost, access to the data is lost. No universal recovery key exists."
    ],
    [
      "Keys and failed-attempt lockout",
      "Protect the primary key and any unlock factor.",
      [
        "A planned software lock after ten consecutive failures limits access through the application, but cannot prevent offline attempts on a cloned disk. Clone-resistant locking requires compatible hardware with non-exportable keys and rollback protection.",
        "The planned secondary factor unlocks the counter, not the encryption key. Automatic deletion after failures is not intended."
      ],
      [
        "Keep the primary key and unlock factor separately; verify recovery.",
        "Do not rely solely on software lockout for offline attacks."
      ],
      "keys",
      "Lockout and hardware support still require implementation and qualification. Do not use real data for lockout tests."
    ]
  ]
}

def chapters(lang):
    return [("Vault / Storage", title, ("Anteprima di configurazione — " if lang == "IT" else "Planned configuration — ") + lead, paragraphs, steps, note, ("vault_vector", visual)) for title,lead,paragraphs,steps,visual,note in VAULT_CHAPTERS[lang]]
