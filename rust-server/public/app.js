"use strict";
const csrf=document.querySelector('meta[name=csrf-token]').content;
const backups=document.getElementById("backups"),notice=document.getElementById("alert");
const search=document.getElementById("search"),view=document.getElementById("view");
const selectedCount=document.getElementById("selected-count"),exportButton=document.getElementById("export-selected");
let records=[],activeBackup=null,selected=new Set(),grid=false;
function el(tag,text,cls){
  const n=document.createElement(tag);if(text!==undefined)n.textContent=text;
  if(cls)n.className=cls;return n;
}
function match(path){return path.toLocaleLowerCase().includes(search.value.trim().toLocaleLowerCase());}
function folderTree(files){
  const root={files:[],folders:new Map()};
  for(const file of files){
    if(!match(file.path))continue;
    const parts=file.path.split("/");let node=root;
    for(const name of parts.slice(0,-1)){
      if(!node.folders.has(name))node.folders.set(name,{files:[],folders:new Map()});
      node=node.folders.get(name);
    }
    node.files.push(file);
  }
  return root;
}
function choose(path,checked){
  if(checked)selected.add(path);else selected.delete(path);
  selectedCount.textContent=selected.size+" elementi selezionati";
  exportButton.disabled=selected.size===0;
}
function treeView(node,parent,prefix){
  for(const [name,child] of [...node.folders.entries()].sort((a,b)=>a[0].localeCompare(b[0]))){
    const path=prefix?prefix+"/"+name:name;
    const folder=el("details",undefined,"virtual-folder");folder.open=prefix.split("/").length<2;
    const summary=el("summary");
    const checkbox=document.createElement("input");checkbox.type="checkbox";checkbox.setAttribute("aria-label","Seleziona cartella "+path);
    checkbox.checked=selected.has(path);
    checkbox.addEventListener("click",e=>e.stopPropagation());
    checkbox.addEventListener("change",()=>choose(path,checkbox.checked));
    summary.append(checkbox,el("span","📁 "+name));folder.append(summary);
    treeView(child,folder,path);parent.append(folder);
  }
  for(const file of node.files.sort((a,b)=>a.path.localeCompare(b.path))){
    const row=el("div",undefined,"virtual-file");
    const box=document.createElement("input");box.type="checkbox";box.checked=selected.has(file.path);
    box.setAttribute("aria-label","Seleziona "+file.path);
    box.addEventListener("change",()=>choose(file.path,box.checked));
    const name=el("span","📄 "+file.path.split("/").at(-1));
    name.title=file.path;
    row.append(box,name,el("small",file.size+" B","muted"));
    const button=el("button","Esporta");button.type="button";
    button.addEventListener("click",()=>exportPaths([file.path]));
    row.append(button);parent.append(row);
  }
}
function render(){
  backups.replaceChildren();
  for(const backup of records){
    const panel=el("section",undefined,"logical-backup");
    const title=el("h3","📦 "+backup.label+" · "+backup.files.length+" file");
    const meta=el("div","Identificativo: "+backup.id,"small muted");
    const controls=el("div",undefined,"controls");
    const open=el("button",activeBackup===backup.id?"Backup selezionato":"Seleziona backup");
    open.type="button";
    open.addEventListener("click",()=>{activeBackup=backup.id;selected.clear();choose("",false);render();});
    const full=el("button","Esporta tutto");full.type="button";
    full.addEventListener("click",()=>exportPaths([],backup.id));
    controls.append(open,full);panel.append(title,meta,controls);
    if(activeBackup===backup.id){
      const area=el("div",undefined,grid?"virtual-grid":"virtual-list");
      treeView(folderTree(backup.files),area,"");
      panel.append(area);
    }
    backups.append(panel);
  }
}
async function load(){
  notice.textContent="Verifica dei manifest logici...";
  const response=await fetch("/api/backups",{credentials:"same-origin"});
  if(!response.ok){notice.textContent="Impossibile leggere lo storage o il vault age";return;}
  const content=await response.json();
  records=content.backups;
  if(!records.some(r=>r.id===activeBackup))activeBackup=records[0]?.id||null;
  selected.clear();selectedCount.textContent="0 elementi selezionati";exportButton.disabled=true;
  notice.textContent=records.length+" backup logici verificati";
  render();
}
async function exportPaths(paths,id=activeBackup){
  if(!id){return;}
  const state=document.getElementById("result");
  state.textContent="Ricostruzione e verifica in corso...";
  const approval=document.getElementById("recovery-authorization");
  const recoveryCode=approval.value.trim();
  approval.value="";
  const headers={"Content-Type":"application/json","X-CSRF-Token":csrf};
  if(recoveryCode)headers["X-Multi-Backup-Recovery-Authorization"]=recoveryCode;
  let response;
  try {
    response=await fetch("/api/export",{method:"POST",credentials:"same-origin",
      headers,body:JSON.stringify({backup_id:id,selections:paths})});
  } finally {
    headers["X-Multi-Backup-Recovery-Authorization"]="";
  }
  const body=await response.json();
  state.textContent=response.ok?("Ripristinati "+body.files+" file in "+body.server_directory):
    ("Errore: "+body.error);
}
document.getElementById("refresh").addEventListener("click",()=>load().catch(e=>notice.textContent=e.message));
exportButton.addEventListener("click",()=>exportPaths([...selected]));
view.addEventListener("click",()=>{grid=!grid;view.setAttribute("aria-pressed",String(grid));
  view.textContent=grid?"Vista a lista":"Vista a icone";render();});
search.addEventListener("input",render);
document.getElementById("logout").addEventListener("click",async()=>{
  await fetch("/logout",{method:"POST",credentials:"same-origin",headers:{"X-CSRF-Token":csrf}});
  window.location.assign("/login");
});
load().catch(e=>notice.textContent=e.message);

const smtpButton=document.getElementById("smtp-test");
smtpButton.addEventListener("click",async()=>{
  const report=document.getElementById("smtp-result");
  smtpButton.disabled=true;report.textContent="Invio SMTP(S) in corso...";
  try {
    const response=await fetch("/api/smtp/test",{method:"POST",credentials:"same-origin",
      headers:{"X-CSRF-Token":csrf}});
    report.textContent=response.ok?"Email di prova inviata":"Errore SMTP: verificare host, TLS e secret";
  } catch(error) {report.textContent="SMTP non disponibile";}
  finally {smtpButton.disabled=false;}
});

let auditOffset=0;
async function showAudit(){
  const output=document.getElementById("audit-events");
  const q=document.getElementById("audit-search").value.trim();
  const url="/api/audit?offset="+auditOffset+"&limit=10&query="+encodeURIComponent(q);
  const result=await fetch(url,{credentials:"same-origin"});
  if(result.status===403){output.textContent="Audit disponibile solo all'amministratore.";return;}
  if(!result.ok){output.textContent="Audit non disponibile.";return;}
  const data=await result.json();
  output.replaceChildren();
  output.append(el("p","Eventi: "+data.total+" · pagina "+(auditOffset/10+1),"muted"));
  for(const item of data.events){
    const row=el("div",undefined,"virtual-file");
    row.append(el("span",String(item.time||"")),
        el("strong",String(item.event||"")),
        el("span",String(item.user||"")));
    output.append(row);
  }
  document.getElementById("audit-older").disabled=(auditOffset+10>=data.total);
}
document.getElementById("audit-refresh").addEventListener("click",()=>{
  auditOffset=0;showAudit().catch(()=>{});
});
document.getElementById("audit-older").addEventListener("click",()=>{
  auditOffset+=10;showAudit().catch(()=>{});
});


