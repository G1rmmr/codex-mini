use std::{env, ffi::OsString, path::PathBuf};

fn nonempty(name: &str) -> Option<OsString> {
    env::var_os(name).filter(|s| !s.is_empty())
}

pub fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    let home = nonempty("USERPROFILE").or_else(|| nonempty("HOME"));
    #[cfg(not(windows))]
    let home = nonempty("HOME");
    home.map(PathBuf::from)
}

pub fn settings_dir() -> Option<PathBuf> {
    if let Some(path) = nonempty("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(path).join("codex-mini"));
    }
    #[cfg(windows)]
    {
        nonempty("APPDATA")
            .map(PathBuf::from)
            .or_else(|| home_dir().map(|p| p.join("AppData/Roaming")))
            .map(|p| p.join("codex-mini"))
    }
    #[cfg(target_os = "macos")]
    {
        home_dir().map(|p| p.join("Library/Application Support/codex-mini"))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        home_dir().map(|p| p.join(".config/codex-mini"))
    }
}

pub fn configured_binary(configured: &str) -> String {
    #[cfg(windows)]
    if is_store_cli(configured) {
        if let Some(path) = store_cli() {
            return path.to_string_lossy().into_owned();
        }
        if !std::path::Path::new(configured).is_file() {
            return codex_binary();
        }
    }
    if configured.is_empty() || configured == "codex" {
        codex_binary()
    } else {
        configured.to_owned()
    }
}

#[cfg(windows)]
pub fn is_store_cli(path: &str) -> bool {
    let path = path.replace('/', "\\").to_ascii_lowercase();
    path.contains("\\windowsapps\\openai.codex_")
        && path.ends_with("__2p2nqsd0c76g0\\app\\resources\\codex.exe")
}

#[cfg(windows)]
fn store_cli() -> Option<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr::null_mut};
    use windows_sys::Win32::{
        Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS},
        Storage::Packaging::Appx::{GetPackagePathByFullName, GetPackagesByPackageFamily},
    };
    let family = windows_sys::core::w!("OpenAI.Codex_2p2nqsd0c76g0");
    let (mut count, mut length) = (0, 0);
    // The package API returns pointers into our UTF-16 buffer on its second call.
    unsafe {
        if GetPackagesByPackageFamily(family, &mut count, null_mut(), &mut length, null_mut())
            != ERROR_INSUFFICIENT_BUFFER
        {
            return None;
        }
        let mut names = vec![null_mut(); count as usize];
        let mut buffer = vec![0; length as usize];
        if GetPackagesByPackageFamily(
            family,
            &mut count,
            names.as_mut_ptr(),
            &mut length,
            buffer.as_mut_ptr(),
        ) != ERROR_SUCCESS
        {
            return None;
        }
        for name in names.into_iter().take(count as usize) {
            let mut size = 0;
            if GetPackagePathByFullName(name, &mut size, null_mut()) != ERROR_INSUFFICIENT_BUFFER {
                continue;
            }
            let mut path = vec![0; size as usize];
            if GetPackagePathByFullName(name, &mut size, path.as_mut_ptr()) == ERROR_SUCCESS
                && size > 0
            {
                let exe = PathBuf::from(OsString::from_wide(&path[..size as usize - 1]))
                    .join("app/resources/codex.exe");
                if exe.is_file() {
                    return Some(exe);
                }
            }
        }
    }
    None
}

/// Finder and Explorer may not inherit the shell's PATH.
pub fn codex_binary() -> String {
    let mut dirs: Vec<PathBuf> = env::var_os("PATH")
        .map(|p| env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(home) = home_dir() {
        dirs.extend([home.join(".cargo/bin"), home.join(".local/bin")]);
    }
    #[cfg(target_os = "macos")]
    dirs.extend([
        PathBuf::from("/opt/homebrew/bin"),
        PathBuf::from("/usr/local/bin"),
    ]);
    #[cfg(windows)]
    if let Some(appdata) = nonempty("APPDATA") {
        dirs.push(PathBuf::from(appdata).join("npm"));
    }
    #[cfg(windows)]
    let names = ["codex.exe", "codex.cmd", "codex.bat"];
    #[cfg(not(windows))]
    let names = ["codex"];
    for dir in dirs {
        for name in names {
            let path = dir.join(name);
            if path.is_file() {
                return path.to_string_lossy().into_owned();
            }
        }
    }
    #[cfg(windows)]
    if let Some(path) = store_cli() {
        return path.to_string_lossy().into_owned();
    }
    "codex".into()
}

#[cfg(windows)]
pub fn attach_console() {
    // Diagnostics use the launching terminal when present; hooks retain their pipes.
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(
            windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
        );
    }
}
