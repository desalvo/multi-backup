"""Produce non-distributable storage test modules in a separate Rust workspace.

Keep native dispatch, profile/role validation, encryption, descriptor checks,
readback, and restore intact. Model the vendor mount and SAN hardware boundaries
explicitly. These builds cannot operate on genuine FC devices or vendor mounts.
No mount identity is injected into /proc, /sys, findmnt or the production tree.
"""

import sys
import tempfile
from pathlib import Path


def once(source, before, after):
    if source.count(before) != 1:
        raise ValueError(f"review changed storage boundary {before!r}")
    return source.replace(before, after)


def mounted(source):
    # The native profile describes the modeled endpoint. Only the local transport
    # is observed. Its source is provider-specific and its exact ID is mandatory.
    source = once(source, "struct Profile{", "struct Profile{lab_model_options:String,")
    source = once(
        source,
        'if p.provider=="dcache"&&!dcache_mount_options(opts){',
        """let model=(p.provider.as_str(),p.fs_type.as_str(),p.source.as_str());
        if !matches!(model,
            ("beegfs","beegfs","beegfs-lab") |
            ("daos","fuse.daos","dfuse") |
            ("dcache","nfs4","door.example.invalid:/pnfs/lab") |
            ("gpfs","nfs4","ces.example.invalid:/lab") |
            ("orangefs","pvfs2","tcp://orange.example.invalid:3334/lab") |
            ("xrootd","fuse.eosxd","eos.example.invalid:/eos/data")) {
            return Err("Wrong modeled storage endpoint".into());
        }
        if p.expected_mount_id.is_none() || p.access.is_none() ||
            !["nosuid","nodev","noexec"].iter().all(|flag|opts.split(',').any(|v|v==*flag)){
            return Err("Missing private storage fixture mount".into());
        }
        let lab_source=format!("mb-qualification-{}",p.provider);
        if p.provider=="dcache"&&!dcache_mount_options(&p.lab_model_options){""",
    )
    source = once(source, "Some(p.source.as_str())", "Some(lab_source.as_str())")
    return once(source, "Some(p.fs_type.as_str())", 'Some("tmpfs")')


def fc_snapshot(source):
    # Keep the real topology parser. It reads a model directory on the same
    # private tmpfs as the actual, regular, sector-aligned image.
    source = once(
        source,
        "device_name(&self.device)?;",
        "lab::scsi_name(&self.device)?;",
    )
    source = once(
        source,
        "let name=device_name(&s.device)?;",
        "let name=lab::scsi_name(&s.device)?;",
    )
    source = once(
        source,
        """    if !fs::symlink_metadata(&s.device)?.file_type().is_block_device(){
        return Err("Expected genuine block device before open".into());
    }""",
        "    lab::image(s,true)?;",
    )
    source = once(
        source,
        """    let sys_dev=topology_mode(s,Path::new("/sys"),true,false)?;
    let m=opened.metadata()?;let current=fs::symlink_metadata(&s.device)?;
    if !m.file_type().is_block_device()||!current.file_type().is_block_device()||m.rdev()!=current.rdev()||
       sys_dev!=format!("{}:{}",libc::major(m.rdev()),libc::minor(m.rdev())){
        return Err("FC block descriptor identity changed".into());
    }""",
        "    lab::attest(s,opened,true)?;",
    )
    return (
        once(
            source,
            """        let dev=topology_mode(&s,Path::new("/sys"),read_only,allow_holder)?;
        let m=fs::symlink_metadata(&self.device)?;
        if !m.file_type().is_block_device()||dev!=format!("{}:{}",libc::major(m.rdev()),libc::minor(m.rdev())){
            return Err("FC block node differs from attested kernel identity".into());
        }
        Ok((device_name(&self.device)?.into(),dev))""",
            """        if allow_holder||read_only{return Err("Unsupported FC fixture mode".into());}
        lab::image(&s,false)?;
        let file=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(&s.device)?;
        let dev=lab::attest(&s,&file,false)?;
        Ok((lab::scsi_name(&self.device)?.into(),dev))""",
        )
        + "\n"
        + Path(__file__).with_name("storage-fc.rs").read_text()
    )


def fc_archive(source):
    return once(
        source,
        'matches!(b[0],"ext4"|"xfs")',
        """b[0]=="tmpfs"&&b[1]=="mb-qualification-fc"&&
            ["nosuid","nodev","noexec"].iter().all(|flag|a[5].split(',').any(|v|v==*flag))""",
    )


def fc_adapter(source):
    source = once(
        source,
        "return raw_restore(id,body);",
        'return Err("Raw restoration is forbidden in a storage fixture".into());',
    )
    return once(
        source,
        "if p.provider()!=id{",
        """if !matches!(&p.device,block_archive::Device::Fc{device}
            if Path::new(&device.device).parent()==Some(p.mountpoint.as_path())) || p.provider()!=id{""",
    )


ADAPTERS = {
    "mounted-file-common/adapter.rs": mounted,
    "san-common/fc_snapshot.rs": fc_snapshot,
    "san-common/block_archive.rs": fc_archive,
    "san-common/adapter.rs": fc_adapter,
}


def prepare(rust):
    repo = Path(__file__).resolve().parents[2]
    replacements = {}
    for relative, adapt in ADAPTERS.items():
        path = rust / "plugins" / relative
        original = repo / "rust" / "plugins" / relative
        if (
            not rust.is_absolute()
            or rust.name != "rust"
            or path.resolve(strict=True) != path
            or path.is_relative_to(repo)
            or not path.is_file()
            or path.stat().st_nlink != 1
            or path.samefile(original)
            or path.read_bytes() != original.read_bytes()
        ):
            raise ValueError(
                "a disposable, separate, unmodified Rust workspace is required"
            )
        replacements[path] = adapt(original.read_text())
    for path, replacement in replacements.items():
        with tempfile.NamedTemporaryFile("w", dir=path.parent, delete=False) as tmp:
            tmp.write(replacement)
        Path(tmp.name).replace(path)


if __name__ == "__main__":
    prepare(Path(sys.argv[1]))
