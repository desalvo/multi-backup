//! Read-only Windows spool checks. No shell, ACL edits or credential access.
//! Deliberately narrower than Windows effective access: every grant must be
//! an ordinary allow ACE for the process user, who must also own the object.
use super::Result;
use std::{
    ffi::c_void,
    fs::{self, File, OpenOptions},
    mem::{size_of, size_of_val},
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle},
    },
    path::Path,
    ptr::null_mut,
};

const DENIED: &str = "Unconfirmed private Windows copy";
const REPARSE: u32 = 0x400;
const READ_CONTROL: u32 = 0x20000;
const READ_ATTRIBUTES: u32 = 0x80;
const OPEN_REPARSE_POINT: u32 = 0x00200000;
const BACKUP_SEMANTICS: u32 = 0x02000000;
const SHARE_READ: u32 = 1;
const SHARE_WRITE: u32 = 2;

#[repr(C)]
#[derive(Default)]
struct FileInfo {
    attributes: u32,
    creation: [u32; 2],
    access: [u32; 2],
    write: [u32; 2],
    volume: u32,
    size_high: u32,
    size_low: u32,
    links: u32,
    index_high: u32,
    index_low: u32,
}

#[repr(C)]
#[derive(Default)]
struct BasicInfo {
    creation: i64,
    access: i64,
    write: i64,
    change: i64,
    attributes: u32,
}

type Ptr = *mut c_void;
#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> RawHandle;
    fn LocalFree(p: Ptr) -> Ptr;
    fn GetDriveTypeW(root: *const u16) -> u32;
    fn GetVolumeInformationByHandleW(
        h: RawHandle,
        label: *mut u16,
        len: u32,
        serial: *mut u32,
        max: *mut u32,
        flags: *mut u32,
        fs: *mut u16,
        capacity: u32,
    ) -> i32;
    fn GetFileInformationByHandle(h: RawHandle, data: *mut FileInfo) -> i32;
    fn GetFileInformationByHandleEx(
        h: RawHandle,
        class: i32,
        data: *mut BasicInfo,
        size: u32,
    ) -> i32;
}
#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(h: RawHandle, access: u32, out: *mut RawHandle) -> i32;
    fn GetTokenInformation(
        token: RawHandle,
        class: i32,
        data: Ptr,
        size: u32,
        used: *mut u32,
    ) -> i32;
    fn GetSecurityInfo(
        h: RawHandle,
        kind: i32,
        info: u32,
        owner: *mut Ptr,
        group: *mut Ptr,
        dacl: *mut Ptr,
        sacl: *mut Ptr,
        descriptor: *mut Ptr,
    ) -> u32;
    fn IsValidAcl(acl: Ptr) -> i32;
    fn GetAce(acl: Ptr, index: u32, ace: *mut Ptr) -> i32;
    fn IsValidSid(sid: Ptr) -> i32;
    fn EqualSid(a: Ptr, b: Ptr) -> i32;
}

struct Descriptor(Ptr);
impl Drop for Descriptor {
    fn drop(&mut self) {
        // SAFETY: sole owner of the GetSecurityInfo allocation.
        unsafe {
            LocalFree(self.0);
        }
    }
}

