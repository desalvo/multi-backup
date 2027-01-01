// Included only in the throw-away FC module, never compiled into a product.
mod lab {
    use super::*;

    pub(super) fn scsi_name(path: &str) -> Res<&'static str> {
        if !Path::new(path).ends_with("reader/sdz") && !Path::new(path).ends_with("writer/sdz") {
            return Err("Expected a named private FC lab image".into());
        }
        // Only exercise the native name parser. This string is never opened.
        device_name("/dev/sdz")
    }

    pub(super) fn image(snapshot: &Snapshot, read_only: bool) -> Res<PathBuf> {
        let path = Path::new(&snapshot.device);
        let root = path.parent().ok_or("Missing image parent")?;
        let view = if read_only { "reader" } else { "writer" };
        let mode = if read_only { "ro" } else { "rw" };
        let meta = fs::symlink_metadata(path)?;
        if !root.ends_with(view)
            || !path.is_absolute()
            || path.canonicalize()? != path
            || !meta.is_file()
            || meta.len() != snapshot.bytes
            || meta.nlink() != 1
            || meta.uid() != unsafe { libc::geteuid() }
            || meta.mode() & 0o077 != 0
        {
            return Err("Private FC image identity differs".into());
        }
        let mounts = fs::read_to_string("/proc/self/mountinfo")?;
        let mut count = 0;
        for line in mounts.lines() {
            let (left, right) = line.split_once(" - ").ok_or("Missing mount record")?;
            let a: Vec<_> = left.split_whitespace().collect();
            let b: Vec<_> = right.split_whitespace().collect();
            if a.len() >= 6 && Some(a[4]) == root.to_str() {
                count += 1;
                if b.len() < 3 || b[0] != "tmpfs" || b[1] != "mb-qualification-fc"
                    || a[3] != "/" || a[2] != device_id(meta.dev())
                    || ![mode, "nodev", "nosuid", "noexec"].iter()
                        .all(|flag| a[5].split(',').any(|v| v == *flag))
                {
                    return Err("Wrong FC lab mount".into());
                }
            }
        }
        if count != 1 {
            return Err("Missing or ambiguous FC lab mount".into());
        }
        Ok(root.join(format!("model-{view}")))
    }

    fn device_id(dev: u64) -> String {
        format!("{}:{}", libc::major(dev), libc::minor(dev))
    }

    pub(super) fn attest(s: &Snapshot, opened: &File, read_only: bool) -> Res<String> {
        let model = image(s, read_only)?;
        let dev = topology_mode(s, &model, read_only, false)?;
        let m = opened.metadata()?;
        let named = fs::symlink_metadata(&s.device)?;
        if !m.is_file() || !named.is_file() || m.dev() != named.dev() || m.ino() != named.ino()
            || m.len() != s.bytes || dev != device_id(m.dev())
        {
            return Err("FC image descriptor changed".into());
        }
        Ok(dev)
    }
}
