//! Ownership of the service's Windows objects.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::ptr;
use windows_sys::Win32::Foundation::{LocalFree, GENERIC_ALL, GENERIC_READ, GENERIC_WRITE};
use windows_sys::Win32::Security::Authorization::{
    GetSecurityInfo, SetSecurityInfo, SE_FILE_OBJECT,
};
use windows_sys::Win32::Security::{
    AddAccessAllowedAce, EqualSid, GetTokenInformation, InitializeAcl,
    InitializeSecurityDescriptor, SetSecurityDescriptorDacl, SetSecurityDescriptorOwner, TokenUser,
    ACL, ACL_REVISION, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    PROTECTED_DACL_SECURITY_INFORMATION, PSID, SECURITY_ATTRIBUTES, SECURITY_DESCRIPTOR,
    TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// The SID points into the token information buffer and is valid only during `use_sid`.
fn with_user<T>(use_sid: impl FnOnce(PSID) -> io::Result<T>) -> io::Result<T> {
    let mut token = ptr::null_mut();
    // TOKEN_USER followed by one SID (at most 68 bytes), aligned for a pointer.
    let mut buffer = [0usize; 32];
    let mut size = 0;
    // SAFETY: the current process is live. OpenProcessToken gives us one owned handle.
    // GetTokenInformation writes the structure and its SID into the supplied buffer.
    unsafe {
        check(OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY,
            &mut token,
        ))?;
        let token = OwnedHandle::from_raw_handle(token);
        check(GetTokenInformation(
            token.as_raw_handle(),
            TokenUser,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut size,
        ))?;
        use_sid((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid)
    }
}

fn require_user(owner: PSID) -> io::Result<()> {
    with_user(|user| {
        // SAFETY: both SIDs come from Windows and their backing buffers remain live.
        if !owner.is_null() && unsafe { EqualSid(user, owner) } != 0 {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "the file belongs to another user",
            ))
        }
    })
}

/// Inspect the same handle we read or write, including when taking over a stale lock.
pub(super) fn check_owner(file: &File) -> io::Result<()> {
    let mut descriptor = ptr::null_mut();
    let mut owner = ptr::null_mut();
    // SAFETY: the file is open and Windows returns the owner inside the allocated descriptor.
    unsafe {
        let error = GetSecurityInfo(
            file.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut descriptor,
        );
        if error != 0 {
            return Err(io::Error::from_raw_os_error(error as i32));
        }
        let result = require_user(owner);
        LocalFree(descriptor);
        result
    }
}

/// A single access-allowed entry for the process user, with no inherited entries.
fn with_acl<T>(apply: impl FnOnce(PSID, *mut ACL) -> io::Result<T>) -> io::Result<T> {
    with_user(|user| {
        let mut buffer = [0u32; 32];
        let acl = buffer.as_mut_ptr().cast();
        // SAFETY: the DWORD-aligned buffer holds the ACL, one ACE and the user's SID.
        unsafe {
            check(InitializeAcl(
                acl,
                size_of_val(&buffer) as u32,
                ACL_REVISION,
            ))?;
            check(AddAccessAllowedAce(acl, ACL_REVISION, GENERIC_ALL, user))?;
        }
        apply(user, acl)
    })
}

/// Opens `path` for writing, made where it is missing, with access for the process user alone.
/// While it is open, other processes may only do with it what `share` names.
pub(super) fn open(path: &Path, share: u32) -> io::Result<File> {
    const WRITE_DAC: u32 = 0x0004_0000;
    let file = OpenOptions::new()
        .write(true)
        .access_mode(GENERIC_READ | GENERIC_WRITE | WRITE_DAC)
        .create(true)
        .truncate(false)
        .share_mode(share)
        .open(path)?;
    protect_lock(&file)?;
    Ok(file)
}

/// Writes `text` to `path` through a file beside it, which nobody but the process user could open
/// at any time.
pub(super) fn write(path: &Path, text: &str) -> io::Result<()> {
    let stage = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = open(&stage, 0)?;
    let written = (file.set_len(0)).and_then(|()| file.write_all(text.as_bytes()));
    drop(file);
    written
        .and_then(|()| fs::rename(&stage, path))
        .inspect_err(|_| {
            let _ = fs::remove_file(&stage);
        })
}

pub(super) fn protect_lock(file: &File) -> io::Result<()> {
    check_owner(file)?;
    with_acl(|_, acl| {
        // SAFETY: the open file has WRITE_DAC and the ACL is live through SetSecurityInfo.
        let error = unsafe {
            SetSecurityInfo(
                file.as_raw_handle(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                ptr::null_mut(),
                ptr::null_mut(),
                acl,
                ptr::null_mut(),
            )
        };
        if error == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(error as i32))
        }
    })
}

pub(super) fn pipe<T>(create: impl FnOnce(&SECURITY_ATTRIBUTES) -> io::Result<T>) -> io::Result<T> {
    with_acl(|user, acl| {
        let mut descriptor = SECURITY_DESCRIPTOR::default();
        let security = (&raw mut descriptor).cast();
        // SAFETY: the absolute descriptor, ACL and SID outlive the synchronous create call.
        unsafe {
            check(InitializeSecurityDescriptor(security, 1))?;
            check(SetSecurityDescriptorOwner(security, user, 0))?;
            check(SetSecurityDescriptorDacl(security, 1, acl, 0))?;
        }
        create(&SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: security,
            bInheritHandle: 0,
        })
    })
}

#[cfg(test)]
pub(super) fn check_private(handle: &impl std::os::windows::io::AsRawHandle) {
    use std::ptr;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
    use windows_sys::Win32::Security::{
        EqualSid, GetAce, ACCESS_ALLOWED_ACE, DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    };
    let mut descriptor = ptr::null_mut();
    let mut owner = ptr::null_mut();
    let mut acl = ptr::null_mut();
    // SAFETY: the handle stays open. The descriptor owns the SID, DACL and ACE until LocalFree.
    unsafe {
        assert_eq!(
            GetSecurityInfo(
                handle.as_raw_handle(),
                SE_KERNEL_OBJECT,
                OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                &mut owner,
                ptr::null_mut(),
                &mut acl,
                ptr::null_mut(),
                &mut descriptor
            ),
            0
        );
        assert!(!acl.is_null() && !owner.is_null());
        let count = (*acl).AceCount;
        let mut ace = ptr::null_mut();
        assert_ne!(GetAce(acl, 0, &mut ace), 0);
        let allowed = ace.cast::<ACCESS_ALLOWED_ACE>();
        let kind = (*allowed).Header.AceType;
        let matches = EqualSid(owner, ptr::addr_of_mut!((*allowed).SidStart).cast());
        let user = require_user(owner);
        LocalFree(descriptor);
        assert_eq!(count, 1, "only the owning user may have access");
        assert_eq!(kind, 0, "an access-allowed ACE");
        assert_ne!(matches, 0);
        user.unwrap();
    }
}

#[test]
fn a_foreign_lock_owner_is_refused() {
    use windows_sys::Win32::Security::{CreateWellKnownSid, WinNullSid};
    let mut other = [0u32; 20];
    let mut size = size_of_val(&other) as u32;
    // SAFETY: a well-known SID needs no domain, and the buffer holds size bytes.
    let sid = other.as_mut_ptr().cast();
    assert_ne!(
        unsafe { CreateWellKnownSid(WinNullSid, std::ptr::null_mut(), sid, &mut size) },
        0
    );
    assert!(require_user(sid).is_err());
}
