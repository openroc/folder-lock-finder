//! Writing to the console of the parent process.
//!
//! The release build is a windowed program and therefore has no console of its
//! own. When it is started from a command prompt it attaches to the console of
//! the parent process and writes its report there.

use std::ptr;

use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, WriteFile, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows_sys::Win32::System::Console::{
    AttachConsole, GetConsoleMode, GetStdHandle, SetStdHandle, WriteConsoleW,
    ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
};

/// The standard output of the process.
pub const STDOUT: u32 = STD_OUTPUT_HANDLE;
/// The standard error of the process.
pub const STDERR: u32 = STD_ERROR_HANDLE;

/// Attaches to the console of the parent process, if there is one.
///
/// Failing to attach is not an error: the program may simply have been started
/// without a console, in which case the report goes nowhere.
pub fn attach() {
    unsafe {
        // Fails with ERROR_ACCESS_DENIED when a console is already attached,
        // which is the case for the debug build.
        AttachConsole(ATTACH_PARENT_PROCESS);
        for handle in [STDOUT, STDERR] {
            let current = GetStdHandle(handle);
            if current.is_null() || current == INVALID_HANDLE_VALUE {
                let console = open_console();
                if !console.is_null() && console != INVALID_HANDLE_VALUE {
                    SetStdHandle(handle, console);
                }
            }
        }
    }
}

/// Writes text to one of the standard handles.
///
/// A real console is written to as UTF-16, so that Windows can convert the
/// text to whatever code page the console uses. A file or a pipe receives the
/// UTF-8 bytes.
pub fn write(handle: u32, text: &str) {
    unsafe {
        let handle = GetStdHandle(handle);
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return;
        }
        let mut mode = 0u32;
        if GetConsoleMode(handle, &mut mode) != 0 {
            let wide: Vec<u16> = text.encode_utf16().collect();
            let mut written = 0u32;
            WriteConsoleW(
                handle,
                wide.as_ptr(),
                wide.len() as u32,
                &mut written,
                ptr::null_mut(),
            );
            return;
        }
        let bytes = text.as_bytes();
        let mut written = 0u32;
        WriteFile(
            handle,
            bytes.as_ptr(),
            bytes.len() as u32,
            &mut written,
            ptr::null_mut(),
        );
    }
}

/// Opens the console of the parent process for writing.
unsafe fn open_console() -> HANDLE {
    let name: Vec<u16> = "CONOUT$".encode_utf16().chain(std::iter::once(0)).collect();
    CreateFileW(
        name.as_ptr(),
        GENERIC_READ | GENERIC_WRITE,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        ptr::null(),
        OPEN_EXISTING,
        FILE_ATTRIBUTE_NORMAL,
        ptr::null_mut(),
    )
}
