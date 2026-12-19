//! Windows App Execution Aliases can start outside the caller's job. Follow the
//! Windows parent links while the job still holds the shell, then let the job
//! terminate its own members as usual.

use std::collections::{HashMap, HashSet};
use std::mem::size_of;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_MORE_DATA, FILETIME, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::JobObjects::{
    IsProcessInJob, JobObjectBasicProcessIdList, QueryInformationJobObject,
};
use windows_sys::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows_sys::Win32::System::Threading::{
    OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
};

use super::super::process;

/// JOBOBJECT_BASIC_PROCESS_ID_LIST is two DWORD counts followed by pointer-sized IDs.
fn members(job: HANDLE) -> HashSet<u32> {
    let mut list = vec![0usize; 32];
    loop {
        let mut written = 0;
        // SAFETY: the job is held open by the caller. The buffer is pointer-aligned.
        let ok = unsafe {
            QueryInformationJobObject(
                job,
                JobObjectBasicProcessIdList,
                list.as_mut_ptr().cast(),
                (list.len() * size_of::<usize>()) as u32,
                &mut written,
            )
        };
        if ok != 0 {
            list.truncate(written as usize / size_of::<usize>());
            return list
                .into_iter()
                .skip(8 / size_of::<usize>())
                .map(|pid| pid as u32)
                .collect();
        }
        // SAFETY: reads this thread's last error from the query.
        if unsafe { GetLastError() } != ERROR_MORE_DATA {
            return HashSet::new();
        }
        list.resize(list.len() * 2, 0);
    }
}

fn open(pid: u32, access: u32) -> Option<OwnedHandle> {
    // SAFETY: OpenProcess returns null or a new handle owned by the caller.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | access, 0, pid) };
    (!handle.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(handle) })
}

pub(super) fn end_outside_job(job: HANDLE) {
    let members = members(job);
    if members.is_empty() {
        return;
    }
    let Some((mut children, before)) = snapshot() else {
        return;
    };
    let mut pending = Vec::new();
    for &pid in &members {
        let Some(handle) = open(pid, 0) else { continue };
        let mut inside = 0;
        // SAFETY: both handles are open. Recheck the PID still names a job member.
        if unsafe { IsProcessInJob(handle.as_raw_handle(), job, &mut inside) } != 0 && inside != 0 {
            if let Some(start) = process::started(pid) {
                pending.push((pid, start));
            }
        }
    }
    let mut outside = Vec::new();
    while let Some((parent, start)) = pending.pop() {
        for pid in children.remove(&parent).unwrap_or_default() {
            if members.contains(&pid) {
                continue;
            }
            let Some(handle) = open(pid, PROCESS_TERMINATE) else {
                continue;
            };
            // Pin each target before checking its creation time. Reject stale parent
            // links and PIDs reused since the snapshot. Never terminate by PID alone.
            if let Some(created) = process::started(pid).filter(|t| (start..=before).contains(t)) {
                pending.push((pid, created));
                outside.push(handle);
            }
        }
    }
    for handle in outside.iter().rev() {
        // SAFETY: this is the same process handle checked above.
        unsafe { TerminateProcess(handle.as_raw_handle(), 1) };
    }
}

fn snapshot() -> Option<(HashMap<u32, Vec<u32>>, u64)> {
    let mut time = FILETIME::default();
    // SAFETY: time is writable, and a process snapshot takes no process ID.
    let snapshot = unsafe {
        GetSystemTimeAsFileTime(&mut time);
        CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    };
    if snapshot == INVALID_HANDLE_VALUE {
        return None;
    }
    let before = (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime);
    let mut children = HashMap::<u32, Vec<u32>>::new();
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: the snapshot is owned here and the entry carries its size.
    unsafe {
        let snapshot = OwnedHandle::from_raw_handle(snapshot);
        let mut more = Process32FirstW(snapshot.as_raw_handle(), &mut entry);
        while more != 0 {
            children
                .entry(entry.th32ParentProcessID)
                .or_default()
                .push(entry.th32ProcessID);
            more = Process32NextW(snapshot.as_raw_handle(), &mut entry);
        }
    }

    Some((children, before))
}
