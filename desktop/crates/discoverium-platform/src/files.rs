//! Picking a program on disk for "Add program", and reading an .exe's name
//! and version from its version resource.

use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What an .exe says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExeInfo {
    /// ProductName, else FileDescription.
    pub name: Option<String>,
    /// ProductVersion, else FileVersion, else the fixed file version.
    pub version: Option<String>,
    pub publisher: Option<String>,
}

/// Asks the user for a program's .exe.
pub fn pick_exe() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Pick the program's .exe")
        .add_filter("Programs", &["exe"])
        .add_filter("All files", &["*"])
        .pick_file()
}

/// Asks the user for a program's folder.
pub fn pick_folder() -> Option<PathBuf> {
    rfd::FileDialog::new().set_title("Pick the program's folder").pick_folder()
}

/// Asks for a folder, with `title` on the dialog.
pub fn pick_folder_titled(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).pick_folder()
}

/// Asks for an export file (.json) to import.
pub fn pick_json() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Pick an export file to import")
        .add_filter("Export files", &["json"])
        .add_filter("All files", &["*"])
        .pick_file()
}

/// Shows a file selected in its folder.
pub fn show_in_folder(path: &Path) -> anyhow::Result<()> {
    open_path(path, false)
}

/// For [`discoverium_core::service::Backend::set_file_version_reader`].
pub fn file_version_reader() -> Arc<dyn Fn(&Path) -> Option<String> + Send + Sync> {
    Arc::new(|p: &Path| exe_info(p).version)
}

/// For [`discoverium_core::service::Backend::set_launcher`]: runs an
/// installer with the system's handler, or shows any other file selected in
/// its folder. Only ever called when the user clicks "Run installer" /
/// "Show in folder".
pub fn launcher() -> discoverium_core::service::Launcher {
    Arc::new(|path: &Path, kind| open_path(path, kind == discoverium_core::service::LaunchKind::Installer))
}

fn open_path(path: &Path, run: bool) -> anyhow::Result<()> {
    use std::process::Command;
    #[cfg(windows)]
    let child = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("explorer.exe");
        if run {
            c.arg(path);
        } else {
            // explorer wants exactly `/select,"path"`.
            c.raw_arg(format!("/select,\"{}\"", path.display()));
        }
        c.spawn()
    };
    #[cfg(target_os = "macos")]
    let child = if run { Command::new("open").arg(path).spawn() } else { Command::new("open").arg("-R").arg(path).spawn() };
    #[cfg(all(unix, not(target_os = "macos")))]
    let child = Command::new("xdg-open").arg(if run { path } else { path.parent().unwrap_or(path) }).spawn();
    child.map(|_| ()).map_err(|e| anyhow::anyhow!("couldn't open {}: {e}", path.display()))
}

/// Opens a web page in the default browser. Only https links are opened.
pub fn open_url(url: &str) -> anyhow::Result<()> {
    let u = url::Url::parse(url)?;
    if u.scheme() != "https" {
        anyhow::bail!("only https links are opened");
    }
    let url = u.as_str();
    #[cfg(windows)]
    let child = std::process::Command::new("explorer.exe").arg(url).spawn();
    #[cfg(target_os = "macos")]
    let child = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let child = std::process::Command::new("xdg-open").arg(url).spawn();
    child.map(|_| ()).map_err(|e| anyhow::anyhow!("couldn't open the link: {e}"))
}

/// Reads an .exe's version resource. Empty on other systems or files.
pub fn exe_info(path: &Path) -> ExeInfo {
    imp::exe_info(path).unwrap_or_default()
}

#[cfg(windows)]
mod imp {
    use super::ExeInfo;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO};

    fn wide(s: &std::ffi::OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    /// Looks up `sub` (e.g. `\StringFileInfo\040904b0\ProductName`).
    fn query(data: &[u8], sub: &str) -> Option<(*const u8, u32)> {
        let sub: Vec<u16> = sub.encode_utf16().chain(std::iter::once(0)).collect();
        let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
        let mut len: u32 = 0;
        // SAFETY: `data` is a version resource filled by GetFileVersionInfoW
        // and outlives the returned pointer's use below.
        let ok = unsafe { VerQueryValueW(data.as_ptr().cast(), sub.as_ptr(), &mut ptr, &mut len) };
        (ok != 0 && !ptr.is_null() && len > 0).then_some((ptr as *const u8, len))
    }

    fn string(data: &[u8], lang: &str, key: &str) -> Option<String> {
        let (ptr, len) = query(data, &format!("\\StringFileInfo\\{lang}\\{key}"))?;
        // SAFETY: VerQueryValueW returns `len` UTF-16 units at `ptr`, inside `data`.
        let units = unsafe { std::slice::from_raw_parts(ptr as *const u16, len as usize) };
        let s = String::from_utf16_lossy(units).trim_end_matches('\0').trim().to_string();
        (!s.is_empty()).then_some(s)
    }

    pub fn exe_info(path: &Path) -> Option<ExeInfo> {
        let name = wide(path.as_os_str());
        let mut handle = 0u32;
        // SAFETY: `name` is a NUL-terminated wide string.
        let size = unsafe { GetFileVersionInfoSizeW(name.as_ptr(), &mut handle) };
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        // SAFETY: `data` has `size` bytes, as the API asked for.
        if unsafe { GetFileVersionInfoW(name.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
            return None;
        }
        // Language/codepage pairs; fall back to US English, Unicode.
        let mut langs = Vec::new();
        if let Some((ptr, len)) = query(&data, "\\VarFileInfo\\Translation") {
            // SAFETY: pairs of u16 (language, codepage), `len` bytes.
            let pairs = unsafe { std::slice::from_raw_parts(ptr as *const u16, len as usize / 2) };
            for p in pairs.chunks(2).filter(|p| p.len() == 2) {
                langs.push(format!("{:04x}{:04x}", p[0], p[1]));
            }
        }
        langs.extend(["040904b0".to_string(), "040904e4".to_string(), "000004b0".to_string()]);
        let get = |key: &str| langs.iter().find_map(|l| string(&data, l, key));
        let fixed = query(&data, "\\").and_then(|(ptr, len)| {
            (len as usize >= std::mem::size_of::<VS_FIXEDFILEINFO>()).then(|| {
                // SAFETY: the root block is a VS_FIXEDFILEINFO.
                let f = unsafe { &*(ptr as *const VS_FIXEDFILEINFO) };
                format!("{}.{}.{}.{}", f.dwFileVersionMS >> 16, f.dwFileVersionMS & 0xffff, f.dwFileVersionLS >> 16, f.dwFileVersionLS & 0xffff)
            })
        });
        Some(ExeInfo {
            name: get("ProductName").or_else(|| get("FileDescription")),
            version: get("ProductVersion").or_else(|| get("FileVersion")).or(fixed),
            publisher: get("CompanyName"),
        })
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn exe_info(_: &std::path::Path) -> Option<super::ExeInfo> {
        None
    }
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn reads_a_windows_exe() {
        let notepad = std::path::Path::new(r"C:\Windows\System32\notepad.exe");
        let info = super::exe_info(notepad);
        assert!(info.version.as_ref().is_some_and(|v| v.chars().next().unwrap().is_ascii_digit()), "{info:?}");
        assert!(info.name.is_some(), "{info:?}");
        assert_eq!(super::exe_info(std::path::Path::new(r"C:\no\such.exe")), super::ExeInfo::default());
    }
}
