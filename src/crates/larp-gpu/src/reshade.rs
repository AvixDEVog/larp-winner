//! ReShade (reshade.me, by crosire, BSD 3-Clause; someone else's program,
//! not part of this one and not shipped with it): post-processing effects
//! over the finished picture, with its own menu (Home).
//!
//! The player puts `ReShade64.dll` in `bin\reshade`. It is loaded here
//! under its own name before the first DXGI factory and the D3D12 device
//! are made ([`start`], from the host's creation), which is the way its own
//! injector brings it into a game: loaded, it hooks `d3d12.dll` and
//! `dxgi.dll` itself and wraps the device, the queues, the lists and the
//! swap chain made after that. Nothing of the system's is replaced and no
//! `dxgi.dll` sits beside the program, so a start without it
//! (`LARP_RESHADE=0`, or the file taken away) is the program as it was.
//!
//! Its settings, log, presets and effect files are kept in the same folder
//! (`RESHADE_BASE_PATH_OVERRIDE`, set here unless the player set it):
//! `bin\reshade\ReShade.ini`, `ReShade.log`, `reshade-shaders\`.
//!
//! Every D3D12 call of the layer then goes through its wrappers, which
//! costs frame time whether an effect is on or not: measure before keeping
//! it on. It draws over the whole picture, the interface included.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The file name of its 64-bit build.
const DLL: &str = "ReShade64.dll";

/// What became of it at the start.
enum Start {
    /// `LARP_RESHADE=0`.
    Off,
    /// Not in `bin\reshade`.
    Missing,
    Loaded(PathBuf),
    /// Windows' error code.
    Failed(PathBuf, u32),
}

static START: OnceLock<Start> = OnceLock::new();

/// Whether it is loaded in this run.
pub fn loaded() -> bool {
    matches!(START.get(), Some(Start::Loaded(_)))
}

/// Loads it if it is there and `LARP_RESHADE` is not 0. Call before the
/// first DXGI factory and the device are made; only the first call acts.
pub fn start() {
    START.get_or_init(|| {
        if std::env::var("LARP_RESHADE").is_ok_and(|v| matches!(v.trim(), "0" | "off")) {
            tracing::info!("ReShade: off (LARP_RESHADE=0), not loaded");
            return Start::Off;
        }
        let Some(dll) = find() else {
            tracing::debug!("ReShade: no {DLL} in bin\\reshade; running without it");
            return Start::Missing;
        };
        if let Some(dir) = dll.parent()
            && std::env::var_os("RESHADE_BASE_PATH_OVERRIDE").is_none()
        {
            // SAFETY: at the host's creation, before the threads that read the environment
            // for this name exist (only ReShade reads it, at its load below).
            unsafe { std::env::set_var("RESHADE_BASE_PATH_OVERRIDE", dir) };
        }
        if let Some(dir) = dll.parent() {
            starter_settings(&dir.join("ReShade.ini"));
        }
        // Loaded under its own name (not as dxgi.dll), it refuses to start where no ReShade.ini
        // is yet (its load fails with Windows error 1114) unless told not to look.
        if std::env::var_os("RESHADE_DISABLE_LOADING_CHECK").is_none() {
            // SAFETY: as above.
            unsafe { std::env::set_var("RESHADE_DISABLE_LOADING_CHECK", "1") };
        }
        match load(&dll) {
            Ok(()) => {
                tracing::info!(dll = %dll.display(), "ReShade: loaded before the device; Home opens its menu, its files are in its folder");
                println!("reshade        loaded ({}); Home opens its menu", dll.display());
                Start::Loaded(dll)
            }
            Err(code) => {
                tracing::warn!(dll = %dll.display(), code, "ReShade: did not load; running without it");
                Start::Failed(dll, code)
            }
        }
    });
}

/// What a new `ReShade.ini` starts with: the effect and texture folders beside it. Without
/// these ReShade looks only in its own folder, not below it, and finds no effect file.
const STARTER: &str = "[GENERAL]\r\nEffectSearchPaths=.\\reshade-shaders\\Shaders\\**\r\nTextureSearchPaths=.\\reshade-shaders\\Textures\\**\r\nPresetPath=.\\ReShadePreset.ini\r\n";

/// Writes [`STARTER`] where there is no `ReShade.ini` yet; one that exists is the player's.
fn starter_settings(ini: &Path) {
    if ini.exists() {
        return;
    }
    match std::fs::write(ini, STARTER) {
        Ok(()) => tracing::info!("ReShade: {} started with the effect folders beside it", ini.display()),
        Err(e) => tracing::warn!("ReShade: {} not written ({e}); set its effect search paths in its menu", ini.display()),
    }
}

/// The DLL: `LARP_RESHADE_DLL`, else `reshade\` beside the program, else
/// beside its folder.
fn find() -> Option<PathBuf> {
    if let Some(named) = std::env::var_os("LARP_RESHADE_DLL").filter(|v| !v.is_empty()) {
        let named = PathBuf::from(named);
        return named.is_file().then_some(named);
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_owned();
    [Some(dir.join("reshade").join(DLL)), dir.parent().map(|up| up.join("reshade").join(DLL))]
        .into_iter()
        .flatten()
        .find(|p| p.is_file())
}

/// Loads it for good; Windows' error code if not.
fn load(dll: &Path) -> Result<(), u32> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::LibraryLoader::{LOAD_WITH_ALTERED_SEARCH_PATH, LoadLibraryExW};
    let name: Vec<u16> = dll.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: a terminated full path; the module stays loaded for the run.
    let module = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_WITH_ALTERED_SEARCH_PATH) };
    if module.is_null() {
        // SAFETY: plain call.
        Err(unsafe { GetLastError() })
    } else {
        Ok(())
    }
}

/// How it stands in this run, in a line.
pub fn status() -> String {
    match START.get() {
        None => "Not looked for yet.".to_owned(),
        Some(Start::Off) => "Off (LARP_RESHADE=0).".to_owned(),
        Some(Start::Missing) => format!("Not installed. Put {DLL} in bin\\reshade (make the folder), restart."),
        Some(Start::Loaded(dll)) => format!("Loaded ({}). Home opens its menu.", dll.display()),
        Some(Start::Failed(dll, code)) => format!("{} did not load (Windows error {code}); see play.log.", dll.display()),
    }
}
