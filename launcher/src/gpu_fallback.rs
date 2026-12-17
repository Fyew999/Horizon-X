//! Software-rendering fallback for machines with no GPU adapter that can present to a surface.
//!
//! GPUI asks wgpu for an adapter compatible with the window's surface. Integrated GPUs, old Mesa
//! stacks and remote/container desktops can enumerate an adapter that then fails surface
//! configuration, and the launcher used to panic on the resulting error. We retry once in a child
//! process with Mesa's software stack forced; the marker keeps that child from retrying forever.
//! The user's own `WGPU_BACKEND` is never overridden here, and `HORIZON_GPU=native` opts out.
use std::ffi::OsString;
use std::fmt::Display;
use std::process::Command;

/// Internal marker: this process is the software-rendered retry.
const RETRY_MARKER: &str = "HORIZON_GPU_RETRIED";
/// `auto` (default), `native`, or `software`.
const MODE: &str = "HORIZON_GPU";

/// Call before GPUI reads the environment. `auto` leaves native rendering alone; `software`
/// forces the software stack; the retry marker forces it in the child.
pub fn prepare() {
    let mode = std::env::var(MODE).unwrap_or_else(|_| "auto".into());
    let forced = mode.eq_ignore_ascii_case("software") || std::env::var_os(RETRY_MARKER).is_some();
    if !forced {
        return;
    }
    // Mesa's llvmpipe presents through GL (and EGL) on X11 and Wayland alike. Only fill variables
    // the player has not set: an explicit backend choice must keep winning.
    if std::env::var_os("WGPU_BACKEND").is_none() {
        std::env::set_var("WGPU_BACKEND", "gl");
    }
    if std::env::var_os("GALLIUM_DRIVER").is_none() {
        std::env::set_var("GALLIUM_DRIVER", "llvmpipe");
    }
    if std::env::var_os("LIBGL_ALWAYS_SOFTWARE").is_none() {
        std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1");
    }
}

/// Whether an error is GPUI's "no adapter can configure the surface" failure.
fn is_adapter_error(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains("gpu adapter") || lower.contains("display surface")
}

/// Retry once with software rendering when the window could not get a usable adapter. Anything
/// else is a real startup error and is handed back to the caller, which panics with it as before.
pub fn retry_or_panic<E: Display>(error: E) -> ! {
    let message = error.to_string();
    let native_only = std::env::var(MODE)
        .map(|mode| mode.eq_ignore_ascii_case("native"))
        .unwrap_or(false);
    if is_adapter_error(&message) && !native_only && std::env::var_os(RETRY_MARKER).is_none() {
        // The current executable is the AppImage's AppRun or the unpacked binary; both accept
        // the same arguments. Re-exec means no GPUI state was created in this process yet.
        if let Ok(exe) = std::env::current_exe() {
            let args: Vec<OsString> = std::env::args_os().skip(1).collect();
            match Command::new(exe)
                .args(args)
                .env(RETRY_MARKER, "1")
                .env("HORIZON_GPU", "software")
                .spawn()
            {
                Ok(mut child) => {
                    let code = child.wait().map(|s| s.code().unwrap_or(1)).unwrap_or(1);
                    std::process::exit(code);
                }
                Err(spawn_error) => {
                    eprintln!("Horizon: software-rendered restart failed: {spawn_error}");
                }
            }
        }
    }
    panic!("window: {message}");
}

#[cfg(test)]
mod tests {
    use super::is_adapter_error;

    #[test]
    fn recognizes_gpu_surface_failures() {
        assert!(is_adapter_error(
            "No GPU adapter found that can configure the display surface"
        ));
        assert!(is_adapter_error("no compatible surface formats"));
        assert!(!is_adapter_error("bundled fonts missing"));
    }
}
