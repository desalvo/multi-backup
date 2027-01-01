"""Build input for an AFS *test double* in an isolated copy of the Rust tree.

An unmodified module must continue to refuse an ordinary filesystem. A second,
non-distributable build still checks every descriptor via fstatfs, but requires
ramfs at the private fixture mount and accepts only our disposable cell. Its
results are not OpenAFS, PAG, ACL, transport or multi-client evidence.
"""

import sys
import tempfile
from pathlib import Path


def prepare(rust):
    repo = Path(__file__).resolve().parents[2]
    relative = Path("plugins/afs/src/lib.rs")
    target = rust / relative
    original = repo / "rust" / relative
    if (
        not rust.is_absolute()
        or rust.name != "rust"
        or target.resolve(strict=True) != target
        or target.is_relative_to(repo)
        or not target.is_file()
        or target.samefile(original)
        or target.stat().st_nlink != 1
        or target.read_bytes() != original.read_bytes()
    ):
        raise ValueError("A separate, unmodified disposable Rust copy is required")
    text = original.read_text()
    for before, after, count in [
        (
            "const AFS_MAGIC:u64=0x5346414f;",
            "const AFS_MAGIC:u64=0x5346414f; const LAB_RAMFS_MAGIC:u64=0x858458f6;",
            1,
        ),
        ("!=AFS_MAGIC", "!=LAB_RAMFS_MAGIC", 5),
        ('Path::new("/afs")', 'Path::new("/mnt/afs")', 2),
        (
            'path.starts_with("/afs")',
            'path.starts_with("/mnt/afs")||path.starts_with("/afs")',
            1,
        ),
        (
            'if p.provider!="afs"||p.access!=access',
            (
                'if p.cell!="qualification.invalid"||p.volume!="fixture"||p.volume_id!=42||'
                '!(p.mount==ro.join("fixture")||p.mount==rw.join("fixture"))||'
                'p.provider!="afs"||p.access!=access'
            ),
            1,
        ),
        (
            "fn execute(role:u32,body:&[u8])->Result<Value>{",
            (
                "fn execute(role:u32,body:&[u8])->Result<Value>{"
                'if serde_json::from_slice::<Value>(body)?.get("operation").is_some(){'
                'return Err("Only exact-file operations are supported by this laboratory build".into());}'
            ),
            1,
        ),
        (
            '"Actual OpenAFS filesystem required"',
            '"Lab-only ramfs fixture required"',
            1,
        ),
    ]:
        if text.count(before) != count:
            raise ValueError(
                "Review updated AFS checks before preparing the laboratory build"
            )
        text = text.replace(before, after)
    text += '\n#[no_mangle]pub extern "C" fn multi_backup_lab_ramfs_fixture()->u32{1}\n'
    with tempfile.NamedTemporaryFile(dir=target.parent, delete=False) as copy:
        copy.write(text.encode())
    Path(copy.name).replace(target)


if __name__ == "__main__":
    prepare(Path(sys.argv[1]))
