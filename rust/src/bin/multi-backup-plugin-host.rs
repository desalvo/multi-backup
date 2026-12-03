//! Minimal ABI probe host. Never load a provider into the server process.
//! The caller verifies the signed manifest and passes a private staged binary.
//! Native code has the worker's OS privileges: this process is not a sandbox.
#[cfg(unix)]
fn run(path:&std::path::Path,role:Option<u32>)->Result<(),Box<dyn std::error::Error>>{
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
            if let Some(role)=role{
                let task=libc::dlsym(handle,b"multi_backup_plugin_task_v1\0".as_ptr().cast());
                if task.is_null(){return Err("Task symbol missing".into())}
                task_io(std::mem::transmute(task),role)?;
            }
            Ok(())
        })();
        libc::dlclose(handle);
        result
    }
}
#[cfg(windows)]
fn run(path:&std::path::Path,role:Option<u32>)->Result<(),Box<dyn std::error::Error>>{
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
            if let Some(role)=role{
                let task=GetProcAddress(handle,b"multi_backup_plugin_task_v1\0".as_ptr());
                if task.is_null(){return Err("Task symbol missing".into())}
                task_io(std::mem::transmute(task),role)?;
            }
            Ok(())
        })();
        FreeLibrary(handle);
        result
    }
}
#[cfg(not(any(unix,windows)))]
fn run(_: &std::path::Path,_:Option<u32>)->Result<(),Box<dyn std::error::Error>>{Err("Unsupported module host".into())}
type Task=unsafe extern "C" fn(u32,*const u8,usize,*mut u8,usize,*mut usize)->i32;
fn task_io(task:Task,role:u32)->Result<(),Box<dyn std::error::Error>>{
    use std::io::{Read,Write};
    const LIMIT:usize=1024*1024;
    if !(1..=4).contains(&role){return Err("Invalid task role".into())}
    let mut input=Vec::new();std::io::stdin().take((LIMIT+1) as u64).read_to_end(&mut input)?;
    if input.len()>LIMIT{return Err("Task input too large".into())}
    let mut output=vec![0u8;LIMIT];let mut len=0usize;
    let rc=unsafe{task(role,input.as_ptr(),input.len(),output.as_mut_ptr(),output.len(),&mut len)};
    if rc!=0||len>output.len(){return Err("Task failed or returned invalid size".into())}
    std::io::stdout().write_all(&output[..len])?;
    std::io::stdout().flush()?;
    Ok(())
}
fn main(){
    let mut args=std::env::args_os().skip(1);
    let Some(path)=args.next().map(std::path::PathBuf::from) else {std::process::exit(2)};
    let role=match args.next(){
        None=>None,
        Some(flag) if flag=="--task"=>match args.next().and_then(|v|v.to_str().and_then(|s|s.parse::<u32>().ok())){
            Some(n) if (1..=4).contains(&n)=>Some(n),_=>std::process::exit(2)
        },
        _=>std::process::exit(2),
    };
    if args.next().is_some()||!path.is_absolute()||!path.is_file()||run(&path,role).is_err(){
        std::process::exit(2);
    }
}
