//! Minimal ABI probe host. Never load a provider into the server process.
//! The caller verifies the signed manifest and passes a private staged binary.
//! Native code has the worker's OS privileges: this process is not a sandbox.
#[cfg(unix)]
fn run(path:&std::path::Path, task:Option<(u32,&[u8])>,receipt:&mut Vec<u8>)->Result<(),Box<dyn std::error::Error>>{
    use std::{ffi::CString,os::unix::ffi::OsStrExt};
    let filename=CString::new(path.as_os_str().as_bytes())?;
    unsafe {
        let handle=libc::dlopen(filename.as_ptr(),libc::RTLD_NOW|libc::RTLD_LOCAL);
        if handle.is_null(){return Err("Cannot load module".into());}
        let result=(||->Result<(),Box<dyn std::error::Error>>{
            let abi=libc::dlsym(handle,b"multi_backup_plugin_abi\0".as_ptr().cast());
            let probe=libc::dlsym(handle,b"multi_backup_plugin_probe\0".as_ptr().cast());
            if abi.is_null()||probe.is_null(){return Err("Required module symbols missing".into());}
            let abi:unsafe extern "C" fn()->u32=std::mem::transmute(abi);
            let probe:unsafe extern "C" fn()->i32=std::mem::transmute(probe);
            if abi()!=1||probe()!=0{return Err("Module ABI or health mismatch".into());}
            if let Some((role,body))=task{
                let symbol=libc::dlsym(handle,b"multi_backup_plugin_execute_v2\0".as_ptr().cast());
                if symbol.is_null(){return Err("Module task ABI unavailable".into());}
                let execute:multi_backup_core::dynamic_task::ExecuteV2=std::mem::transmute(symbol);
                receipt.resize(multi_backup_core::dynamic_task::MAX_RECEIPT,0);
                let mut len=0usize;
                if execute(role,body.as_ptr(),body.len(),receipt.as_mut_ptr(),receipt.len(),&mut len)!=0||
                   len==0||len>receipt.len(){return Err("Module task or receipt failed".into());}
                receipt.truncate(len);
                multi_backup_core::dynamic_task::decode_receipt(receipt)?;
            }
            Ok(())
        })();
        libc::dlclose(handle);
        result
    }
}
#[cfg(windows)]
fn run(path:&std::path::Path, task:Option<(u32,&[u8])>,receipt:&mut Vec<u8>)->Result<(),Box<dyn std::error::Error>>{
    use std::{ffi::c_void,os::windows::ffi::OsStrExt};
    #[link(name="kernel32")]
    extern "system"{
        fn LoadLibraryExW(name:*const u16,file:*mut c_void,flags:u32)->*mut c_void;
        fn GetProcAddress(module:*mut c_void,name:*const u8)->*mut c_void;
        fn FreeLibrary(module:*mut c_void)->i32;
    }
    let mut filename:Vec<u16>=path.as_os_str().encode_wide().collect();
    if filename.contains(&0){return Err("Invalid module path".into());}
    filename.push(0);
    unsafe {
        // Search only the library's own folder and System32, not CWD/PATH.
        let handle=LoadLibraryExW(filename.as_ptr(),std::ptr::null_mut(),0x100|0x800);
        if handle.is_null(){return Err("Cannot load module".into());}
        let result=(||->Result<(),Box<dyn std::error::Error>>{
            let abi=GetProcAddress(handle,b"multi_backup_plugin_abi\0".as_ptr());
            let probe=GetProcAddress(handle,b"multi_backup_plugin_probe\0".as_ptr());
            if abi.is_null()||probe.is_null(){return Err("Required module symbols missing".into());}
            let abi:unsafe extern "C" fn()->u32=std::mem::transmute(abi);
            let probe:unsafe extern "C" fn()->i32=std::mem::transmute(probe);
            if abi()!=1||probe()!=0{return Err("Module ABI or health mismatch".into());}
            if task.is_some(){return Err("Task execution requires qualified Windows worker isolation".into());}
            Ok(())
        })();
        FreeLibrary(handle);
        result
    }
}
#[cfg(not(any(unix,windows)))]
fn run(_: &std::path::Path,_:Option<(u32,&[u8])>,_:&mut Vec<u8>)->Result<(),Box<dyn std::error::Error>>{Err("Unsupported module host".into())}
#[cfg(target_os="linux")]
fn protect_task_process()->bool{
    // Do not allow a task process to create a conventional memory/core dump.
    // OS-wide crash collection and swap policy must also be managed separately.
    let limit=libc::rlimit{rlim_cur:0,rlim_max:0};
    unsafe{libc::setrlimit(libc::RLIMIT_CORE,&limit)==0&&
        libc::prctl(libc::PR_SET_DUMPABLE,0,0,0,0)==0&&
        libc::prctl(libc::PR_SET_NO_NEW_PRIVS,1,0,0,0)==0}
}
#[cfg(not(target_os="linux"))]
fn protect_task_process()->bool{false}
fn main()->std::process::ExitCode{
    use std::process::ExitCode;
    let mut args=std::env::args_os().skip(1);
    let Some(path)=args.next().map(std::path::PathBuf::from) else {return ExitCode::from(2)};
    if !path.is_absolute()||!path.is_file(){return ExitCode::from(2);}
    // Protect Linux probes as well as operational task loading.
    #[cfg(target_os="linux")]
    if !protect_task_process(){return ExitCode::from(2);}
    let mut body=zeroize::Zeroizing::new(Vec::new());
    let role=match args.next(){
        None=>None,
        Some(flag) if flag=="--task-v2"=>{
            use std::io::Read;
            if !protect_task_process()||!multi_backup_core::plugin_diagnostics::prepare_worker_channel()||!multi_backup_core::task_progress::prepare_worker_channel()||!multi_backup_core::lease_checkpoint::prepare_worker_channel(){return ExitCode::from(2);}
            let role=args.next().and_then(|s|s.into_string().ok())
                .and_then(|s|multi_backup_core::dynamic_task::Role::parse(&s));
            let Some(role)=role else{return ExitCode::from(2)};
            if std::io::stdin().take((multi_backup_core::dynamic_task::MAX_REQUEST+1) as u64)
                .read_to_end(&mut *body).is_err()||body.is_empty()||body.len()>multi_backup_core::dynamic_task::MAX_REQUEST{
                return ExitCode::from(2);
            }
            Some(role as u32)
        }
        _=>return ExitCode::from(2)
    };
    let mut receipt=zeroize::Zeroizing::new(Vec::new());
    if args.next().is_some()||run(&path,role.map(|r|(r,body.as_slice())),&mut receipt).is_err(){return ExitCode::from(2);}
    if role.is_some(){
        use std::io::Write;
        if std::io::stdout().write_all(&receipt).is_err(){return ExitCode::from(2);}
    }
    // Return normally on both success and error to zeroize the request.
    ExitCode::SUCCESS
}