// R039: same cluster view on every pod. Read-only admin information;
// DOM textContent avoids interpreting provider-supplied names as HTML.
const clusterRefresh=document.getElementById("cluster-refresh");
function clusterLine(parent,headline,detail,status){
  const card=el("div",undefined,"cluster-record");
  const heading=el("strong",headline);
  const sub=el("small",detail||"","muted");
  if(status){card.dataset.status=status;}
  card.append(heading,sub);parent.append(card);
}
async function loadCluster(){
  const summary=document.getElementById("cluster-summary");
  const output={
    replicas:document.getElementById("cluster-replicas"),
    storage:document.getElementById("cluster-storage"),
    jobs:document.getElementById("cluster-jobs"),
    agents:document.getElementById("cluster-agents")
  };
  clusterRefresh.disabled=true;
  try {
    const [clusterResponse,agentsResponse]=await Promise.all([
      fetch("/api/cluster/status",{credentials:"same-origin",cache:"no-store"}),
      fetch("/api/agents/admin/list",{credentials:"same-origin",cache:"no-store"})
    ]);
    if(clusterResponse.status===401||clusterResponse.status===403){
      summary.textContent="Il pannello cluster è riservato all'amministratore.";
      for(const container of Object.values(output))container.replaceChildren();
      return;
    }
    if(!clusterResponse.ok){
      summary.textContent="Cluster non configurato o non disponibile su questa replica.";
      for(const container of Object.values(output))container.replaceChildren();
      return;
    }
    const [cluster,registered]=await Promise.all([
      clusterResponse.json(),
      agentsResponse.ok?agentsResponse.json():Promise.resolve({agents:[]})
    ]);
    for(const container of Object.values(output))container.replaceChildren();
    const nodes=Array.isArray(cluster.replicas)?cluster.replicas:[];
    const stores=Array.isArray(cluster.storage)?cluster.storage:[];
    const jobs=Array.isArray(cluster.jobs)?cluster.jobs:[];
    const agents=Array.isArray(registered.agents)?registered.agents:[];
    const active=nodes.filter(node=>node.healthy).length;
    summary.textContent=active+"/"+nodes.length+" repliche attive · "+jobs.length+
      " job recenti · "+agents.filter(a=>a.approved&&!a.revoked).length+
      " agenti autorizzati";
    for(const node of nodes){
      clusterLine(output.replicas,(node.healthy?"● ":"○ ")+String(node.id),
        "Capacità "+String(node.max_jobs)+" job · storage: "+
        (Array.isArray(node.storage_ids)?node.storage_ids.join(", "):"nessuno"),
        node.healthy?"online":"offline");
    }
    for(const storage of stores){
      const isLocal=storage.visibility==="node_local";
      clusterLine(output.storage,String(storage.id)+" · "+String(storage.backend),
        isLocal?"Locale · owner "+String(storage.owner_replica):
          "Condiviso · accesso verificato tramite registro",
        isLocal?"local":"shared");
    }
    for(const job of jobs.slice(0,40)){
      clusterLine(output.jobs,String(job.id)+" · "+String(job.status),
        String(job.plugin)+" · "+String(job.storage)+" · replica "+
        String(job.replica||"in coda")+" · "+String(job.transport),
        String(job.status));
    }
    for(const agent of agents){
      const state=agent.revoked?"revocato":agent.approved?
        (agent.online?"online":"offline"):"in attesa";
      clusterLine(output.agents,String(agent.id)+" · "+state,
        "Utente "+String(agent.user)+" · seq "+String(agent.last_sequence),
        state);
    }
    if(!nodes.length)clusterLine(output.replicas,"Nessuna replica","Verificare PostgreSQL e heartbeat");
    if(!stores.length)clusterLine(output.storage,"Nessuno storage","Registrare prima i backend condivisi o locali");
    if(!jobs.length)clusterLine(output.jobs,"Nessun job","La coda non contiene lavori recenti");
    if(!agents.length)clusterLine(output.agents,"Nessun agente","Registrazione e approvazione richieste");
  }catch(error){
    summary.textContent="Impossibile aggiornare lo stato del cluster.";
  }finally{clusterRefresh.disabled=false;}
}
clusterRefresh.addEventListener("click",loadCluster);
const endpointField=id=>document.getElementById("endpoint-"+id);
async function loadEndpointBudgets(){
  const target=endpointField("policies");
  const response=await fetch("/api/cluster/endpoint-budgets",{credentials:"same-origin",cache:"no-store"});
  target.replaceChildren();
  if(!response.ok){target.textContent="Policy non disponibili per questa sessione o cluster.";return;}
  const data=await response.json();
  if(!Array.isArray(data.policies))return;
  if(!data.policies.length)target.textContent="Nessuna limitazione aggregata configurata.";
  for(const p of data.policies){
    const row=el("div",undefined,"cluster-record");
    row.append(el("strong",(p.direction==="source"?"Sorgente":"Destinazione")+" · "+p.endpoint_id),
      el("small",p.active_jobs+"/"+(p.max_jobs??"∞")+" job attivi/in riconciliazione · "+p.reserved_bps+"/"+(p.max_bps??"∞")+" byte/s payload prenotati"),
      el("small","Job senza prenotazione banda: "+p.unaccounted_jobs+" · alias: "+p.aliases.join(", "),"muted"));
    const edit=el("button","Modifica");edit.type="button";edit.addEventListener("click",()=>{
      endpointField("direction").value=p.direction;endpointField("id").value=p.endpoint_id;
      endpointField("jobs").value=p.max_jobs??"";endpointField("rate").value=p.max_bps??"";
      endpointField("aliases").value=p.aliases.join("\n");
    });row.append(edit);target.append(row);
  }
  if(data.truncated)target.append(el("p","Elenco limitato alle prime 500 policy.","muted"));
}
async function changeEndpointBudget(remove){
  const feedback=endpointField("feedback"),id=endpointField("id").value.trim();
  const number=field=>field.value.trim()===""?null:Number(field.value);
  const max_jobs=remove?null:number(endpointField("jobs"));
  const max_bps=remove?null:number(endpointField("rate"));
  const aliases=remove?[]:endpointField("aliases").value.split("\n").map(v=>v.trim()).filter(Boolean);
  if(!id||(!remove&&(!aliases.length||(max_jobs===null&&max_bps===null)))||
     (max_jobs!==null&&(!Number.isSafeInteger(max_jobs)||max_jobs<1||max_jobs>256))||
     (max_bps!==null&&(!Number.isSafeInteger(max_bps)||max_bps<1024*(max_jobs??1)))){
    feedback.textContent="Controlla gruppo, alias e limiti.";return;
  }
  if(remove&&!window.confirm("Rimuovere la policy aggregata del gruppo "+id+"?"))return;
  const approval=document.getElementById("recovery-authorization");
  const code=approval.value.trim();approval.value="";
  const headers={"Content-Type":"application/json","X-CSRF-Token":csrf};
  if(code)headers["X-Multi-Backup-Recovery-Authorization"]=code;
  endpointField("save").disabled=true;endpointField("remove").disabled=true;
  try{
    const response=await fetch("/api/cluster/endpoint-budgets",{method:"POST",credentials:"same-origin",headers,
      body:JSON.stringify({direction:endpointField("direction").value,endpoint_id:id,max_jobs,max_bps,aliases})});
    feedback.textContent=response.ok?"Policy aggiornata.":response.status===403?"Autorizzazione amministrativa/offline richiesta.":"Policy rifiutata: verifica alias, limiti e job attivi.";
    if(response.ok)await loadEndpointBudgets();
  }catch(e){feedback.textContent="Servizio policy non disponibile.";}
  finally{delete headers["X-Multi-Backup-Recovery-Authorization"];endpointField("save").disabled=false;endpointField("remove").disabled=false;}
}
endpointField("refresh").addEventListener("click",()=>loadEndpointBudgets().catch(()=>{endpointField("feedback").textContent="Servizio non disponibile.";}));
endpointField("save").addEventListener("click",()=>changeEndpointBudget(false));
endpointField("remove").addEventListener("click",()=>changeEndpointBudget(true));
loadCluster();
document.addEventListener("visibilitychange",()=>{
  if(!document.hidden)loadCluster();
});

