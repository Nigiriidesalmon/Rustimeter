//! The current user's Startup shortcut is the source of truth. Loading a
//! profile or moving the portable executable must never enable startup.
use std::{
    ffi::OsString,
    fs,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
        },
        UI::Shell::{
            FOLDERID_Startup, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink,
        },
    },
    core::{HSTRING, Interface, w},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Off,
    On,
    Moved,
    Unavailable,
}

struct Apartment;
impl Apartment {
    fn enter() -> Option<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .ok()?;
        Some(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

fn location() -> Option<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Startup, KF_FLAG_DEFAULT, None).ok()?;
        let directory = OsString::from_wide(path.as_wide());
        CoTaskMemFree(Some(path.0.cast()));
        Some(PathBuf::from(directory).join("Rustimeter.lnk"))
    }
}

fn link() -> Option<IShellLinkW> {
    unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()
}

fn inspect(file: &Path, exe: &Path) -> Option<State> {
    if !file.try_exists().ok()? {
        return Some(State::Off);
    }
    let shell = link()?;
    let persist: IPersistFile = shell.cast().ok()?;
    let mut description = [0; 128];
    let mut target = [0; 1024];
    unsafe {
        persist
            .Load(&HSTRING::from(file.to_str()?), STGM_READ)
            .ok()?;
        shell.GetDescription(&mut description).ok()?;
        // Never overwrite or remove a manually created shortcut with this name.
        if !description
            .iter()
            .copied()
            .take_while(|&ch| ch != 0)
            .eq("Rustimeter | Start at sign-in".encode_utf16())
        {
            return None;
        }
        shell.GetPath(&mut target, std::ptr::null_mut(), 0).ok()?;
    }
    let end = target.iter().position(|&c| c == 0)?;
    let path = OsString::from_wide(&target[..end]);
    Some(if path == exe.as_os_str() {
        State::On
    } else {
        State::Moved
    })
}

fn at(file: &Path, exe: &Path, change: Option<bool>) -> Option<State> {
    let state = inspect(file, exe)?;
    match change {
        None => return Some(state),
        Some(false) if state != State::Off => fs::remove_file(file).ok()?,
        Some(true) if state != State::On => {
            let shell = link()?;
            let persist: IPersistFile = shell.cast().ok()?;
            unsafe {
                shell.SetPath(&HSTRING::from(exe.to_str()?)).ok()?;
                shell
                    .SetDescription(w!("Rustimeter | Start at sign-in"))
                    .ok()?;
                persist.Save(&HSTRING::from(file.to_str()?), true).ok()?;
            }
        }
        _ => return Some(state),
    }
    inspect(file, exe)
}

pub fn access(change: Option<bool>) -> State {
    fn run(change: Option<bool>) -> Option<State> {
        let _apartment = Apartment::enter()?;
        at(&location()?, &std::env::current_exe().ok()?, change)
    }
    run(change).unwrap_or(State::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_round_trip_in_an_isolated_directory() {
        let _apartment = Apartment::enter().unwrap();
        let dir = std::env::temp_dir().join(format!("Rustimeter prueba ñ {}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("Rustimeter.lnk");
        let exe = std::env::current_exe().unwrap();
        assert_eq!(at(&file, &exe, None), Some(State::Off));
        assert_eq!(at(&file, &exe, Some(true)), Some(State::On));
        assert_eq!(at(&file, &exe, None), Some(State::On));
        assert_eq!(at(&file, &dir.join("other.exe"), None), Some(State::Moved));
        assert_eq!(at(&file, &exe, Some(false)), Some(State::Off));
        fs::write(&file, b"unrelated").unwrap();
        assert_eq!(at(&file, &exe, Some(true)), None);
        assert_eq!(at(&file, &exe, Some(false)), None);
        assert_eq!(fs::read(&file).unwrap(), b"unrelated");
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
