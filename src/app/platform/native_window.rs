//! Le handle natif de la fenêtre principale : les contrôles média du système (SMTC sous
//! Windows) en ont besoin. karbon-ui ne le fournit pas : sous Windows, il est cherché parmi
//! les fenêtres du processus.

use std::sync::atomic::{AtomicIsize, Ordering};

static MAIN: AtomicIsize = AtomicIsize::new(0);

/// Le handle natif de la fenêtre principale, s'il est connu (fenêtre affichée).
pub fn main() -> Option<isize> {
    match MAIN.load(Ordering::Acquire) {
        0 => {
            let found = find()?;
            MAIN.store(found, Ordering::Release);
            Some(found)
        }
        handle => Some(handle),
    }
}

/// La fenêtre visible, sans propriétaire, du processus : la fenêtre principale (les
/// fenêtres surgissantes ont la principale pour propriétaire).
#[cfg(target_os = "windows")]
fn find() -> Option<isize> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowThreadProcessId, IsWindowVisible, GW_OWNER};

    unsafe extern "system" fn visit(hwnd: HWND, found: LPARAM) -> BOOL {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|o| !o.is_invalid());
        if pid == std::process::id() && unsafe { IsWindowVisible(hwnd) }.as_bool() && !owned {
            unsafe { *(found.0 as *mut isize) = hwnd.0 as isize };
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut found: isize = 0;
    // Arrêtée dès la fenêtre trouvée, l'énumération rend une erreur sans conséquence.
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut found as *mut isize as isize)) };
    (found != 0).then_some(found)
}

#[cfg(not(target_os = "windows"))]
fn find() -> Option<isize> {
    None
}