// Browser token management is independent of the monitoring listener.
// Raw monitoring tokens are displayed once, never saved in localStorage.
async function loadMonitoringTokens(){
  const list=document.getElementById("monitor-token-list");
  const r=await fetch("/api/monitoring/tokens",{credentials:"same-origin",cache:"no-store"});
  list.replaceChildren();
  if(!r.ok){list.append(el("p","Registro token non disponibile.","muted"));return;}
  const data=await r.json();
  for(const token of (data.tokens||[])){
    const box=el("div",undefined,"cluster-record");
    box.append(el("strong",String(token.name)+" · "+(token.revoked?"revocato":"attivo")),
      el("small","Scadenza "+String(token.expires_at)+" · "+String(token.id),"muted"));
    if(!token.revoked){
      const b=el("button","Revoca");
      b.addEventListener("click",async()=>{
        const code=document.getElementById("recovery-authorization");
        const headers={"Content-Type":"application/json","X-CSRF-Token":csrf,
          "X-Multi-Backup-Recovery-Authorization":code.value.trim()};
        code.value="";
        const resp=await fetch("/api/monitoring/tokens/revoke",{
          method:"POST",credentials:"same-origin",headers,
          body:JSON.stringify({id:token.id})});
        headers["X-Multi-Backup-Recovery-Authorization"]="";
        document.getElementById("monitor-token-result").textContent=
          resp.ok?"Token revocato":"Revoca rifiutata (serve approvazione offline).";
        loadMonitoringTokens();
      });
      box.append(b);
    }
    list.append(box);
  }
}
document.getElementById("monitoring-tokens-refresh").addEventListener("click",loadMonitoringTokens);
document.getElementById("monitor-token-create").addEventListener("click",async()=>{
  const display=document.getElementById("monitor-token-result");
  display.replaceChildren();
  const approval=document.getElementById("recovery-authorization");
  const headers={"Content-Type":"application/json","X-CSRF-Token":csrf,
    "X-Multi-Backup-Recovery-Authorization":approval.value.trim()};
  approval.value="";
  const response=await fetch("/api/monitoring/tokens",{
    method:"POST",credentials:"same-origin",headers,
    body:JSON.stringify({
      name:document.getElementById("monitor-token-name").value.trim(),
      lifetime_days:Number(document.getElementById("monitor-token-days").value)
    })
  });
  headers["X-Multi-Backup-Recovery-Authorization"]="";
  if(!response.ok){display.textContent="Creazione token rifiutata.";return;}
  const data=await response.json();
  display.append(el("strong","Token creato: copialo ORA, non sarà più recuperabile."));
  const input=el("input");input.readOnly=true;input.type="text";input.value=String(data.token||"");
  display.append(input);
  const copy=el("button","Copia token");
  copy.addEventListener("click",()=>navigator.clipboard.writeText(input.value));
  display.append(copy);
  loadMonitoringTokens();
});
loadMonitoringTokens().catch(()=>{});

// PostgreSQL-authoritative backup metadata, identical on each bare-metal
// server or Kubernetes replica. Never offer a local restore for a remote
// node-local volume; that needs an authenticated owner routing operation.
async function loadClusterBackups(){
  const summary=document.getElementById("cluster-backup-summary");
  const body=document.getElementById("cluster-backup-inventory");
  try{
    const response=await fetch("/api/cluster/backups",{
      credentials:"same-origin",cache:"no-store"
    });
    if(!response.ok){
      summary.textContent="Catalogo cluster non configurato o non disponibile.";
      body.replaceChildren();return;
    }
    const catalog=await response.json();
    const items=Array.isArray(catalog.backups)?catalog.backups:[];
    summary.textContent=items.length+" backup nel catalogo unificato PostgreSQL";
    body.replaceChildren();
    for(const item of items.slice(0,100)){
      const node=el("div",undefined,"cluster-record");
      node.append(el("strong",String(item.label||item.id)),
        el("small",String(item.owner_replica)+" · "+
          String(item.storage_id)+" · "+
          (item.owner_online?"nodo online":"nodo offline")+" · "+
          (Array.isArray(item.files)?item.files.length:0)+" file","muted"),
        el("small","Solo inventario verificato: restore remoto non ancora abilitato","muted"));
      body.append(node);
    }
  }catch(_){
    summary.textContent="Catalogo cluster temporaneamente non disponibile.";
  }
}
document.getElementById("cluster-refresh").addEventListener("click",loadClusterBackups);
loadClusterBackups();

// Primary/replica status and scheduled encrypted internal DB backups.
// Query PostgreSQL via the shared authenticated server API. This works from
// any physical server or Kubernetes replica, without node-specific URLs.
async function internalDbRefresh(){
  const health=document.getElementById("internal-db-health");
  const standby=document.getElementById("internal-db-standbys");
  const history=document.getElementById("internal-db-history");
  try{
    const response=await fetch("/api/internal-db/status",{cache:"no-store",credentials:"same-origin"});
    if(!response.ok){
      health.textContent="Database cluster non disponibile o permessi insufficienti.";
      standby.replaceChildren();history.replaceChildren();return;
    }
    const db=await response.json();
    const state=db.database||{};
    health.textContent="PostgreSQL: "+String(state.role||"sconosciuto")+
      " · sync commit "+String(state.synchronous_commit||"non disponibile")+
      " · job backup "+String(db.lease_state||"n/d")+
      " · prossimo backup "+String(db.next_due||"non disponibile");
    standby.replaceChildren();
    const nodes=Array.isArray(state.standbys)?state.standbys:[];
    for(const node of nodes){
      const row=el("div",undefined,"cluster-record");
      row.append(el("strong",String(node.name||"replica")+" · "+
        String(node.sync_state||"n/d")),
        el("small",String(node.state||"n/d")+" · "+
          String(node.lag_bytes||0)+" byte di ritardo WAL","muted"));
      standby.append(row);
    }
    if(!nodes.length)standby.append(el("small",
       "Nessuna replica rilevata: controllare Patroni, permessi pg_monitor e HAProxy","muted"));
    document.getElementById("internal-db-enabled").checked=Boolean(db.enabled);
    document.getElementById("internal-db-interval").value=String(db.interval_minutes||1440);
    history.replaceChildren();
    for(const item of (Array.isArray(db.history)?db.history:[]).slice(0,40)){
      const row=el("div",undefined,"cluster-record");
      row.append(el("strong",String(item.status)+" · "+String(item.started_at||"")),
        el("small","Backup "+String(item.backup_id||"da verificare")+
          " · "+String(item.replica||"")+" · "+String(item.target),"muted"));
      history.append(row);
    }
  }catch(_){
    health.textContent="Impossibile contattare il catalogo HA PostgreSQL.";
  }
}
async function internalDbWrite(operation){
  const result=document.getElementById("internal-db-feedback");
  const save=document.getElementById("internal-db-save");
  const run=document.getElementById("internal-db-run");
  save.disabled=true;run.disabled=true;
  const headers={"X-CSRF-Token":csrf,"Content-Type":"application/json"};
  // The offline approval value is not persisted, displayed or logged.
  const approval=document.getElementById("recovery-authorization");
  headers["X-Multi-Backup-Recovery-Authorization"]=approval.value.trim();
  approval.value="";
  try{
    const req=operation==="policy"?{
      enabled:document.getElementById("internal-db-enabled").checked,
      interval_minutes:Number(document.getElementById("internal-db-interval").value),
      target:"s3_worm"
    }:{};
    const resp=await fetch("/api/internal-db/"+operation,{
      method:"POST",credentials:"same-origin",headers,body:JSON.stringify(req)
    });
    const obj=await resp.json();
    result.textContent=resp.ok?
      (operation==="backup"?"Backup database accodato: "+String(obj.job_id):
       "Piano salvato e condiviso fra le repliche"):
      "Operazione rifiutata: "+String(obj.error||resp.status);
    if(resp.ok)await internalDbRefresh();
  }catch(_){result.textContent="Errore durante la modifica del piano database.";}
  finally{headers["X-Multi-Backup-Recovery-Authorization"]="";save.disabled=false;run.disabled=false;}
}
document.getElementById("internal-db-refresh").addEventListener("click",internalDbRefresh);
document.getElementById("internal-db-save").addEventListener("click",()=>internalDbWrite("policy"));
document.getElementById("internal-db-run").addEventListener("click",()=>internalDbWrite("backup"));
internalDbRefresh();

