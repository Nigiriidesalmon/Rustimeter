//! Background HTTPS for stable GitHub releases. No server-supplied executable paths.
use serde::Deserialize;
use std::{
    ffi::c_void,
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
    process::Command,
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Networking::WinHttp::*,
        Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash},
        Storage::FileSystem::FILE_SHARE_READ,
        UI::Shell::IsUserAnAdmin,
    },
    core::w,
};

const REPO: &str = "Nigiriidesalmon/Rustimeter";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const LIMIT: usize = 32 * 1024 * 1024;

#[derive(Default, Debug, PartialEq, Eq)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Available(String),
    Downloading,
    Failed,
    Network(u32),
    BadHash,
    Elevated,
}
pub enum Event {
    Status(State),
    Ready(Installer),
}
pub type Job = Receiver<Event>;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
}

// Only canonical stable release tags can become paths. Build metadata never affects precedence.
fn stable(v: &str) -> Option<[u64; 3]> {
    let mut parts = v.split('.');
    let mut nums = [0; 3];
    for n in &mut nums {
        let p = parts.next()?;
        if (p.len() > 1 && p.starts_with('0')) || !p.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        *n = p.parse().ok()?;
    }
    parts.next().is_none().then_some(nums)
}
fn newer(tag: &str, current: &str) -> bool {
    let Some(remote) = tag.strip_prefix('v').and_then(stable) else {
        return false;
    };
    let current = current.split('+').next().unwrap_or_default();
    let (base, pre) = current
        .split_once('-')
        .map_or((current, false), |(v, _)| (v, true));
    stable(base).is_some_and(|local| remote > local || (remote == local && pre))
}

fn installer(tag: &str) -> String {
    format!("Rustimeter-Setup-{tag}-win64.exe")
}
fn check() -> Result<State, State> {
    let json = get(
        "api.github.com",
        &format!("/repos/{REPO}/releases/latest"),
        512 * 1024,
    )?;
    release_status(&json)
}

fn release_status(json: &[u8]) -> Result<State, State> {
    let r: Release = serde_json::from_slice(json).map_err(|_| State::Failed)?;
    if r.draft || r.prerelease || !newer(&r.tag_name, VERSION) {
        return Ok(State::Current);
    }
    for file in [installer(&r.tag_name), "SHA256SUMS.txt".into()] {
        if !r.assets.iter().any(|a| a.name == file) {
            return Err(State::Failed);
        }
    }
    Ok(State::Available(r.tag_name))
}

struct Handle(*mut c_void);
impl Handle {
    fn new(h: *mut c_void) -> Result<Self, State> {
        if h.is_null() {
            Err(network_error())
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: each successful synchronous open is wrapped exactly once.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn network_error() -> State {
    State::Network(
        std::io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or_default() as u32,
    )
}
fn ok(value: i32) -> Result<(), State> {
    if value == 0 {
        Err(network_error())
    } else {
        Ok(())
    }
}
fn get(host: &str, path: &str, limit: usize) -> Result<Vec<u8>, State> {
    let host: Vec<u16> = host.encode_utf16().chain([0]).collect();
    let agent: Vec<u16> = format!("Rustimeter/{VERSION}\0").encode_utf16().collect();
    let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let start = Instant::now();
    // SAFETY: local NUL-terminated strings and buffers
    // outlive synchronous calls. Handles are released in reverse order.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        ok(WinHttpSetTimeouts(session.0, 4000, 4000, 6000, 8000))?;
        let conn = Handle::new(WinHttpConnect(session.0, host.as_ptr(), 443, 0))?;
        let request = Handle::new(WinHttpOpenRequest(
            conn.0,
            w!("GET"),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let policy: u32 = WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP;
        ok(WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            4,
        ))?;
        ok(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
        ok(WinHttpReceiveResponse(request.0, null_mut()))?;
        let mut status = 0u32;
        let mut size = 4;
        ok(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status).cast(),
            &mut size,
            null_mut(),
        ))?;
        if status != 200 {
            return Err(State::Failed);
        }
        let mut data = Vec::new();
        let mut chunk = [0u8; 16384];
        loop {
            if start.elapsed() > Duration::from_secs(60) {
                return Err(State::Failed);
            }
            let mut n = 0;
            ok(WinHttpReadData(
                request.0,
                chunk.as_mut_ptr().cast(),
                chunk.len() as u32,
                &mut n,
            ))?;
            if n == 0 {
                break;
            }
            if data.len() + n as usize > limit {
                return Err(State::Failed);
            }
            data.extend_from_slice(&chunk[..n as usize]);
        }
        Ok(data)
    }
}

fn verified(bytes: &[u8], name: &str, sums: &str) -> bool {
    let mut entries = sums.lines().filter_map(|line| {
        let (hash, file) = line.split_once(char::is_whitespace)?;
        (file
            .trim_start()
            .strip_prefix('*')
            .unwrap_or(file.trim_start())
            == name)
            .then_some(hash)
    });
    let Some(expected) = entries.next() else {
        return false;
    };
    if expected.len() != 64 || entries.next().is_some() || bytes.is_empty() || bytes.len() > LIMIT {
        return false;
    }
    let mut hash = [0u8; 32];
    // SAFETY: CNG's predefined SHA-256 handle needs no key or close. Both slices
    // are live and bounded by the lengths passed to BCryptHash.
    if unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            bytes.as_ptr(),
            bytes.len() as u32,
            hash.as_mut_ptr(),
            32,
        )
    } != 0
    {
        return false;
    }
    let digest: String = hash.iter().map(|b| format!("{b:02x}")).collect();
    expected.eq_ignore_ascii_case(&digest)
}

