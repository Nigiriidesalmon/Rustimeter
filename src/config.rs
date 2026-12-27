//! Settings shared by the HUD, the settings panel and the sampler.
use crate::shortcut::Shortcut;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout {
    #[default]
    Cards,
    Minimal,
    Vibrant,
}
impl Layout {
    pub const ALL: [Self; 3] = [Self::Cards, Self::Minimal, Self::Vibrant];
    pub fn label(self) -> &'static str {
        match self {
            Self::Cards => "Cards",
            Self::Minimal => "Minimal",
            Self::Vibrant => "Vibrant",
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Mint,
    Amethyst,
    Amber,
    Cyan,
    Monochrome,
    Thermal,
}
impl Theme {
    pub const ALL: [Self; 6] = [
        Self::Mint,
        Self::Amethyst,
        Self::Amber,
        Self::Cyan,
        Self::Monochrome,
        Self::Thermal,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Mint => "Mint",
            Self::Amethyst => "Amethyst",
            Self::Amber => "Amber",
            Self::Cyan => "Cyan",
            Self::Monochrome => "Monochrome",
            Self::Thermal => "Thermal",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Module {
    Fps,
    Cpu,
    Gpu,
    Ram,
    Frame,
}
impl Module {
    pub const ALL: [Self; 5] = [Self::Fps, Self::Cpu, Self::Gpu, Self::Ram, Self::Frame];
    pub fn label(self) -> &'static str {
        match self {
            Self::Fps => "FPS",
            Self::Cpu => "CPU",
            Self::Gpu => "GPU",
            Self::Ram => "RAM",
            Self::Frame => "Frametime",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Modules {
    pub fps: bool,
    pub cpu: bool,
    pub gpu: bool,
    pub ram: bool,
    pub frametime: bool,
}
impl Default for Modules {
    fn default() -> Self {
        Self {
            fps: true,
            cpu: true,
            gpu: true,
            ram: true,
            frametime: true,
        }
    }
}
impl Modules {
    pub fn has(self, m: Module) -> bool {
        match m {
            Module::Fps => self.fps,
            Module::Cpu => self.cpu,
            Module::Gpu => self.gpu,
            Module::Ram => self.ram,
            Module::Frame => self.frametime,
        }
    }
    pub fn flip(&mut self, m: Module) {
        let b = match m {
            Module::Fps => &mut self.fps,
            Module::Cpu => &mut self.cpu,
            Module::Gpu => &mut self.gpu,
            Module::Ram => &mut self.ram,
            Module::Frame => &mut self.frametime,
        };
        *b = !*b;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    #[default]
    #[serde(other)]
    Es,
}
impl Language {
    pub fn text(self, es: &'static str, en: &'static str) -> &'static str {
        match self {
            Self::Es => es,
            Self::En => en,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metric {
    Rate,
    Low,
    Usage,
    Temp,
    Power,
    Clock,
    Vram,
    Used,
    Total,
    Time,
    Source,
}
impl Metric {
    pub fn label(self, l: Language) -> &'static str {
        match self {
            Self::Rate => "FPS",
            Self::Low => "1% Low",
            Self::Usage => l.text("Uso", "Usage"),
            Self::Temp => "°C",
            Self::Power => "W",
            Self::Clock => "GHz",
            Self::Vram => "VRAM",
            Self::Used => l.text("Usada", "Used"),
            Self::Total => "Total",
            Self::Time => "ms",
            Self::Source => l.text("Origen", "Source"),
        }
    }
}
impl Module {
    pub fn metrics(self) -> &'static [Metric] {
        use Metric::*;
        match self {
            Self::Cpu => &[Usage, Temp, Power, Clock],
            Self::Gpu => &[Usage, Temp, Power, Vram],
            Self::Fps => &[Rate, Low],
            Self::Ram => &[Used, Usage, Total],
            Self::Frame => &[Time, Source],
        }
    }
}
// Zero keeps the original automatic layout. A custom selection follows the
// module across layouts. Bit positions correspond to Module::metrics().
impl Config {
    pub fn clock_enabled(self) -> bool {
        if self.fields[Module::Cpu as usize] == 0 {
            self.cpu_clock
        } else {
            self.selected(Module::Cpu).any(|f| f == Metric::Clock)
        }
    }
    pub fn set_clock(&mut self, enabled: bool) {
        if self.fields[Module::Cpu as usize] != 0 && self.clock_enabled() != enabled {
            self.toggle_metric(Module::Cpu, 3);
        }
        self.cpu_clock = enabled;
    }
    pub fn selection(self, m: Module) -> u8 {
        let mask = self.fields[m as usize] & ((1 << m.metrics().len()) - 1);
        if mask != 0 {
            return mask;
        }
        match (m, self.layout) {
            (Module::Cpu, _) => 7,
            (Module::Gpu, Layout::Minimal) => 3,
            (Module::Ram, Layout::Minimal) => 1,
            (Module::Frame, Layout::Cards | Layout::Minimal) => 1,
            _ => (1 << m.metrics().len()) - 1,
        }
    }
    pub fn selected(self, m: Module) -> impl Iterator<Item = Metric> {
        let mask = self.selection(m);
        m.metrics()
            .iter()
            .copied()
            .enumerate()
            .filter_map(move |(i, f)| (mask & (1 << i) != 0).then_some(f))
    }
    pub fn toggle_metric(&mut self, m: Module, index: usize) {
        if index >= m.metrics().len() {
            return;
        }
        let next = self.selection(m) ^ (1 << index);
        if next != 0 {
            self.fields[m as usize] = next;
        }
    }
    pub fn ordered_visible(self) -> impl Iterator<Item = Module> {
        self.order.into_iter().filter(move |&m| self.modules.has(m))
    }
    pub fn move_module(&mut self, m: Module, delta: isize) {
        let Some(pos) = self.order.iter().position(|&x| x == m) else {
            return;
        };
        if let Some(target) = pos
            .checked_add_signed(delta)
            .filter(|&i| i < self.order.len())
        {
            self.order.swap(pos, target);
        }
    }
}

pub const RATES: [u32; 3] = [250, 500, 1000];
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub layout: Layout,
    pub theme: Theme,
    pub opacity: u8,
    pub scale: u16,
    pub refresh_ms: u32,
    pub modules: Modules,
    pub order: [Module; 5],
    pub fields: [u8; 5],
    pub compact: bool,
    pub text_only: bool,
    pub accent: Option<u32>,
    pub click_through: bool,
    pub shortcut: Shortcut,
    pub language: Language,
    pub position: Option<[i32; 2]>,
    pub capture: bool,
    pub cpu_clock: bool,
    pub check_updates: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            layout: Layout::Cards,
            theme: Theme::Mint,
            opacity: 100,
            scale: 100,
            refresh_ms: 500,
            modules: Modules::default(),
            order: Module::ALL,
            fields: [0; 5],
            compact: false,
            text_only: false,
            accent: None,
            click_through: false,
            shortcut: Shortcut::default(),
            language: Language::default(),
            position: None,
            capture: true,
            cpu_clock: true,
            check_updates: true,
        }
    }
}
impl Config {
    pub fn wants_fps(&self) -> bool {
        self.capture && (self.modules.fps || self.modules.frametime)
    }
    pub fn zoom(&self) -> f32 {
        self.scale as f32 / 100.
    }
    pub fn path() -> Option<PathBuf> {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .map(|p| p.join("Rustimeter").join("config.json"))
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .map(|p| p.with_file_name("config.json"))
            })
    }
    pub fn load(path: &Path) -> Self {
        // Only import the old profile on first use. Never modify the original
        // or silently replace a damaged Rustimeter profile with old settings.
        let mut cfg: Self = fs::read(path)
            .or_else(|err| {
                if err.kind() == io::ErrorKind::NotFound && path.ends_with("Rustimeter/config.json")
                {
                    if let Some(base) = path.parent().and_then(Path::parent) {
                        return fs::read(base.join("FerriteHUD/config.json"));
                    }
                }
                Err(err)
            })
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        cfg.opacity = cfg.opacity.min(100);
        cfg.scale = cfg.scale.clamp(75, 300);
        if !RATES.contains(&cfg.refresh_ms) {
            cfg.refresh_ms = 500;
        }
        if !Module::ALL.into_iter().all(|m| cfg.order.contains(&m)) {
            cfg.order = Module::ALL;
        }
        cfg.accent = cfg.accent.map(|v| v & 0x00ff_ffff);
        cfg.position = cfg
            .position
            .filter(|xy| xy.iter().all(|n| n.unsigned_abs() < 1_000_000));
        cfg
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        // Reserve a sibling atomically. A crashed writer may have left its
        // file behind, and Windows can reuse its process ID.
        let pid = std::process::id();
        let mut attempt = 0;
        let (tmp, mut file) = loop {
            let tmp = path.with_extension(format!("{pid}.{attempt}.tmp"));
            match fs::File::create_new(&tmp) {
                Ok(file) => break (tmp, file),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && attempt < 127 => attempt += 1,
                Err(e) => return Err(e),
            }
        };
        let result = (|| {
            file.write_all(&serde_json::to_vec_pretty(self)?)?;
            file.sync_all()?;
            drop(file);
            let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
            // Atomic replacement on the same volume. Keep the prior file on failure.
            if unsafe {
                MoveFileExW(
                    wide(&tmp).as_ptr(),
                    wide(path).as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            } == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(tmp);
        }
        result
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn import_legacy_profile_only_if_new_profile_is_missing() {
        let root = std::env::temp_dir().join(format!("rustimeter-import-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let old = root.join("FerriteHUD/config.json");
        let new = root.join("Rustimeter/config.json");
        let previous = Config {
            theme: Theme::Amber,
            layout: Layout::Minimal,
            position: Some([-120, 25]),
            ..Config::default()
        };
        previous.save(&old).unwrap();
        let original = fs::read(&old).unwrap();
        assert_eq!(Config::load(&new), previous);
        assert!(!new.exists());
        let current = Config {
            theme: Theme::Cyan,
            ..previous
        };
        current.save(&new).unwrap();
        assert_eq!(Config::load(&new), current);
        fs::write(&new, b"{").unwrap();
        assert_eq!(Config::load(&new), Config::default());
        assert_eq!(fs::read(&old).unwrap(), original);
        for file in [&old, &new] {
            fs::remove_file(file).unwrap();
            fs::remove_dir(file.parent().unwrap()).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn old_or_invalid_shortcut_does_not_discard_other_preferences() {
        for json in [
            r#"{"opacity":77}"#,
            r#"{"opacity":77,"shortcut":"F12"}"#,
            r#"{"opacity":77,"shortcut":false,"language":"xx"}"#,
        ] {
            let config: Config = serde_json::from_str(json).unwrap();
            assert_eq!(config.opacity, 77);
            assert_eq!(config.shortcut, Shortcut::default());
            assert_eq!(config.language, Language::Es);
            assert!(config.cpu_clock);
            assert!(config.check_updates);
        }
    }
    #[test]
    fn stale_temporaries_are_never_overwritten() {
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("rustimeter-collision-{pid}.json"));
        let stale = path.with_extension(format!("{pid}.0.tmp"));
        fs::File::create_new(&stale)
            .unwrap()
            .write_all(b"previous writer")
            .unwrap();
        let cfg = Config {
            opacity: 42,
            ..Config::default()
        };
        cfg.save(&path).unwrap();
        assert_eq!(Config::load(&path), cfg);
        assert_eq!(fs::read(&stale).unwrap(), b"previous writer");
        fs::remove_file(stale).unwrap();
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn custom_fields_keep_at_least_one_and_follow_layout() {
        let mut c = Config::default();
        c.toggle_metric(Module::Cpu, 0);
        assert_eq!(
            c.selected(Module::Cpu).collect::<Vec<_>>(),
            [Metric::Temp, Metric::Power]
        );
        c.layout = Layout::Minimal;
        assert_eq!(c.selection(Module::Cpu), 6);
        c.toggle_metric(Module::Cpu, 2);
        c.toggle_metric(Module::Cpu, 1);
        assert_eq!(c.selection(Module::Cpu), 2);
        assert_eq!(c.selection(Module::Gpu), 3);
        assert!(!c.clock_enabled());
        c.set_clock(true);
        assert!(c.clock_enabled());
        c.set_clock(false);
        assert_eq!(c.selection(Module::Cpu), 2);
        c.move_module(Module::Gpu, -1);
        assert_eq!(
            c.ordered_visible().collect::<Vec<_>>(),
            vec![
                Module::Fps,
                Module::Gpu,
                Module::Cpu,
                Module::Ram,
                Module::Frame
            ]
        );
    }
    #[test]
    fn persistence_and_range_checks() {
        let path =
            std::env::temp_dir().join(format!("rustimeter-test-{}.json", std::process::id()));
        let mut c = Config {
            layout: Layout::Vibrant,
            theme: Theme::Amber,
            position: Some([-200, 30]),
            opacity: 0,
            check_updates: false,
            fields: [1, 6, 3, 1, 1],
            scale: 150,
            click_through: true,
            language: Language::En,
            shortcut: serde_json::from_str(r#""Ctrl + Shift + G""#).unwrap(),
            refresh_ms: 250,
            ..Config::default()
        };
        c.modules.flip(Module::Fps);
        assert!(c.wants_fps());
        c.save(&path).unwrap();
        assert_eq!(Config::load(&path), c);
        c.modules.flip(Module::Frame);
        c.scale = 600;
        c.refresh_ms = 1;
        c.save(&path).unwrap();
        let recovered = Config::load(&path);
        assert_eq!(recovered.scale, 300);
        assert_eq!(recovered.refresh_ms, 500);
        assert!(!recovered.wants_fps());
        fs::write(&path, b"{").unwrap();
        assert_eq!(Config::load(&path), Config::default());
        fs::remove_file(path).unwrap();
    }
}