// Vault backup storage is separate from the password-protected age identity vault.
const vaultStatus=document.getElementById("vault-state");
const vaultRows=document.getElementById("vault-snapshots");
async function loadImmutableVault(){
  const status=await fetch("/api/vault-store/status",{credentials:"same-origin",cache:"no-store"});
  if(!status.ok){
    vaultStatus.textContent=status.status===403?"Solo amministratore":"Vault append-only non configurato";
    vaultRows.replaceChildren();return;
  }
  const info=await status.json();
  vaultStatus.textContent="Deposito configurato · external WORM verificato: "+
    (info.external_worm_verified?"sì":"NO — anteprima, protezione storage indipendente necessaria");
  const response=await fetch("/api/vault-store/list",{credentials:"same-origin",cache:"no-store"});
  if(!response.ok){vaultRows.textContent="Impossibile leggere manifest vault";return;}
  const values=await response.json();
  vaultRows.replaceChildren();
  for(const record of values.snapshots||[]){
    const row=el("div",undefined,"virtual-file");
    const select=el("button","Seleziona");
    select.addEventListener("click",()=>{document.getElementById("vault-snapshot").value=record.id;});
    row.append(el("span",record.id),el("small",String(record.encrypted_bytes)+" B","muted"),select);
    vaultRows.append(row);
  }
}
async function vaultMutation(operation){
  vaultStatus.textContent="Operazione vault in corso...";
  const headers={"X-CSRF-Token":csrf,"Content-Type":"application/json"};
  const request={method:"POST",credentials:"same-origin",headers};
  if(operation==="restore"){
    const id=document.getElementById("vault-snapshot").value.trim();
    if(!/^[0-9a-f]{32}$/.test(id)){vaultStatus.textContent="ID snapshot vault non valido";return;}
    const input=document.getElementById("recovery-authorization");
    const approval=input.value.trim();input.value="";
    if(approval)headers["X-Multi-Backup-Recovery-Authorization"]=approval;
    request.body=JSON.stringify({id});
  }
  try{
    const response=await fetch("/api/vault-store/"+operation,request);
    const data=await response.json();
    vaultStatus.textContent=response.ok?(
      operation==="backup"?"Nuovo backup vault: "+data.id+" · WORM esterno non verificato":
        "Restore in cartella NUOVA: "+data.new_restore_directory):
      "Errore: "+String(data.error||"vault_unavailable");
    if(response.ok)await loadImmutableVault();
  }catch(error){vaultStatus.textContent="Connessione vault non disponibile";}
  finally{headers["X-Multi-Backup-Recovery-Authorization"]="";}
}
document.getElementById("vault-refresh").addEventListener("click",()=>loadImmutableVault().catch(()=>{}));
document.getElementById("vault-backup").addEventListener("click",()=>vaultMutation("backup"));
document.getElementById("vault-restore").addEventListener("click",()=>vaultMutation("restore"));
loadImmutableVault().catch(()=>{vaultStatus.textContent="Vault non disponibile";});

/* r218 shared phone/tablet navigation: no parallel API or embedded app secrets. */
const sectionJump = document.getElementById("section-jump");
if (sectionJump) {
  sectionJump.addEventListener("change", event => {
    const target = document.getElementById(event.target.value);
    if (!target) return;
    const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    target.scrollIntoView({behavior: reduceMotion ? "auto" : "smooth", block:"start"});
  });
}

/* r218 server-side cloud explorer. The backend owns credentials and permissions. */
const cloudProvider=document.getElementById("cloud-provider");
const cloudDir=document.getElementById("cloud-dir");
const cloudStatus=document.getElementById("cloud-status");
const cloudFiles=document.getElementById("cloud-files");
const cloudUpload=document.getElementById("cloud-upload");
const cloudUploadFile=document.getElementById("cloud-upload-file");
let cloudCaps={write_enabled:false,delete_enabled:false};
function cloudQuery(path){
  return new URLSearchParams({provider:cloudProvider.value,path}).toString();
}
function cloudHeaders(){
  const result={"Content-Type":"application/json","X-CSRF-Token":csrf};
  const token=document.getElementById("recovery-authorization").value.trim();
  if(token) result["X-Multi-Backup-Recovery-Authorization"]=token;
  return result;
}
async function cloudRefresh(){
  cloudStatus.textContent="Lettura provider configurati...";
  const resp=await fetch("/api/cloud/remotes",{credentials:"same-origin"});
  if(!resp.ok){cloudStatus.textContent="Nessun cloud configurato sul server";return;}
  const info=await resp.json();
  cloudCaps=info;
  cloudBackupInspect.disabled=!cloudCaps.cloud_recovery_enabled;
  resetCloudBackup();
  const before=cloudProvider.value;
  cloudProvider.replaceChildren();
  for(const provider of info.providers||[]){
    const opt=document.createElement("option");opt.value=provider;
    opt.textContent=provider.replaceAll("-"," ");cloudProvider.append(opt);
  }
  if([...cloudProvider.options].some(o=>o.value===before))cloudProvider.value=before;
  cloudUpload.disabled=!cloudCaps.write_enabled;
  if(!cloudProvider.value){cloudFiles.replaceChildren();cloudStatus.textContent="Nessun cloud approvato";return;}
  await cloudList();
}
async function cloudList(){
  if(!cloudProvider.value)return;
  cloudStatus.textContent="Lettura directory in corso...";
  cloudFiles.replaceChildren();
  const url="/api/cloud/list?"+cloudQuery(cloudDir.value.trim());
  const response=await fetch(url,{credentials:"same-origin"});
  if(!response.ok){cloudStatus.textContent="Directory non disponibile o permessi insufficienti";return;}
  const payload=await response.json();
  const items=payload.entries||[];
  cloudStatus.textContent=items.length+" elementi · "+cloudProvider.value+" / "+cloudDir.value;
  for(const file of items){
    const full=[cloudDir.value.trim(),file.name].filter(Boolean).join("/");
    const row=document.createElement("div");row.className="cloud-entry";
    const name=document.createElement("span");
    name.textContent=(file.is_dir?"📁 ":"📄 ")+file.name;
    row.append(name);
    if(file.size!=null){const size=document.createElement("small");size.className="muted";size.textContent=file.size+" B";row.append(size);}
    const action=document.createElement("button");action.type="button";
    action.textContent=file.is_dir?"Apri cartella":"Scarica";
    action.addEventListener("click",()=>{
      if(file.is_dir){cloudDir.value=full;cloudList().catch(e=>cloudStatus.textContent=e.message);}
      else window.location.assign("/api/cloud/download?"+cloudQuery(full));
    });
    row.append(action);
    if(!file.is_dir && cloudCaps.delete_enabled){
      const remove=document.createElement("button");
      remove.type="button";remove.textContent="Elimina…";
      remove.addEventListener("click",async()=>{
        const hash=window.prompt("SHA-256 esatto del file remoto da eliminare (64 caratteri):","");
        if(!hash)return;
        const expected="DELETE "+cloudProvider.value+":"+full;
        const confirmation=window.prompt("Conferma digitando ESATTAMENTE:\n"+expected,"");
        if(confirmation!==expected)return;
        const response=await fetch("/api/cloud/delete",{method:"POST",
          credentials:"same-origin",headers:cloudHeaders(),
          body:JSON.stringify({provider:cloudProvider.value,path:full,
            expected_sha256:hash,confirmation})});
        cloudStatus.textContent=response.ok?"File eliminato (verifica non atomica): "+full:
          "Eliminazione negata: token, permessi o file cambiato";
        if(response.ok)await cloudList();
      });
      row.append(remove);
    }
    cloudFiles.append(row);
  }
}
async function cloudUploadFileAction(){
  const file=cloudUploadFile.files?.[0];
  if(!file||file.size===0||file.size>8*1024*1024){
    cloudStatus.textContent="Selezionare un file da 1 a 8 MiB";return;
  }
  cloudUpload.disabled=true;cloudStatus.textContent="Caricamento del nuovo oggetto...";
  try{
    const bytes=new Uint8Array(await file.arrayBuffer());let binary="";
    for(let i=0;i<bytes.length;i+=16384){
      binary+=String.fromCharCode(...bytes.subarray(i,i+16384));
    }
    const response=await fetch("/api/cloud/upload",{method:"POST",
      credentials:"same-origin",headers:cloudHeaders(),
      body:JSON.stringify({provider:cloudProvider.value,directory:cloudDir.value.trim(),
      filename:file.name,content_base64:btoa(binary)})});
    cloudStatus.textContent=response.ok?
      "Nuovo file creato e verificato. Non è stata sovrascritta una destinazione scelta dal client.":
      "Upload negato o verifica remota fallita";
    if(response.ok)await cloudList();
  }catch(_){cloudStatus.textContent="Upload cloud non disponibile";}
  finally{cloudUpload.disabled=!cloudCaps.write_enabled;}
}

