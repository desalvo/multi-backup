//! Offline catalog commands. Explicit state operations never change the module store.
use multi_backup_core::plugin_catalog::{self,Mode};
use std::path::Path;

fn main() {
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    let result=match &args[..] {
        [request]=>plugin_catalog::preview(Path::new(request)),
        [operation,dir,request]=>{
            let mode=match operation.to_str(){
                Some("--initialize-state")=>Mode::Initialize,
                Some("--advance-state")=>Mode::Advance,
                Some("--check-state")=>Mode::Check,
                _=>usage(),
            };
            plugin_catalog::tracked(Path::new(request),Path::new(dir),mode)
        }
        _=>usage(),
    };
    match result {
        Ok(report)=>println!("{}",serde_json::to_string(&report).expect("serializable catalog")),
        Err(_)=>{eprintln!("Offline catalog verification failed");std::process::exit(1);}
    }
}

fn usage()->! {
    eprintln!("Usage: multi-backup-plugin-catalog [--initialize-state|--advance-state|--check-state DIR] REQUEST.json");
    std::process::exit(2)
}