fn private_acl(file: &File) -> Result<()> {
    let mut token = null_mut();
    let mut used = 0;
    // TOKEN_USER and the SID it references fit here. Never retry a failed query
    // with an unbounded allocation. usize alignment covers SID_AND_ATTRIBUTES.
    let mut user = [0usize; 64];
    let (mut owner, mut acl, mut raw) = (null_mut(), null_mut(), null_mut());
    // SAFETY: TOKEN_QUERY, TokenUser, SE_FILE_OBJECT and OWNER|DACL. All output
    // buffers live through their uses. The token handle is acquired exactly once.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), 8, &mut token) == 0 {
            return Err(DENIED);
        }
        let token = OwnedHandle::from_raw_handle(token);
        if GetTokenInformation(
            token.as_raw_handle(),
            1,
            user.as_mut_ptr().cast(),
            size_of_val(&user) as u32,
            &mut used,
        ) == 0
            || (used as usize) < size_of::<Ptr>()
        {
            return Err(DENIED);
        }
        let sid = user.as_ptr().cast::<Ptr>().read();
        if sid.is_null() || IsValidSid(sid) == 0 {
            return Err(DENIED);
        }
        if GetSecurityInfo(
            file.as_raw_handle(),
            1,
            5,
            &mut owner,
            null_mut(),
            &mut acl,
            null_mut(),
            &mut raw,
        ) != 0
            || raw.is_null()
        {
            return Err(DENIED);
        }
        let _descriptor = Descriptor(raw);
        // Owner and ACL borrow the descriptor. Null DACL would allow everyone.
        if owner.is_null()
            || IsValidSid(owner) == 0
            || EqualSid(owner, sid) == 0
            || acl.is_null()
            || IsValidAcl(acl) == 0
        {
            return Err(DENIED);
        }
        // ACL.AceCount is the WORD at offset 4 in a valid ACL.
        let count = acl.cast::<u8>().add(4).cast::<u16>().read_unaligned();
        if !(1..=64).contains(&count) {
            return Err(DENIED);
        }
        for index in 0..u32::from(count) {
            let mut ace = null_mut();
            if GetAce(acl, index, &mut ace) == 0 || ace.is_null() {
                return Err(DENIED);
            }
            // ACCESS_ALLOWED_ACE: 4-byte header, 4-byte mask, then a SID.
            // Check the minimum SID header and subauthority array before Win32.
            let p = ace.cast::<u8>();
            let len = usize::from(p.add(2).cast::<u16>().read_unaligned());
            if *p != 0 || len < 16 || *p.add(1) & !0x1f != 0 {
                return Err(DENIED);
            }
            let trustee = p.add(8);
            if 16 + 4 * usize::from(*trustee.add(1)) > len
                || IsValidSid(trustee.cast()) == 0
                || EqualSid(trustee.cast(), sid) == 0
            {
                return Err(DENIED);
            }
        }
    }
    Ok(())
}

#[derive(PartialEq, Eq, Clone, Copy)]
struct Identity(u32, u32, u32);
#[derive(PartialEq, Eq)]
struct Stamp {
    id: Identity,
    size: u64,
    change: i64,
    write: i64,
}

fn inspect(file: &File, dir: bool) -> Result<Stamp> {
    let mut info = FileInfo::default();
    let mut basic = BasicInfo::default();
    // SAFETY: both synchronous calls receive correctly sized repr(C) records.
    unsafe {
        if GetFileInformationByHandle(file.as_raw_handle(), &mut info) == 0
            || GetFileInformationByHandleEx(
                file.as_raw_handle(),
                0,
                &mut basic,
                size_of::<BasicInfo>() as u32,
            ) == 0
        {
            return Err(DENIED);
        }
    }
    if (info.attributes | basic.attributes) & REPARSE != 0
        || (info.attributes & 0x10 != 0) != dir
        || (!dir && info.links != 1)
        || (info.index_low == 0 && info.index_high == 0)
    {
        return Err(DENIED);
    }
    private_acl(file)?;
    Ok(Stamp {
        id: Identity(info.volume, info.index_high, info.index_low),
        size: (u64::from(info.size_high) << 32) | u64::from(info.size_low),
        change: basic.change,
        write: basic.write,
    })
}

fn local_path(path: &Path) -> Result<()> {
    let text = path.to_str().ok_or(DENIED)?;
    let bytes = text.as_bytes();
    if bytes.len() < 4
        || !bytes[0].is_ascii_alphabetic()
        || &bytes[1..3] != b":\\"
        || text[3..].contains([':', '/', '\0'])
        || text[3..]
            .split('\\')
            .any(|p| p.is_empty() || p.ends_with([' ', '.']) || p.chars().any(char::is_control))
    {
        return Err(DENIED);
    }
    let drive = [u16::from(bytes[0]), 58, 92, 0];
    // SAFETY: NUL-terminated drive root, DRIVE_FIXED only.
    if unsafe { GetDriveTypeW(drive.as_ptr()) } != 3 {
        return Err(DENIED);
    }
    Ok(())
}