const cloudBackupDir=document.getElementById("cloud-backup-dir");
const cloudBackupStatus=document.getElementById("cloud-backup-status");
const cloudBackupFiles=document.getElementById("cloud-backup-files");
const cloudBackupInspect=document.getElementById("cloud-backup-inspect");
const cloudBackupRestore=document.getElementById("cloud-backup-restore");
const cloudBackupAll=document.getElementById("cloud-backup-all");
let verifiedCloudBackup=null;
const cloudBackupChoices=new Set();
function resetCloudBackup(){
  verifiedCloudBackup=null;
  cloudBackupChoices.clear();
  cloudBackupFiles.replaceChildren();
  cloudBackupRestore.disabled=true;
  cloudBackupAll.checked=false;
}
async function cloudBackupCall(action){
  if(!cloudCaps.cloud_recovery_enabled){
    cloudBackupStatus.textContent="Recupero cloud non abilitato sul server";return;
  }
  const provider=cloudProvider.value;
  const directory=(cloudBackupDir.value.trim()||cloudDir.value.trim());
  if(!provider||!directory){cloudBackupStatus.textContent="Specificare provider e cartella ZIP64";return;}
  const inspect=action==="inspect";
  if(!inspect && (!verifiedCloudBackup ||
      verifiedCloudBackup.provider!==provider ||
      verifiedCloudBackup.remote_directory!==directory)){
    cloudBackupStatus.textContent="Rieseguire la verifica prima del ripristino";return;
  }
  if(!inspect && !cloudBackupAll.checked && cloudBackupChoices.size===0){
    cloudBackupStatus.textContent="Selezionare almeno un file/cartella o l'intero backup";return;
  }
  let confirmation="";
  if(!inspect){
    const expected="RESTORE:"+provider+":"+directory;
    confirmation=window.prompt("Conferma creando una NUOVA directory server. Digita ESATTAMENTE:\n"+expected,"")||"";
    if(confirmation!==expected){cloudBackupStatus.textContent="Conferma diversa: operazione annullata";return;}
  }
  cloudBackupInspect.disabled=true;
  cloudBackupRestore.disabled=true;
  cloudBackupStatus.textContent=inspect?
    "Download cifrato e verifica completa dei volumi age/ZIP64 in corso...":
    "Ripristino selettivo autenticato in una nuova directory privata...";
  const headers=cloudHeaders();
  // Consume the one-time offline authorization code from the visible input.
  const approval=document.getElementById("recovery-authorization");
  approval.value="";
  const body={
    provider,directory,
    selections:inspect?[]:(cloudBackupAll.checked?[]:[...cloudBackupChoices]),
    confirmation
  };
  try{
    const response=await fetch("/api/cloud/backup/"+action,{
      method:"POST",credentials:"same-origin",headers,body:JSON.stringify(body)
    });
    const result=await response.json();
    if(!response.ok){
      cloudBackupStatus.textContent="Verifica o ripristino non riuscito: "+(result.error||response.status);
      if(inspect)resetCloudBackup();
      return;
    }
    if(inspect){
      resetCloudBackup();
      verifiedCloudBackup=result;
      const files=result.files||[];
      cloudBackupStatus.textContent="Backup "+result.backup_id+
         " verificato; "+files.length+" file, "+result.volumes+
         " volumi, "+result.downloaded_bytes+" byte cifrati. "+
         "Version fencing cloud non atomico.";
      for(const file of files){
        const row=document.createElement("label");row.className="cloud-entry";
        const check=document.createElement("input");check.type="checkbox";
        check.setAttribute("aria-label","Ripristina "+file.path);
        check.addEventListener("change",()=>{
          if(check.checked)cloudBackupChoices.add(file.path);
          else cloudBackupChoices.delete(file.path);
        });
        row.append(check,el("span",file.path),el("small",file.size+" B","muted"));
        cloudBackupFiles.append(row);
      }
    }else{
      cloudBackupStatus.textContent="Ripristinati "+result.restored_files+
         " file in nuova directory server: "+result.new_restore_directory+
         ". Nessun file esistente sovrascritto.";
    }
  }catch(_){cloudBackupStatus.textContent="Server cloud recovery non raggiungibile";}
  finally{
    cloudBackupInspect.disabled=!cloudCaps.cloud_recovery_enabled;
    cloudBackupRestore.disabled=!cloudCaps.cloud_recovery_enabled || !verifiedCloudBackup;
  }
}
cloudBackupInspect.addEventListener("click",()=>cloudBackupCall("inspect"));
cloudBackupRestore.addEventListener("click",()=>cloudBackupCall("restore"));
cloudBackupDir.addEventListener("input",resetCloudBackup);
cloudBackupAll.addEventListener("change",()=>{
  if(!cloudBackupAll.checked)return;
  cloudBackupChoices.clear();
  for(const checkbox of cloudBackupFiles.querySelectorAll("input[type=checkbox]")){
    checkbox.checked=false;
  }
});

document.getElementById("cloud-refresh").addEventListener("click",()=>
  cloudRefresh().catch(e=>cloudStatus.textContent=e.message));
document.getElementById("cloud-open").addEventListener("click",()=>
  cloudList().catch(e=>cloudStatus.textContent=e.message));
document.getElementById("cloud-up").addEventListener("click",()=>{
  cloudDir.value=cloudDir.value.trim().split("/").slice(0,-1).join("/");
  cloudList().catch(e=>cloudStatus.textContent=e.message);
});
cloudProvider.addEventListener("change",()=>{cloudDir.value="";cloudList().catch(e=>cloudStatus.textContent=e.message);});
cloudUpload.addEventListener("click",()=>cloudUploadFileAction());
cloudRefresh().catch(e=>cloudStatus.textContent=e.message);

