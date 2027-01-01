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
    InitializeSecurityDescriptor, SetSecurityDescriptorDacl, SetSecurityDescriptorOwner,
    TokenOwner, TokenUser, ACL, ACL_REVISION, DACL_SECURITY_INFORMATION,
    OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION, PSID, SECURITY_ATTRIBUTES,
    SECURITY_DESCRIPTOR, TOKEN_INFORMATION_CLASS, TOKEN_OWNER, TOKEN_QUERY, TOKEN_USER,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Gives `read` what the process token says of `class`: a structure and the SID it points to,
/// which are valid only during the call.
fn with_token<T>(
    class: TOKEN_INFORMATION_CLASS,
    read: impl FnOnce(*const usize) -> io::Result<T>,
) -> io::Result<T> {
    let mut token = ptr::null_mut();
    // A structure of one or two pointers and one SID (at most 68 bytes), aligned for a pointer.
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
            class,
            buffer.as_mut_ptr().cast(),
            size_of_val(&buffer) as u32,
            &mut size,
        ))?;
    }
    read(buffer.as_ptr())
}

fn with_user<T>(use_sid: impl FnOnce(PSID) -> io::Result<T>) -> io::Result<T> {
    // SAFETY: Windows writes a TOKEN_USER for this class.
    with_token(TokenUser, |token| {
        use_sid(unsafe { (*token.cast::<TOKEN_USER>()).User.Sid })
    })
}

/// The owner that Windows gives to what this process makes: the user, or the group Administrators
/// when the process runs as an administrator.
fn with_default_owner<T>(use_sid: impl FnOnce(PSID) -> io::Result<T>) -> io::Result<T> {
    // SAFETY: Windows writes a TOKEN_OWNER for this class.
    with_token(TokenOwner, |token| {
        use_sid(unsafe { (*token.cast::<TOKEN_OWNER>()).Owner })
    })
}

fn equal(one: PSID, other: PSID) -> bool {
    // SAFETY: both SIDs come from Windows and their backing buffers remain live.
    !one.is_null() && !other.is_null() && unsafe { EqualSid(one, other) } != 0
}

fn require_user(owner: PSID) -> io::Result<()> {
    with_user(|user| match equal(user, owner) {
        true => Ok(()),
        false => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the file belongs to another user",
        )),
    })
}

/// Whether what this process makes belongs to somebody else than its user at first.
fn makes_for_another() -> io::Result<bool> {
    with_user(|user| with_default_owner(|owner| Ok(!equal(user, owner))))
}

/// Inspect the same handle we read or write, including when taking over a stale lock.
pub(super) fn check_owner(file: &File) -> io::Result<()> {
    with_owner(file, require_user)
}

/// The SID is valid only during `use_sid`.
fn with_owner<T>(file: &File, use_sid: impl FnOnce(PSID) -> io::Result<T>) -> io::Result<T> {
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
        let result = use_sid(owner);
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
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).share_mode(share);
    open_as(&mut options, path)
}

/// Makes the new file `path`, with access for the process user alone.
pub(super) fn create_new(path: &Path) -> io::Result<File> {
    open_as(OpenOptions::new().create_new(true), path)
}

fn open_as(options: &mut OpenOptions, path: &Path) -> io::Result<File> {
    const WRITE_DAC: u32 = 0x0004_0000;
    const WRITE_OWNER: u32 = 0x0008_0000;
    // A user may lack the right to change the owner, and needs it only as an administrator.
    let owner = if makes_for_another()? { WRITE_OWNER } else { 0 };
    let file = options
        .write(true)
        .access_mode(GENERIC_READ | GENERIC_WRITE | WRITE_DAC | owner)
        .open(path)?;
    protect(&file)?;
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

/// Whether `user` becomes the owner of a file of `owner`. `default` owns what this process makes:
/// for an administrator, that is a group, and only a file of that group is taken over.
fn takes_over(owner: PSID, user: PSID, default: PSID) -> bool {
    !equal(user, default) && equal(owner, default)
}

/// Gives `file` to the process user alone. It must belong to that user, or be one that
/// [`takes_over`] names.
fn protect(file: &File) -> io::Result<()> {
    let taken = with_owner(file, |owner| {
        with_user(|user| with_default_owner(|default| Ok(takes_over(owner, user, default))))
    })?;
    if !taken {
        check_owner(file)?;
    }
    let owner_too = if taken { OWNER_SECURITY_INFORMATION } else { 0 };
    with_acl(|user, acl| {
        // SAFETY: the open file has the rights it was opened with in open_as. The SID and the ACL
        // are live through SetSecurityInfo.
        let error = unsafe {
            SetSecurityInfo(
                file.as_raw_handle(),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION | owner_too,
                if taken { user } else { ptr::null_mut() },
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

/// A process that runs as an administrator makes its files for the group Administrators.
#[test]
fn a_file_of_this_process_becomes_the_users_own() {
    let scratch = crate::adapters::output::profile::tests::Scratch::new("private-owner");
    let path = scratch.0.join("daemon.lock");
    fs::write(&path, "left").unwrap();
    let file = open(&path, 0).unwrap();
    check_private(&file);
    drop(file);
    check_owner(&File::open(&path).unwrap()).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "left");
    check_private(&create_new(&scratch.0.join("new")).unwrap());
}

#[cfg(test)]
fn well_known(kind: windows_sys::Win32::Security::WELL_KNOWN_SID_TYPE) -> [u32; 20] {
    use windows_sys::Win32::Security::CreateWellKnownSid;
    let mut sid = [0u32; 20];
    let mut size = size_of_val(&sid) as u32;
    // SAFETY: these well-known SIDs need no domain, and the buffer holds size bytes.
    let made =
        unsafe { CreateWellKnownSid(kind, ptr::null_mut(), sid.as_mut_ptr().cast(), &mut size) };
    assert_ne!(made, 0);
    sid
}

#[test]
fn a_foreign_lock_owner_is_refused() {
    use windows_sys::Win32::Security::WinNullSid;
    assert!(require_user(well_known(WinNullSid).as_mut_ptr().cast()).is_err());
}

#[test]
fn only_a_file_of_an_administrators_own_group_is_taken_over() {
    use windows_sys::Win32::Security::{
        WinBuiltinAdministratorsSid, WinLocalServiceSid, WinLocalSystemSid,
    };
    let takes_over = |owner, user, default| {
        let [mut owner, mut user, mut default] = [owner, user, default].map(well_known);
        takes_over(
            owner.as_mut_ptr().cast(),
            user.as_mut_ptr().cast(),
            default.as_mut_ptr().cast(),
        )
    };
    let (user, other) = (WinLocalServiceSid, WinLocalSystemSid);
    let group = WinBuiltinAdministratorsSid;
    assert!(takes_over(group, user, group));
    assert!(!takes_over(user, user, group));
    assert!(!takes_over(other, user, group));
    // Without an administrator's token, the user owns what the process makes.
    for owner in [user, other, group] {
        assert!(!takes_over(owner, user, user));
    }
}
