//! The programs with a window on the screen.

use std::{collections::HashSet, process::id};

use model::Process;
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM},
        Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        UI::WindowsAndMessaging::{EnumWindows, GW_OWNER, GetWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible},
    },
    core::BOOL,
};

use crate::process;

/// Each program that shows a titled window, front to back, but this one (blocking).
pub fn windows() -> Vec<Process> {
    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the list below, alive for the whole enumeration.
        unsafe { &mut *(found as *mut Vec<HWND>) }.push(window);
        1
    }
    let mut found: Vec<HWND> = Vec::new();
    // SAFETY: `found` outlives the enumeration, which calls `each` synchronously.
    unsafe { EnumWindows(Some(each), (&raw mut found) as LPARAM) };
    let mut seen = HashSet::from([id()]);
    let shown = found.into_iter().filter(|&window| shows(window)).filter_map(|window| {
        let mut pid = 0;
        // SAFETY: `pid` outlives the call; a gone window names none.
        unsafe { GetWindowThreadProcessId(window, &mut pid) };
        // Asked of our own window, the title would wait for the thread that draws it.
        (!seen.contains(&pid) && titled(window) && seen.insert(pid)).then(|| process::of(pid)).flatten()
    });
    shown.collect()
}

/// Whether the user sees `window` as one of its own: a store app's in the background is visible but cloaked.
fn shows(window: HWND) -> bool {
    let mut cloaked = 0u32;
    // SAFETY: plain queries on a window Windows named; `cloaked` outlives the call, and stays 0 where it cannot be asked.
    unsafe {
        DwmGetWindowAttribute(window, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
        IsWindowVisible(window) != 0 && GetWindow(window, GW_OWNER).is_null() && cloaked == 0
    }
}

fn titled(window: HWND) -> bool {
    let mut text = [0u16; 2];
    // SAFETY: `text` is valid for the length passed.
    unsafe { GetWindowTextW(window, text.as_mut_ptr(), text.len() as i32) > 0 }
}