async function refreshDynamicPlugins(rescan=false){
  const status=document.getElementById("dynamic-plugins-status");
  const list=document.getElementById("dynamic-plugins-list");
  list.replaceChildren();
  document.getElementById("dynamic-tasks-list").replaceChildren();
  try{
    const response=await fetch("/api/plugins/dynamic"+(rescan?"/rescan":""),{
      method:rescan?"POST":"GET",credentials:"same-origin",
      headers:rescan?{"X-CSRF-Token":csrf}:{}
    });
    if(!response.ok){status.textContent=response.status===403?"Solo amministratore":"Inventario non disponibile";return;}
    const body=await response.json();
    if(!body.enabled){status.textContent="Discovery non configurato";return;}
    status.textContent=Object.keys(body.modules).length+" moduli verificati · "+body.rejected+
      " rifiutati · "+(body.execution_enabled?"task locali amministrativi configurati":"esecuzione dinamica non abilitata");
    for(const entry of Object.values(body.modules)){
      const m=entry.manifest;
      list.append(el("p",m.id+" · "+m.version+" · ABI "+m.abi+" · "+m.os+"/"+m.arch+
        " · "+m.roles.join(", ")));
    }
    if(body.execution_enabled)await refreshDynamicTasks();
  }catch(_){status.textContent="Inventario non disponibile";}
}
const dynamicRuns=new Map();
function durationText(n){
  if(!Number.isFinite(n)||n<0)return "—";
  const s=Math.floor(n);return Math.floor(s/3600)+"h "+Math.floor(s%3600/60)+"m "+s%60+"s";
}
function dynamicProgress(j,bar,detail){
  const active=j.state==="running";
  if(j.state==="completed"){bar.value=100;}
  else if(active&&Number.isFinite(j.phase_percent)){bar.value=j.phase_percent;}
  else if(active&&Number.isFinite(j.estimated_percent)){bar.value=j.estimated_percent;}
  else if(active){bar.removeAttribute("value");}
  else {bar.value=0;}
  const phaseNames={source_transfer:"Acquisizione",restore_transfer:"Ripristino dati",publication:"Pubblicazione dati",source_readback:"Lettura e rilettura indipendente",finalizing:"Verifica e finalizzazione"};
  const measured=active&&j.phase;
  const phase=measured?" · "+(phaseNames[j.phase]||"Fase corrente")+
    (Number.isFinite(j.phase_percent)?" "+j.phase_percent.toFixed(1)+"% ("+j.phase_done_bytes.toLocaleString("it-IT")+" / "+j.phase_total_bytes.toLocaleString("it-IT")+" byte)":"")+
    (Number.isFinite(j.phase_bytes_per_second)?" · "+(j.phase_bytes_per_second/1048576).toFixed(2)+" MiB/s":"")+
    (j.stalled?" · Nessun avanzamento recente":""):"";
  detail.textContent=j.state+phase+(active&&!measured&&Number.isFinite(j.estimated_percent)?" · Progresso stimato: "+j.estimated_percent+"%":"")+" · Trascorso: "+durationText(j.elapsed_seconds)+
    (measured?" · ETA fase: "+(Number.isFinite(j.phase_eta_seconds)?durationText(j.phase_eta_seconds)+" (task corrente)":"non disponibile"):" · ETA: "+(active&&Number.isFinite(j.eta_seconds)?durationText(j.eta_seconds)+" (storica)":"non disponibile"))+
    (active?" · Limite residuo: "+durationText(j.timeout_remaining_seconds):"");
}
async function readDynamicRun(invocation){
  const r=await fetch("/api/plugins/dynamic/jobs/"+encodeURIComponent(invocation),{credentials:"same-origin",signal:AbortSignal.timeout(5000)});
  if(!r.ok)throw Error("Stato non disponibile");
  return r.json();
}
function showDynamicRun(run,bar,detail){
  if(run.status){dynamicProgress(run.status,bar,detail);}
  else {bar.removeAttribute("value");detail.textContent="Attesa conferma server";}
  if(run.stale)detail.textContent+=" · Aggiornamento non disponibile";
}
async function pollDynamicRun(run){
  if(run.polling)return;
  run.polling=true;
  try{
    run.status=await readDynamicRun(run.invocation);run.stale=false;
  }catch(_){run.stale=true;}
  finally{
    run.polling=false;
    if(run.bar?.isConnected)showDynamicRun(run,run.bar,run.detail);
    const terminal=["completed","failed_requires_reconciliation","unresolved"].includes(run.status?.state);
    if(!run.postPending&&terminal)run.finished=true;
    if(run.button?.isConnected)run.button.disabled=!run.finished;
    if(!run.finished)setTimeout(()=>pollDynamicRun(run),1000);
  }
}
async function refreshDynamicTasks(){
  const target=document.getElementById("dynamic-tasks-list");target.replaceChildren();
  const response=await fetch("/api/plugins/dynamic/tasks",{credentials:"same-origin"});
  if(!response.ok)return;
  const body=await response.json();
  if(!body.enabled)return;
  const browseCards=new Map();
  const browseLinks=new Map();
  for(const task of body.tasks){
    if(task.browse_pagination&&task.browse_parent){
      const p=task.browse_parent;
      if(!browseLinks.has(p.task))browseLinks.set(p.task,new Map());
      browseLinks.get(p.task).set(p.folder,task.id);
    }
  }
  function goToBrowseTask(id){
    const card=browseCards.get(id);
    if(!card||!card.row.isConnected)return;
    card.row.scrollIntoView({block:"start"});card.button.focus();
  }
  for(const t of body.tasks){
    const row=el("div",t.id+" · "+t.plugin+" · "+t.role+" · "+t.digest.slice(0,12));
    const button=el("button",t.browse_pagination?"Apri / aggiorna cartella":"Esegui task");button.type="button";
    const executionBlocked=Boolean(t.execution_blocked_reason);
    if(executionBlocked){button.disabled=true;button.textContent="Solo operatore locale";button.title="Ruolo non ammesso allo scheduler";}
    const next=el("button","Pagina successiva");next.type="button";next.disabled=true;next.hidden=!t.browse_pagination;
    const listing=el("div");listing.hidden=!t.browse_pagination;
    let nextPage=null;
    const previous=el("button","Pagina precedente");previous.type="button";previous.hidden=!t.browse_pagination;previous.disabled=true;
    let previousPage=null;
    const parent=el("button","Torna alla cartella autorizzata superiore");parent.type="button";parent.hidden=!t.browse_parent;
    if(t.browse_pagination)browseCards.set(t.id,{row,button});
    parent.addEventListener("click",()=>{if(t.browse_parent)goToBrowseTask(t.browse_parent.task);});
    const result=el("pre","");
    const bar=el("progress");bar.max=100;bar.value=0;bar.setAttribute("aria-label","Progresso "+t.id);
    const detail=el("p","Timeout job: "+durationText(t.timeout_seconds),"small muted");
    let existing=dynamicRuns.get(t.id);
    if(t.active_invocation&&(!existing||existing.invocation!==t.active_invocation)){
      existing={invocation:t.active_invocation,finished:false,postPending:false,polling:false,status:null,stale:false};
      dynamicRuns.set(t.id,existing);
      pollDynamicRun(existing);
    }
    if(existing){existing.bar=bar;existing.detail=detail;existing.button=executionBlocked?null:button;button.disabled=executionBlocked||!existing.finished;showDynamicRun(existing,bar,detail);}
    async function executePage(page=null){
      if(executionBlocked||dynamicRuns.get(t.id)?.finished===false)return;
      if(!window.confirm("Eseguire il task amministrativo "+t.id+" ("+t.role+")?"))return;
      next.disabled=true;previous.disabled=true;nextPage=null;previousPage=null;listing.replaceChildren();
      const invocation=Array.from(crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,"0")).join("");
      const lookup=document.getElementById("dynamic-job-id");lookup.value=invocation;
      button.disabled=true;result.textContent="Task in esecuzione · ID "+invocation;
      const run={invocation,bar,detail,button,finished:false,postPending:true,polling:false,status:null,stale:false};
      dynamicRuns.set(t.id,run);showDynamicRun(run,bar,detail);pollDynamicRun(run);
      try{
        const approval=document.getElementById("recovery-authorization");
        const headers={"Content-Type":"application/json","X-CSRF-Token":csrf,"X-MB-Invocation":invocation};
        if(approval.value.trim())headers["X-Multi-Backup-Recovery-Authorization"]=approval.value.trim();
        approval.value="";
        const r=await fetch("/api/plugins/dynamic/tasks/"+encodeURIComponent(t.id)+"/run",{method:"POST",credentials:"same-origin",
          headers,signal:AbortSignal.timeout((t.timeout_seconds+60)*1000),
          body:JSON.stringify({confirm:"RUN:"+t.id+":"+t.revision,...(page?{page:{offset:page.offset,...(page.snapshot_sha256?{snapshot_sha256:page.snapshot_sha256}:{})}}:{})})});
        if(!r.ok){
          result.textContent=r.status===409?"Altro task attivo":"Task rifiutato o fallito; verificare configurazione e stato prima di riprovare";
        }else{
          const reply=await r.json();const receipt=reply.receipt;
          if(!t.browse_pagination){result.textContent=JSON.stringify(receipt,null,2);}
          else{
            if(receipt?.operation!=="cloud-folder-browse-v1"||receipt.plugin!==t.plugin||receipt.direction!=="b-in"||
               receipt.independent_listing_match!==true||receipt.remote_modified!==false||!Array.isArray(receipt.items)||
               receipt.items.length>40||!/^[a-f0-9]{64}$/.test(receipt.snapshot_sha256||"")||
               receipt.offset!==(page?.offset??0)||(page?.snapshot_sha256&&page.snapshot_sha256!==receipt.snapshot_sha256)){
              throw Error("Ricevuta explorer non valida");
            }
            const total=receipt.total??receipt.total_items;
            if(!Number.isSafeInteger(total)||total<0||total>4096||receipt.offset+receipt.items.length>total)
              throw Error("Dimensione snapshot non valida");
            const end=receipt.offset+receipt.items.length;
            if(receipt.next_offset!==null&&(!Number.isSafeInteger(receipt.next_offset)||receipt.next_offset!==end||receipt.next_offset<=receipt.offset||receipt.next_offset>=total))
              throw Error("Continuazione explorer non valida");
            if(receipt.next_offset===null&&end!==total)throw Error("Pagina finale incompleta");
            result.textContent="Metadati verificati due volte · "+(receipt.items.length?receipt.offset+1:0)+"–"+end+" / "+total+
              (receipt.excluded_unsupported?" · Esclusi: "+receipt.excluded_unsupported:"")+" · Nessuna verifica hash contenuti";
            for(const item of receipt.items){
              const kind=item.kind??(item.is_dir===true?"folder":item.is_dir===false?"file":null);
              const name=item.name;
              if(typeof name!=="string"||!["file","folder"].includes(kind))throw Error("Elemento explorer non valido");
              const line=el("div");
              line.append(el("span",(kind==="folder"?"Cartella · ":"File · ")+name+
                (Number.isSafeInteger(item.bytes)?" · "+item.bytes.toLocaleString("it-IT")+" byte":"")));
              if(kind==="folder"){
                const key=t.plugin==="icloud"?name:item.id;
                const child=typeof key==="string"?browseLinks.get(t.id)?.get(key):null;
                if(child){const open=el("button","Vai alla cartella autorizzata");open.type="button";open.addEventListener("click",()=>goToBrowseTask(child));line.append(open);}
                else line.append(el("span"," · non provisionata"));
              }
              listing.append(line);
            }
            if(receipt.next_offset!==null)nextPage={offset:receipt.next_offset,snapshot_sha256:receipt.snapshot_sha256};
            // Every nonterminal page is the same operator-pinned size. The
            // incoming page history supplies the previous offset; no guessing.
            if(receipt.offset>0){const step=page?.step??0;const back=Math.max(0,receipt.offset-step);
              if(step>0)previousPage={offset:back,snapshot_sha256:receipt.snapshot_sha256,step};}
            if(nextPage)nextPage.step=page?.step??receipt.items.length;
          }
        }
      }catch(_){nextPage=null;previousPage=null;listing.replaceChildren();result.textContent="Esito sconosciuto o ricevuta non valida; verificare lo stato prima di riprovare";}
      finally{
        run.postPending=false;
        try{run.status=await readDynamicRun(invocation);run.stale=false;}catch(_){run.stale=true;}
        if(run.status?.state!=="running")run.finished=true;
        if(run.bar?.isConnected)showDynamicRun(run,run.bar,run.detail);
        if(run.button?.isConnected)run.button.disabled=!run.finished;
        next.disabled=!nextPage||!run.finished;previous.disabled=!previousPage||!run.finished;
        await lookupDynamicJob();
      }
    }
    button.addEventListener("click",()=>executePage());
    next.addEventListener("click",()=>{if(nextPage)executePage(nextPage);});
    previous.addEventListener("click",()=>{if(previousPage)executePage(previousPage);});
    row.append(button,parent,previous,next,bar,detail,result,listing);
    if(executionBlocked)row.append(el("p","Scrittura candidata isolata: esecuzione web e pianificata non autorizzate.","small muted"));
    target.append(row);
  }
}
async function lookupDynamicJob(){
  const id=document.getElementById("dynamic-job-id").value.trim();
  const status=document.getElementById("dynamic-job-status");
  if(!/^[a-f0-9]{32}$/.test(id)){status.textContent="Inserire ID esecuzione valido";return;}
  try{
    const r=await fetch("/api/plugins/dynamic/jobs/"+id,{credentials:"same-origin"});
    if(!r.ok){status.textContent="Stato non disponibile; non ripetere automaticamente il task";return;}
    const j=await r.json();status.textContent=j.task+" · "+j.state+" · "+j.started+(j.finished?" → "+j.finished:"")+" · Trascorso: "+durationText(j.elapsed_seconds)+" · ETA: "+(Number.isFinite(j.eta_seconds)?durationText(j.eta_seconds):"non disponibile");
  }catch(_){status.textContent="Stato sconosciuto; verificare prima di riprovare";}
}
document.getElementById("dynamic-job-lookup").addEventListener("click",lookupDynamicJob);
document.getElementById("dynamic-plugins-rescan").addEventListener("click",()=>refreshDynamicPlugins(true));
refreshDynamicPlugins();

