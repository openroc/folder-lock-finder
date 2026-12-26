//! Thin wrappers over the Windows APIs the scanner needs.

use std::ffi::c_void;
use std::path::Path;

use windows_sys::Wdk::Storage::FileSystem::{
    FileProcessIdsUsingFileInformation, NtQueryInformationFile,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_MORE_DATA, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, DELETE, FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::RestartManager::{
    RmEndSession, RmGetList, RmRegisterResources, RmStartSession, CCH_RM_SESSION_KEY,
    RM_PROCESS_INFO,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;

/// Encodes a string as a NUL terminated UTF-16 buffer.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Decodes a NUL terminated UTF-16 buffer.
fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn open(path: &[u16], access: u32, share: u32, backup_semantics: bool) -> HANDLE {
    unsafe {
        CreateFileW(
            path.as_ptr(),
            access,
            share,
            std::ptr::null(),
            OPEN_EXISTING,
            if backup_semantics {
                FILE_FLAG_BACKUP_SEMANTICS
            } else {
                0
            },
            std::ptr::null_mut(),
        )
    }
}

/// Outcome of asking the filesystem whether `path` could be deleted right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteProbe {
    /// Nothing stands in the way of deleting it.
    Open,
    /// `ERROR_SHARING_VIOLATION`: a process holds the path in a way that blocks deletion.
    Locked,
    /// `ERROR_ACCESS_DENIED`: we lack delete permission, so the state is unknown.
    Denied,
    /// Any other failure, e.g. the path disappeared.
    Failed(u32),
}

/// Probes whether `path` can currently be deleted.
///
/// Opening the path with `DELETE` access runs exactly the sharing check that
/// `DeleteFileW` / `RemoveDirectoryW` run, so a sharing violation means some
/// process is genuinely holding the path.
pub fn probe_delete(path: &Path, is_dir: bool) -> DeleteProbe {
    let w = wide(&path.to_string_lossy());
    let h = open(
        &w,
        DELETE,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        is_dir,
    );
    if h == INVALID_HANDLE_VALUE {
        match unsafe { GetLastError() } {
            32 => DeleteProbe::Locked,
            5 => DeleteProbe::Denied,
            e => DeleteProbe::Failed(e),
        }
    } else {
        unsafe { CloseHandle(h) };
        DeleteProbe::Open
    }
}

/// PIDs of every process that currently has `path` open.
///
/// This is a superset: processes that opened the path with sharing enabled and
/// therefore do not block deletion are included too.
pub fn pids_using_file(path: &Path, is_dir: bool) -> Vec<u32> {
    let w = wide(&path.to_string_lossy());
    let h = open(
        &w,
        FILE_READ_ATTRIBUTES,
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
        is_dir,
    );
    if h == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    let mut buf = vec![0u8; 4096];
    let mut iosb: IO_STATUS_BLOCK = unsafe { std::mem::zeroed() };
    let status = unsafe {
        NtQueryInformationFile(
            h,
            &mut iosb,
            buf.as_mut_ptr() as *mut c_void,
            buf.len() as u32,
            FileProcessIdsUsingFileInformation,
        )
    };
    unsafe { CloseHandle(h) };
    if status != 0 {
        return Vec::new();
    }
    // The buffer is laid out as [count, reserved, (pid, reserved) * count].
    let used = (iosb.Information as usize).min(buf.len());
    let words: Vec<u32> = buf[..used]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| u32::from_le_bytes(*c))
        .collect();
    let count = match words.first() {
        Some(&n) => n as usize,
        None => return Vec::new(),
    };
    let mut pids = Vec::with_capacity(count.min(words.len()));
    for i in 0..count {
        let idx = 2 + i * 2;
        match words.get(idx) {
            Some(&pid) if pid != 0 => pids.push(pid),
            _ => break,
        }
    }
    pids
}

/// A process that Restart Manager reports as blocking a file.
pub struct RmBlocker {
    pub pid: u32,
    pub app_name: String,
}

/// Asks Restart Manager which processes keep `path` from being deleted.
///
/// Restart Manager only understands files, and it reports exactly the processes
/// that prevent the file from being removed: processes that merely have it open
/// with sharing enabled are left out. Returns `None` when Restart Manager
/// cannot answer, e.g. because the path is a directory.
pub fn rm_blockers(path: &Path) -> Option<Vec<RmBlocker>> {
    let mut session: u32 = 0;
    let mut key = vec![0u16; (CCH_RM_SESSION_KEY + 1) as usize];
    unsafe {
        if RmStartSession(&mut session, 0, key.as_mut_ptr()) != 0 {
            return None;
        }
        let name = wide(&path.to_string_lossy());
        let files: [*const u16; 1] = [name.as_ptr()];
        let registered = RmRegisterResources(
            session,
            1,
            files.as_ptr(),
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
        );
        if registered != 0 {
            RmEndSession(session);
            return None;
        }
        let mut needed: u32 = 0;
        let mut got: u32 = 0;
        let mut reboot: u32 = 0;
        let mut infos: Vec<RM_PROCESS_INFO> = Vec::new();
        // The first call with a null buffer returns the required count; retry
        // if the process list grows between sizing and fetching.
        let err = loop {
            let err = RmGetList(
                session,
                &mut needed,
                &mut got,
                if infos.is_empty() {
                    std::ptr::null_mut()
                } else {
                    infos.as_mut_ptr()
                },
                &mut reboot,
            );
            if err != ERROR_MORE_DATA || (needed as usize) <= infos.len() {
                break err;
            }
            infos.resize(needed as usize, std::mem::zeroed());
            got = 0;
        };
        RmEndSession(session);
        if err != 0 {
            return None;
        }
        Some(
            infos
                .iter()
                .take(got as usize)
                .map(|info| RmBlocker {
                    pid: info.Process.dwProcessId,
                    app_name: from_wide(&info.strAppName),
                })
                .collect(),
        )
    }
}

/// Whether the current process runs with an elevated token.
pub fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut len = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut len,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}