fn canonical(path: &Path) -> Result<()> {
    let mut expected: Vec<u16> = r"\\?\".encode_utf16().collect();
    expected.extend(path.as_os_str().encode_wide());
    if !fs::canonicalize(path)
        .map_err(|_| DENIED)?
        .as_os_str()
        .encode_wide()
        .eq(expected)
    {
        return Err(DENIED);
    }
    Ok(())
}

fn open(path: &Path, dir: bool) -> Result<File> {
    let mut opts = OpenOptions::new();
    opts.custom_flags(OPEN_REPARSE_POINT | if dir { BACKUP_SEMANTICS } else { 0 });
    if dir {
        opts.access_mode(READ_CONTROL | READ_ATTRIBUTES)
            .share_mode(SHARE_READ | SHARE_WRITE);
    } else {
        opts.read(true).share_mode(SHARE_READ);
    }
    opts.open(path).map_err(|_| DENIED)
}

fn ntfs(directory: &File) -> Result<()> {
    let mut fs = [0u16; 32];
    // SAFETY: optional outputs are null. The filesystem name length is in WCHARs.
    let ok = unsafe {
        GetVolumeInformationByHandleW(
            directory.as_raw_handle(),
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            fs.as_mut_ptr(),
            fs.len() as u32,
        )
    };
    if ok == 0 || fs[..5] != [78, 84, 70, 83, 0] {
        return Err(DENIED);
    }
    Ok(())
}

pub(super) struct Guard {
    parents: Vec<File>,
    root: Identity,
    original: Stamp,
}

impl Guard {
    pub(super) fn acquire(path: &Path) -> Result<(Self, File)> {
        let dir = path.parent().ok_or(DENIED)?;
        local_path(path)?;
        local_path(dir)?;
        let mut parents = Vec::new();
        let paths: Vec<_> = dir.ancestors().collect();
        if paths.len() > 64 {
            return Err(DENIED);
        }
        for part in paths.into_iter().rev().skip(1) {
            let file = open(part, true)?;
            if file.metadata().map_err(|_| DENIED)?.file_attributes() & REPARSE != 0 {
                return Err(DENIED);
            }
            parents.push(file);
        }
        let directory = parents.last().ok_or(DENIED)?;
        ntfs(directory)?;
        let root = inspect(directory, true)?.id;
        canonical(dir)?;
        let file = open(path, false)?;
        let original = inspect(&file, false)?;
        canonical(path)?;
        if root.0 != original.id.0 {
            return Err(DENIED);
        }
        Ok((
            Self {
                parents,
                root,
                original,
            },
            file,
        ))
    }

    pub(super) fn check(&self, path: &Path, file: &File) -> Result<()> {
        let directory = self.parents.last().ok_or(DENIED)?;
        if inspect(directory, true)?.id != self.root || inspect(file, false)? != self.original {
            return Err(DENIED);
        }
        let (current, _) = Self::acquire(path)?;
        if current.root != self.root || current.original != self.original {
            return Err(DENIED);
        }
        Ok(())
    }

    pub(super) fn same(&self, other: &Self) -> bool {
        self.root == other.root || self.original.id == other.original.id
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn win32_records_match_native_layout() {
        assert_eq!(size_of::<FileInfo>(), 52);
        assert_eq!(size_of::<BasicInfo>(), 40);
    }

    #[test]
    fn refuse_remote_paths_streams_and_noncanonical_components() {
        for value in [
            r"relative\pending.age",
            r"\\host\share\file",
            r"\\?\C:\spool\file",
            r"\\.\PhysicalDrive0",
            r"C:\spool\file.age:other",
            r"C:\a\..\file",
            r"C:\a.\file",
            r"C:\a \file",
            r"C:\\a\file",
            r"C:/a/file",
        ] {
            assert!(local_path(Path::new(value)).is_err());
        }
    }
}