async function refreshReleaseNotice(initial=false){
  const banner=document.getElementById("release-banner");
  const feedback=document.getElementById("release-feedback");
  try{
    const reply=await fetch("/api/updates/status",{credentials:"same-origin"});
    if(!reply.ok){banner.hidden=true;return;}
    const body=await reply.json();
    if(initial){
      document.getElementById("release-channel").value=body.settings.channel;
      document.getElementById("release-enabled").checked=body.settings.enabled;
    }
    document.getElementById("release-save").disabled=!body.admin;
    feedback.textContent=!body.settings.enabled?"Controllo automatico disattivato":
      body.error?"Controllo non disponibile; funzionamento locale invariato":
      body.notice?("Release del canale "+body.notice.channel+": "+body.notice.tag):"Controllo in corso";
    banner.hidden=!(body.settings.enabled&&body.notice?.different_build===true);
    if(!banner.hidden){
      banner.replaceChildren(el("strong","Release disponibile: "+body.notice.tag+" · "+body.notice.channel),
        el("p","La build del canale è diversa da quella installata. Verificare la versione e aggiornare tramite il proprio gestore di pacchetti."));
      const link=el("a","Release ufficiali");link.href="https://github.com/desalvo/multi-backup/releases";link.rel="noopener noreferrer";banner.append(link);
    }
  }catch(_){banner.hidden=true;}
}
document.getElementById("release-save").addEventListener("click",async()=>{
  const feedback=document.getElementById("release-feedback");
  try{
    const reply=await fetch("/api/updates/settings",{method:"POST",credentials:"same-origin",
      headers:{"Content-Type":"application/json","X-CSRF-Token":csrf},
      body:JSON.stringify({channel:document.getElementById("release-channel").value,
        enabled:document.getElementById("release-enabled").checked})});
    if(!reply.ok){feedback.textContent="Impostazioni non salvate";return;}
    await refreshReleaseNotice(true);
  }catch(_){feedback.textContent="Impostazioni non salvate";}
});
refreshReleaseNotice(true);
setInterval(()=>refreshReleaseNotice(false),60000);

