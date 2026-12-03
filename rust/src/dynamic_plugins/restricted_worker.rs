//! Linux-only experimental task transport. The host is never executed in
//! the server process. Only an explicitly admitted signed module is accepted.
//! This is a bounded byte-operation ABI, not general backup/restore dispatch.
//! No credentials, resource paths, network or host filesystem are supplied.
use super::{lifecycle::JobLease,Result};
use std::path::Path;
pub const MAX_TASK_BYTES:usize=1024*1024;
pub fn role_code(role:&str)->Result<u32>{
    match role{"b-in"=>Ok(1),"b-out"=>Ok(2),"r-in"=>Ok(3),"r-out"=>Ok(4),_=>Err("Invalid task role".into())}
}
#[cfg(target_os="linux")]
pub fn run(lease:&JobLease,host:&Path,input:&[u8])->Result<Vec<u8>>{
    use std::{fs::{self,File,OpenOptions},io::{Read,Write},os::unix::{fs::{MetadataExt,OpenOptionsExt,PermissionsExt},process::CommandExt},
        process::{Command,Stdio},time::{Duration,Instant},thread};
    if input.len()>MAX_TASK_BYTES{return Err("Plugin task input exceeds limit".into())}
    if unsafe{libc::geteuid()}==0{return Err("Restricted worker refuses root".into())}
    let trusted=|p:&Path,root_only:bool|->Result<()>{
        if !p.is_absolute(){return Err("Absolute executable required".into())}
        let m=fs::symlink_metadata(p)?;
        if !m.is_file()||m.mode()&0o022!=0||m.mode()&0o6000!=0||
            (m.uid()!=0&&(root_only||m.uid()!=unsafe{libc::geteuid()})){
            return Err("Untrusted worker executable".into())
        }
        Ok(())
    };
    let sandbox=Path::new("/usr/bin/bwrap");
    trusted(sandbox,true)?;
    trusted(host,false)?;
    // Re-check the current policy, including publisher and package revocation,
    // just before creating the private worker inputs. No caller path comes
    // from the plugin or a remote task body.
    lease.revalidate(&lease.reload_policy()?)?;
    let staging=tempfile::tempdir()?;
    fs::set_permissions(staging.path(),fs::Permissions::from_mode(0o700))?;
    let module=staging.path().join("plugin.so");
    let mut f=OpenOptions::new().create_new(true).write(true).mode(0o500).open(&module)?;
    f.write_all(&lease.verified().bytes)?;f.sync_all()?;drop(f);
    let incoming=staging.path().join("input");
    let mut f=OpenOptions::new().create_new(true).write(true).mode(0o600).open(&incoming)?;
    f.write_all(input)?;f.sync_all()?;drop(f);
    let outgoing=staging.path().join("output");
    let f=OpenOptions::new().create_new(true).write(true).mode(0o600).open(&outgoing)?;
    let mut cmd=Command::new(sandbox);
    cmd.env_clear().current_dir(staging.path())
        .args(["--unshare-all","--unshare-user","--unshare-net","--disable-userns","--die-with-parent","--new-session",
            "--cap-drop","ALL","--clearenv","--dir","/usr","--dir","/tmp"]);
    // Only system dynamic loader/library directories, not /usr/local, /etc,
    // /home, /run, /var, the installation tree or the host's /proc.
    for source in ["/lib","/lib64","/usr/lib","/usr/lib64"]{
        if Path::new(source).is_dir(){
            cmd.arg("--ro-bind").arg(fs::canonicalize(source)?).arg(source);
        }
    }
    cmd.arg("--ro-bind").arg(host).arg("/plugin-host")
        .arg("--ro-bind").arg(&module).arg("/plugin.so")
        .args(["--chdir","/tmp","--","/plugin-host","/plugin.so","--task"])
        .arg(role_code(lease.role())?.to_string())
        .stdin(Stdio::from(File::open(&incoming)?)).stdout(Stdio::from(f)).stderr(Stdio::null());
    // Limit output even if a hostile module bypasses the ABI and writes to
    // stdout directly. All descendants inherit these kernel resource limits.
    unsafe{
        cmd.pre_exec(||{
            for (resource,limit) in [(libc::RLIMIT_FSIZE,(MAX_TASK_BYTES+1) as libc::rlim_t),
                (libc::RLIMIT_AS,512*1024*1024),(libc::RLIMIT_CPU,5),(libc::RLIMIT_NOFILE,64),
                (libc::RLIMIT_CORE,0)]{
                let r=libc::rlimit{rlim_cur:limit,rlim_max:limit};
                if libc::setrlimit(resource,&r)!=0{return Err(std::io::Error::last_os_error())}
            }
            if libc::prctl(libc::PR_SET_NO_NEW_PRIVS,1,0,0,0)!=0{return Err(std::io::Error::last_os_error())}
            Ok(())
        });
    }
    lease.revalidate(&lease.reload_policy()?)?;
    let mut child=cmd.spawn()?;
    let deadline=Instant::now()+Duration::from_secs(8);
    loop{
        match child.try_wait(){
            Ok(Some(s)) if s.success()=>break,
            Ok(Some(_))=>return Err("Restricted plugin task failed".into()),
            Ok(None) if Instant::now()<deadline=>thread::sleep(Duration::from_millis(20)),
            _=>{let _=child.kill();let _=child.wait();return Err("Restricted plugin task timeout or wait failure".into())}
        }
    }
    let mut out=Vec::new();File::open(outgoing)?.take((MAX_TASK_BYTES+1) as u64).read_to_end(&mut out)?;
    if out.len()>MAX_TASK_BYTES{return Err("Plugin task output exceeds limit".into())}
    Ok(out)
}
#[cfg(not(target_os="linux"))]
pub fn run(_: &JobLease,_: &Path,_: &[u8])->Result<Vec<u8>>{
    Err("Restricted task worker not qualified on this OS".into())
}
