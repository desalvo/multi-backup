//! Minimal ABI probe host. Never load a provider into the server process.
//! The caller verifies the signed manifest and passes a private staged binary.
//! Native code has the worker's OS privileges: this process is not a sandbox.
#[cfg(unix)]
fn run(path:&std::path::Path)->Result<(),Box<dyn std::error::Error>>{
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
            Ok(())
        })();
        libc::dlclose(handle);
        result
    }
}
#[cfg(windows)]
fn run(path:&std::path::Path)->Result<(),Box<dyn std::error::Error>>{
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
            Ok(())
        })();
        FreeLibrary(handle);
        result
    }
}
#[cfg(not(any(unix,windows)))]
fn run(_: &std::path::Path)->Result<(),Box<dyn std::error::Error>>{Err("Unsupported module host".into())}
fn main(){
    let mut args=std::env::args_os().skip(1);
    let Some(path)=args.next().map(std::path::PathBuf::from) else {std::process::exit(2)};
    if args.next().is_some()||!path.is_absolute()||!path.is_file()||run(&path).is_err(){
        std::process::exit(2);
    }
}