/* r543 local-only catalog selection interchange. No network, storage or mount APIs. */
function localCatalogDigest(s){return typeof s==="string"&&/^[a-f0-9]{64}$/.test(s);}
function localCatalogToken(s){return typeof s==="string"&&s.length>0&&s.length<=256&&!/[\s\u0000-\u001f\u007f-\u009f]/u.test(s);}
function localCatalogLabel(s){return typeof s==="string"&&s.length>0&&s.length<=1024&&!/[\u0000-\u001f\u007f-\u009f]/u.test(s);}
function localCatalogRows(v){
  if(v?.schema!==1||v.operation!=="cloud-discovery-v1"||!["google-drive","onedrive","dropbox","box"].includes(v.provider)||
     !localCatalogToken(v.principal_id)||!localCatalogDigest(v.module_sha256)||
     (v.provider==="onedrive"?!localCatalogToken(v.drive_id):v.drive_id!==null)||
     v.content_hashes_verified!==false||v.remote_modified!==false||v.mount_authorized!==false||
     !Array.isArray(v.folders)||v.folders.length<1||v.folders.length>32)throw Error("Catalogo metadata non valido");
  const rows=[],folders=[],seen=new Set();
  for(const f of v.folders){
    if(!localCatalogToken(f?.id)||seen.has(f.id)||!localCatalogDigest(f.snapshot_sha256)||
       !Number.isSafeInteger(f.excluded_unsupported)||f.excluded_unsupported<0||f.excluded_unsupported>4096||
       !Array.isArray(f.items))throw Error("Cartella non valida");
    seen.add(f.id);folders.push(f.id);const ids=new Set();
    for(const i of f.items){
      if(rows.length>=4096||!localCatalogLabel(i?.id)||ids.has(i.id)||!localCatalogLabel(i.name)||!["file","folder"].includes(i.kind))
        throw Error("Elemento catalogo non valido");
      ids.add(i.id);
      if(i.kind==="file"&&(!localCatalogLabel(i.version)||!Number.isSafeInteger(i.bytes)||i.bytes<0))throw Error("Versione o dimensione non valida");
      rows.push({parent_id:f.id,id:i.id,name:i.name,kind:i.kind,version:i.kind==="file"?i.version:null,
        bytes:i.kind==="file"?i.bytes:null});
    }
  }
  return {rows,folders,provider:v.provider};
}
function localCatalogSelection(model,sha,indices){
  if(!localCatalogDigest(sha)||indices.size<1||indices.size>32)throw Error("Selezione non valida");
  const items=[];
  for(const index of [...indices].sort((a,b)=>a-b)){
    const row=model.rows[index];
    if(!row||row.kind!=="file"||!localCatalogToken(row.id)||!localCatalogToken(row.version)||
       !Number.isSafeInteger(row.bytes)||row.bytes<=0)throw Error("File non selezionabile");
    items.push({parent_id:row.parent_id,id:row.id,version:row.version,bytes:row.bytes});
  }
  return {schema:1,operation:"cloud-catalog-selection-v1",catalog_sha256:sha,mount_authorized:false,items};
}
async function localCatalogHash(bytes){
  if(!globalThis.crypto?.subtle)throw Error("HTTPS e Web Crypto necessari");
  return [...new Uint8Array(await crypto.subtle.digest("SHA-256",bytes))].map(n=>n.toString(16).padStart(2,"0")).join("");
}
function initLocalCatalog(){
  const get=id=>document.getElementById("local-catalog-"+id);
  const input=get("file"),expected=get("sha"),status=get("status"),list=get("rows"),folder=get("folder"),
    filter=get("filter"),prev=get("prev"),next=get("next"),exportBtn=get("export"),out=get("output");
  let model=null,sha="",page=0,generation=0,selectionRevision=0;const selected=new Set();
  function clear(){
    generation++;selectionRevision++;model=null;sha="";page=0;selected.clear();list.replaceChildren();folder.replaceChildren();
    out.textContent="";status.textContent="Nessun catalogo caricato";exportBtn.disabled=true;prev.disabled=true;next.disabled=true;
  }
  function render(){
    list.replaceChildren();if(!model)return;
    const q=filter.value.toLowerCase(),f=folder.value;
    const matches=model.rows.map((r,i)=>({r,i})).filter(({r})=>(!f||r.parent_id===f)&&
      (!q||r.name.toLowerCase().includes(q)||r.id.toLowerCase().includes(q)));
    const pages=Math.max(1,Math.ceil(matches.length/100));page=Math.min(page,pages-1);
    status.textContent=model.provider+" · "+matches.length+" risultati · pagina "+(page+1)+"/"+pages+" · "+selected.size+"/32 file selezionati";
    prev.disabled=page===0;next.disabled=page+1>=pages;exportBtn.disabled=selected.size===0;
    for(const {r,i} of matches.slice(page*100,(page+1)*100)){
      const row=el("div",undefined,"cloud-entry"),box=document.createElement("input");box.type="checkbox";
      box.checked=selected.has(i);box.disabled=r.kind!=="file"||!localCatalogToken(r.id)||!localCatalogToken(r.version)||
        !(r.bytes>0)||(!box.checked&&selected.size>=32);
      box.setAttribute("aria-label","Seleziona "+r.name);
      box.addEventListener("change",()=>{if(box.checked&&selected.size<32)selected.add(i);else selected.delete(i);selectionRevision++;out.textContent="";render();});
      row.append(box,el("span",r.kind+" · "+r.name),el("small",r.id+(r.kind==="file"?" · "+r.bytes+" byte":"")));list.append(row);
    }
  }
  input.addEventListener("change",clear);expected.addEventListener("input",clear);
  get("clear").addEventListener("click",()=>{clear();input.value="";expected.value="";filter.value="";});
  get("load").addEventListener("click",async()=>{
    clear();const run=generation,file=input.files?.[0],pin=expected.value.trim();
    if(!file||file.size<1||file.size>1048577||!localCatalogDigest(pin)){status.textContent="Catalogo JSON ≤ 1 MiB + newline e SHA-256 esatto richiesti";return;}
    try{
      const bytes=await file.arrayBuffer();if(bytes.byteLength!==file.size)throw Error("Dimensione cambiata");
      const actual=await localCatalogHash(bytes);if(actual!==pin)throw Error("SHA-256 non corrispondente");
      const parsed=localCatalogRows(JSON.parse(new TextDecoder("utf-8",{fatal:true}).decode(bytes)));
      if(run!==generation)return;
      model=parsed;sha=actual;const all=el("option","Tutte le cartelle");all.value="";folder.append(all);
      for(const id of model.folders){const o=el("option",id);o.value=id;folder.append(o);}
      render();
    }catch(_){if(run===generation)status.textContent="Catalogo rifiutato: formato, digest o Web Crypto non validi";}
  });
  folder.addEventListener("change",()=>{page=0;render();});filter.addEventListener("input",()=>{page=0;render();});
  prev.addEventListener("click",()=>{page=Math.max(0,page-1);render();});next.addEventListener("click",()=>{page++;render();});
  exportBtn.addEventListener("click",async()=>{
    if(!model)return;const run=generation,revision=selectionRevision;
    try{
      const bytes=new TextEncoder().encode(JSON.stringify(localCatalogSelection(model,sha,selected)));
      const hash=await localCatalogHash(bytes);
      if(run!==generation||revision!==selectionRevision||!model)return;
      const link=document.createElement("a");const url=URL.createObjectURL(new Blob([bytes],{type:"application/json"}));
      link.href=url;link.download="cloud-catalog-selection.json";document.body.append(link);link.click();link.remove();
      setTimeout(()=>URL.revokeObjectURL(url),1000);
      out.textContent="SHA-256 selezione: "+hash+" · Copiare in directory privata, chmod 0600, importare nel desktop. Nessuna autorizzazione al mount.";
    }catch(_){out.textContent="Esportazione locale non riuscita";}
  });
  const forget=()=>{clear();input.value="";expected.value="";filter.value="";};
  clear();window.addEventListener("pagehide",forget);document.getElementById("logout").addEventListener("click",forget);
}
initLocalCatalog();
