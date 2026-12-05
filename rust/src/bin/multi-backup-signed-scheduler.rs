//! Explicit local admin signed-only runner, separate from legacy scheduler.
//! No request body or credential in argv. No automatic daemon activation.
fn main(){
 let args=std::env::args_os().skip(1).map(std::path::PathBuf::from).collect::<Vec<_>>();
 let result=(||->Result<(),Box<dyn std::error::Error+Send+Sync>>{
  use multi_backup_core::scheduler::signed;
  let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
  let arg=|i:usize|args.get(i).and_then(|p|p.to_str()).ok_or("Invalid argument encoding");
  match args.first().and_then(|p|p.to_str()){
   Some("--inspect") if args.len()==2=>{
    println!("{}",serde_json::to_string(&signed::inspect_journal(&args[1])?)?);
   }
   Some("--abandon") if args.len()==7=>{
    let row=signed::abandon_attempt(&args[1],arg(2)?,arg(3)?,arg(4)?.parse()?,arg(5)?,arg(6)?,now)?;
    println!("{}",serde_json::to_string(&row)?);
   }
   Some(_) if args.len()==5=>{
    let rows=signed::run_once(&args[0],&args[1],&args[2],&args[3],&args[4],now)?;
    println!("{}",serde_json::to_string(&rows)?);
    if rows.iter().any(|r|matches!(r.status,"blocked_reconciliation"|"blocked_dependency"|"abandoned_terminal")){
     return Err("Reconciliation required".into());
    }
   }
   _=>return Err("Usage: multi-backup-signed-scheduler CONFIG STATE MODULE_ROOT POLICY HOST | --inspect STATE | --abandon STATE TASK REVISION ATTEMPT EVIDENCE_SHA256 CONFIRM".into())
  }Ok(())
 })();
 if let Err(e)=result{eprintln!("Signed schedule failed or requires reconciliation: {}",if args.len()==0{"invalid invocation"}else{"see protected journal and usage"});drop(e);std::process::exit(1);}
}
