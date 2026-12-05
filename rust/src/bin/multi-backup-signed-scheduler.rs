//! Explicit local admin signed-only runner, separate from legacy scheduler.
//! No request body or credential in argv. No automatic daemon activation.
fn main(){
 let args=std::env::args_os().skip(1).map(std::path::PathBuf::from).collect::<Vec<_>>();
 if args.len()!=5{eprintln!("Usage: multi-backup-signed-scheduler CONFIG STATE MODULE_ROOT POLICY HOST");std::process::exit(2);}
 let result=(||->Result<(),Box<dyn std::error::Error+Send+Sync>>{
  let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_secs();
  let rows=multi_backup_core::scheduler::signed::run_once(&args[0],&args[1],&args[2],&args[3],&args[4],now)?;
  println!("{}",serde_json::to_string(&rows)?);
  if rows.iter().any(|r|matches!(r.status,"blocked_reconciliation"|"blocked_dependency")){return Err("Reconciliation required".into());}Ok(())
 })();
 if result.is_err(){eprintln!("Signed schedule failed or requires reconciliation");std::process::exit(1);}
}
