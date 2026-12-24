//! One system-wide toggle. Key recording reads only messages for the settings window.
use serde::{Deserialize, Serialize};
use windows_sys::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "serde_json::Value", into = "String")]
pub struct Shortcut {
    modifiers: u32,
    key: u16,
}

impl Default for Shortcut {
    fn default() -> Self {
        Self {
            modifiers: MOD_CONTROL | MOD_ALT,
            key: VK_F8,
        }
    }
}

const MODIFIERS: [(u32, u16, &str); 3] = [
    (MOD_CONTROL, VK_CONTROL, "Ctrl"),
    (MOD_ALT, VK_MENU, "Alt"),
    (MOD_SHIFT, VK_SHIFT, "Shift"),
];
const EXTRA: [(u16, &str); 9] = [
    (VK_INSERT, "Insert"),
    (VK_DELETE, "Delete"),
    (VK_HOME, "Home"),
    (VK_END, "End"),
    (VK_PRIOR, "PgUp"),
    (VK_NEXT, "PgDn"),
    (VK_SPACE, "Space"),
    (VK_PAUSE, "Pause"),
    (VK_SCROLL, "Scroll"),
];

fn key_name(key: u16) -> Option<String> {
    match key {
        VK_A..=VK_Z | VK_0..=VK_9 => Some((key as u8 as char).to_string()),
        VK_F1..=VK_F24 => Some(format!("F{}", key - VK_F1 + 1)),
        _ => EXTRA
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, s)| s.to_string()),
    }
}

impl Shortcut {
    fn new(modifiers: u32, key: u16) -> Option<Self> {
        let function = (VK_F1..=VK_F24).contains(&key);
        if key == VK_F12
            || (!function && modifiers == 0)
            || (modifiers & MOD_ALT != 0 && key == VK_F4)
            || (modifiers & MOD_ALT != 0 && modifiers & MOD_CONTROL != 0 && key == VK_DELETE)
            || key_name(key).is_none()
        {
            return None;
        }
        Some(Self { modifiers, key })
    }

    pub fn from_keydown(key: u16) -> Option<Self> {
        let pressed = |k: u16| unsafe { GetKeyState(k.into()) < 0 };
        if pressed(VK_LWIN) || pressed(VK_RWIN) {
            return None;
        }
        let mut modifiers = 0;
        for (flag, vk, _) in MODIFIERS {
            if pressed(vk) {
                modifiers |= flag;
            }
        }
        Self::new(modifiers, key)
    }

    fn parse(s: &str) -> Option<Self> {
        let mut parts = s.split('+').map(str::trim);
        let last = parts.next_back()?;
        let mut modifiers = 0;
        for part in parts {
            let (flag, _, _) = MODIFIERS
                .iter()
                .find(|(_, _, name)| part.eq_ignore_ascii_case(name))?;
            if modifiers & flag != 0 {
                return None;
            }
            modifiers |= flag;
        }
        let key = match last.as_bytes() {
            [c] if c.is_ascii_alphanumeric() => c.to_ascii_uppercase().into(),
            [b'F' | b'f', ..] => {
                let n = last[1..]
                    .parse::<u16>()
                    .ok()
                    .filter(|n| (1..=24).contains(n))?;
                VK_F1 + n - 1
            }
            _ => {
                EXTRA
                    .iter()
                    .find(|(_, name)| last.eq_ignore_ascii_case(name))?
                    .0
            }
        };
        Self::new(modifiers, key)
    }

    pub fn label(self) -> String {
        let mut s = String::new();
        for (flag, _, name) in MODIFIERS {
            if self.modifiers & flag != 0 {
                s.push_str(name);
                s.push_str(" + ");
            }
        }
        s.push_str(&key_name(self.key).expect("validated shortcut"));
        s
    }
}

impl From<serde_json::Value> for Shortcut {
    fn from(value: serde_json::Value) -> Self {
        value.as_str().and_then(Self::parse).unwrap_or_default()
    }
}
impl From<Shortcut> for String {
    fn from(shortcut: Shortcut) -> Self {
        shortcut.label()
    }
}

/// Switch between two IDs. Reserve the candidate before releasing the old one,
/// so a conflict can never leave a transparent HUD without its recovery key.
#[derive(Default)]
pub struct Binding(Option<(i32, Shortcut)>);
impl Binding {
    pub fn active(&self) -> bool {
        self.0.is_some()
    }
    pub fn matches(&self, id: usize) -> bool {
        self.0.is_some_and(|(active, _)| active as usize == id)
    }
    pub fn bind(&mut self, h: HWND, shortcut: Shortcut) -> bool {
        if self.0.is_some_and(|(_, key)| key == shortcut) {
            return true;
        }
        let id = if self.matches(1) { 2 } else { 1 };
        if unsafe {
            RegisterHotKey(
                h,
                id,
                shortcut.modifiers | MOD_NOREPEAT,
                shortcut.key.into(),
            )
        } == 0
        {
            return false;
        }
        self.clear(h);
        self.0 = Some((id, shortcut));
        true
    }
    pub fn clear(&mut self, h: HWND) {
        if let Some((id, _)) = self.0.take() {
            unsafe {
                UnregisterHotKey(h, id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_round_trip_and_reserved_keys() {
        for s in [
            "F9",
            "Ctrl + Shift + G",
            "Alt + 4",
            "Ctrl + Alt + Insert",
            "Ctrl + Alt + Shift + F24",
        ] {
            let key = Shortcut::parse(s).unwrap();
            assert_eq!(key.label(), s);
            assert_eq!(
                serde_json::from_str::<Shortcut>(&serde_json::to_string(&key).unwrap()).unwrap(),
                key
            );
        }
        for s in [
            "Ctrl",
            "g",
            "7",
            "F0",
            "F12",
            "F25",
            "Alt+F4",
            "Ctrl+Alt+Delete",
            "Win+G",
            "Ctrl+Ctrl+X",
            "Alt+",
            "Shift+Tab",
        ] {
            assert_eq!(Shortcut::parse(s), None, "{s}");
        }
    }
    #[test]
    fn conflict_keeps_current_binding_and_replacement_frees_it() {
        // Use the test thread's message queue, without sending global keystrokes.
        let h = std::ptr::null_mut();
        let a = Shortcut::parse("Ctrl+Shift+Alt+F22").unwrap();
        let b = Shortcut::parse("Ctrl+Shift+Alt+F23").unwrap();
        let mut binding = Binding::default();
        assert!(binding.bind(h, a));
        assert!(binding.bind(h, a));
        let reserve =
            |key: Shortcut| unsafe { RegisterHotKey(h, 88, key.modifiers, key.key.into()) != 0 };
        assert!(reserve(b));
        assert!(!binding.bind(h, b));
        assert!(binding.matches(1));
        assert!(!reserve(a));
        unsafe {
            UnregisterHotKey(h, 88);
        }
        assert!(binding.bind(h, b));
        assert!(binding.matches(2));
        assert!(!binding.matches(1));
        assert!(reserve(a));
        unsafe {
            UnregisterHotKey(h, 88);
        }
        binding.clear(h);
        assert!(reserve(b));
        unsafe {
            UnregisterHotKey(h, 88);
        }
    }
}