pub struct Installer {
    path: PathBuf,
    guard: fs::File,
}
impl Installer {
    fn download(tag: &str) -> Result<Self, State> {
        if !newer(tag, VERSION) {
            return Err(State::Failed);
        }
        // Never hand the current elevated token to a downloaded installer.
        if unsafe { IsUserAnAdmin() } != 0 {
            return Err(State::Elevated);
        }
        let name = installer(tag);
        let asset = |file: &str, limit| {
            get(
                "github.com",
                &format!("/{REPO}/releases/download/{tag}/{file}"),
                limit,
            )
        };
        let manifest = asset("SHA256SUMS.txt", 16384)?;
        let sums = std::str::from_utf8(&manifest).map_err(|_| State::BadHash)?;
        let bytes = asset(&name, LIMIT)?;
        if !verified(&bytes, &name, sums) {
            return Err(State::BadHash);
        }
        let mut random = [0u8; 16];
        // SAFETY: the system RNG fills exactly the fixed output buffer.
        use windows_sys::Win32::Security::Cryptography::{
            BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom,
        };
        if unsafe {
            BCryptGenRandom(
                null_mut(),
                random.as_mut_ptr(),
                16,
                BCRYPT_USE_SYSTEM_PREFERRED_RNG,
            )
        } != 0
        {
            return Err(State::Failed);
        }
        let dir =
            std::env::temp_dir().join(format!("Rustimeter-{:032x}", u128::from_le_bytes(random)));
        fs::create_dir(&dir).map_err(|_| State::Failed)?;
        let path = dir.join(&name);
        for (p, data) in [
            (dir.join("SHA256SUMS.txt"), manifest.as_slice()),
            (path.clone(), bytes.as_slice()),
        ] {
            fs::File::create_new(p)
                .and_then(|mut f| f.write_all(data))
                .map_err(|_| State::Failed)?;
        }
        // Recheck the on-disk file while denying writes and deletion through process creation.
        let mut guard = OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&path)
            .map_err(|_| State::Failed)?;
        let mut disk = Vec::new();
        (&mut guard)
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut disk)
            .map_err(|_| State::Failed)?;
        if !verified(&disk, &name, sums) {
            return Err(State::BadHash);
        }
        Ok(Self { path, guard })
    }
    pub fn launch(self) -> bool {
        let started = Command::new(&self.path)
            .args([
                "/SILENT",
                "/CLOSEAPPLICATIONS",
                "/RESTARTAPPLICATIONS",
                "/RUSTIMETERUPDATE=1",
            ])
            .spawn()
            .is_ok();
        drop(self.guard);
        started
    }
}
pub fn start(tag: Option<String>) -> Job {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let result = match tag {
            Some(v) => Installer::download(&v).map(Event::Ready),
            None => check().map(Event::Status),
        };
        let _ = tx.send(result.unwrap_or_else(Event::Status));
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offer_only_complete_stable_releases() {
        let mut metadata = serde_json::json!({"tag_name":"v999.0.0","draft":false,"prerelease":false,
            "assets":[{"name":"Rustimeter-Setup-v999.0.0-win64.exe"},{"name":"SHA256SUMS.txt"}]});
        let status = |value: &serde_json::Value| release_status(value.to_string().as_bytes());
        assert_eq!(status(&metadata), Ok(State::Available("v999.0.0".into())));
        metadata["prerelease"] = true.into();
        assert_eq!(status(&metadata), Ok(State::Current));
        metadata["prerelease"] = false.into();
        metadata["assets"][0]["name"] = "another.exe".into();
        assert_eq!(status(&metadata), Err(State::Failed));
    }
    #[test]
    fn stable_tag_order() {
        assert!(newer("v0.10.0", "0.9.9"));
        assert!(newer("v1.0.0", "1.0.0-rc.2"));
        assert!(!newer("v1.0.0", "1.0.0+build"));
        for tag in [
            "v0.4.3",
            "v0.3.9",
            "v1.0",
            "v1.0.0-beta",
            "v1.0.0/../",
            "v01.0.0",
            "v+1.0.0",
        ] {
            assert!(!newer(tag, "0.4.3"))
        }
    }
    #[test]
    fn require_unique_exact_sha256() {
        let name = "Rustimeter-Setup-v1.2.3-win64.exe";
        let hash = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let line = format!("{hash}  {name}");
        assert!(verified(
            b"abc",
            name,
            &format!("{hash}  other.zip\r\n{line}\r\n")
        ));
        assert!(verified(
            b"abc",
            name,
            &format!("{} *{name}", hash.to_uppercase())
        ));
        for bad in [
            format!("{line}.bak"),
            format!("{line}\n{line}"),
            format!("bad  {name}"),
            String::new(),
        ] {
            assert!(!verified(b"abc", name, &bad))
        }
        assert!(!verified(b"abd", name, &line));
    }
}
