//! Automatic privilege elevation so the user never needs a terminal, `sudo` or `setcap`.
//!
//! * Linux:   re-launches itself through `pkexec` (polkit graphical password prompt),
//!            forwarding the display variables so the GUI still shows up.
//! * Windows: re-launches itself with the `runas` verb (UAC prompt).
//!
//! If the user cancels the prompt, the app simply continues unprivileged and the
//! UI shows the usual "permission required" banner with a RETRY button.

/// Call once at the very start of `main`, before any window is created.
pub fn ensure_privileges() {
    platform::ensure_privileges();
}

/// Returns the (uid, gid) of the human user when running elevated through pkexec.
#[cfg(unix)]
pub fn original_owner() -> Option<(u32, u32)> {
    let uid = std::env::var("NETVISION_UID").ok()?.parse().ok()?;
    let gid = std::env::var("NETVISION_GID").ok()?.parse().ok()?;
    Some((uid, gid))
}

#[cfg(unix)]
mod platform {
    use std::process::Command;

    fn has_raw_capture_permission() -> bool {
        unsafe {
            let proto = (libc::ETH_P_ALL as u16).to_be() as libc::c_int;
            let fd = libc::socket(libc::AF_PACKET, libc::SOCK_RAW, proto);
            if fd < 0 {
                return false;
            }
            libc::close(fd);
            true
        }
    }

    pub fn ensure_privileges() {
        if std::env::var_os("NETVISION_ELEVATED").is_some() || has_raw_capture_permission() {
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };

        let (uid, gid) = unsafe { (libc::getuid(), libc::getgid()) };
        let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
        let rec_dir = cwd.join("recordings");

        let mut cmd = Command::new("pkexec");
        cmd.arg("env");
        for key in [
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "XDG_RUNTIME_DIR",
            "XAUTHORITY",
            "XDG_SESSION_TYPE",
            "XDG_CURRENT_DESKTOP",
            "HOME",
        ] {
            if let Ok(val) = std::env::var(key) {
                cmd.arg(format!("{}={}", key, val));
            }
        }
        if std::env::var_os("XAUTHORITY").is_none() {
            if let Ok(home) = std::env::var("HOME") {
                cmd.arg(format!("XAUTHORITY={}/.Xauthority", home));
            }
        }
        cmd.arg("NETVISION_ELEVATED=1");
        cmd.arg(format!("NETVISION_UID={}", uid));
        cmd.arg(format!("NETVISION_GID={}", gid));
        cmd.arg(format!("NETVISION_REC_DIR={}", rec_dir.display()));
        cmd.arg(exe);
        cmd.args(std::env::args().skip(1));

        match cmd.status() {
            // 126 = prompt dismissed, 127 = not authorized / pkexec failed → run unprivileged
            Ok(status) => match status.code() {
                Some(126) | Some(127) | None => {}
                Some(code) => std::process::exit(code),
            },
            // pkexec not installed → run unprivileged, UI explains what to do
            Err(_) => {}
        }
    }
}

#[cfg(windows)]
mod platform {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn is_elevated() -> bool {
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return false;
            }
            let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
            let mut ret_len: u32 = 0;
            let ok = GetTokenInformation(
                token,
                TokenElevation,
                &mut elevation as *mut TOKEN_ELEVATION as *mut core::ffi::c_void,
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut ret_len,
            );
            CloseHandle(token);
            ok != 0 && elevation.TokenIsElevated != 0
        }
    }

    pub fn ensure_privileges() {
        if is_elevated() || std::env::args().any(|a| a == "--elevated") {
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let cwd = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));

        let verb = wide(std::ffi::OsStr::new("runas"));
        let file = wide(exe.as_os_str());
        let params = wide(std::ffi::OsStr::new("--elevated"));
        let dir = wide(cwd.as_os_str());

        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                params.as_ptr(),
                dir.as_ptr(),
                SW_SHOWNORMAL,
            )
        };
        // Values > 32 mean the elevated copy was launched; this unelevated copy must exit.
        if (result as isize) > 32 {
            std::process::exit(0);
        }
        // Declined UAC → continue unprivileged; the UI shows the "Run as Administrator" hint.
    }
}
