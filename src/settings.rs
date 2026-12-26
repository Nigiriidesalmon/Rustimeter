//! Settings drawn with the same GDI+ backend, in a separate native window.
//! A single geometry table serves rendering, pointer input and keyboard focus.
use crate::{
    canvas::Canvas,
    config::{Config, Language, Layout, Module, RATES, Theme},
    hud::Hud,
    palette::mix,
    sensors::Provider,
};
pub const WIDTH: f32 = 494.;
pub const HEIGHT: f32 = 816.;
const START: f32 = 161.;
const END: f32 = 401.;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    SetLanguage(Language),
    Shortcut,
    ResetShortcut,
    Layout(Layout),
    Theme(Theme),
    Opacity,
    Scale,
    Rate(u32),
    Module(Module),
    Capture,
    CpuClock,
    CpuAdmin,
    Admin,
    Retry,
    Compact,
    Through,
    EditFields,
    Field(Module, usize),
    ResetFields,
    CheckNow,
    Updates,
    Install,
    Startup,
    Done,
    Exit,
    Info,
}
impl Action {
    pub fn slider(&self) -> bool {
        matches!(self, Self::Scale | Self::Opacity)
    }
    pub fn change(self, c: &mut Config, x: f32) {
        let t = ((x - START) / (END - START)).clamp(0., 1.);
        match self {
            Self::SetLanguage(lang) => c.language = lang,
            Self::Layout(l) => c.layout = l,
            Self::Theme(t) => c.theme = t,
            Self::Opacity => c.opacity = (t * 100.).round() as u8,
            Self::Scale => c.scale = 75 + 5 * (t * 45.).round() as u16,
            Self::Rate(r) => c.refresh_ms = r,
            Self::Field(m, i) => c.toggle_metric(m, i),
            Self::ResetFields => c.fields = [0; 5],
            Self::Module(m) => c.modules.flip(m),
            Self::Compact => c.compact = !c.compact,
            Self::Through => c.click_through = !c.click_through,
            Self::Capture => c.capture = !c.capture,
            Self::Updates => c.check_updates = !c.check_updates,
            Self::CpuClock => c.set_clock(!c.clock_enabled()),
            _ => {}
        }
    }
}
#[derive(Clone, Copy)]
struct Control {
    action: Action,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
impl Control {
    fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && (y - self.y).abs() <= self.h / 2.
    }
}
fn controls(hud: &Hud) -> Vec<Control> {
    use Action::*;
    let mut list = Vec::with_capacity(32);
    let mut add = |action, x, y, w, h| list.push(Control { action, x, y, w, h });
    add(Done, 445., 30., 30., 30.);
    if hud.editing_fields {
        for (row, m) in crate::config::Module::ALL.into_iter().enumerate() {
            for i in 0..m.metrics().len() {
                add(
                    Field(m, i),
                    31. + i as f32 * 110.,
                    171. + row as f32 * 117.,
                    106.,
                    34.,
                );
            }
        }
        add(ResetFields, 22., 735., 200., 38.);
        add(EditFields, 319., 735., 151., 38.);
        return list;
    }
    add(EditFields, 311., 354., 160., 27.);
    add(SetLanguage(Language::Es), 258., 30., 84., 29.);
    add(SetLanguage(Language::En), 348., 30., 84., 29.);
    for (i, l) in crate::config::Layout::ALL.into_iter().enumerate() {
        add(Layout(l), 22. + 152. * i as f32, 99., 146., 36.);
    }
    for (i, t) in crate::config::Theme::ALL.into_iter().enumerate() {
        add(
            Theme(t),
            22. + 152. * (i % 3) as f32,
            159. + 35. * (i / 3) as f32,
            146.,
            30.,
        );
    }
    add(Opacity, START - 8., 239., END - START + 16., 28.);
    add(Scale, START - 8., 276., END - START + 16., 28.);
    for (i, ms) in RATES.into_iter().enumerate() {
        add(Rate(ms), 151. + 109. * i as f32, 316., 102., 31.);
    }
    for (i, m) in crate::config::Module::ALL.into_iter().enumerate() {
        add(
            Module(m),
            22. + 81. * i as f32,
            385.,
            if i == 4 { 126. } else { 75. },
            30.,
        );
    }
    if !hud.demo {
        add(Capture, 23., 436., 213., 27.);
    }
    add(CpuClock, 318., 497., 152., 26.);
    if needs_cpu_admin(hud) {
        add(CpuAdmin, 320., 521., 148., 23.);
    }
    if let Some(code) = hud.fps_error {
        add(if code == 5 { Admin } else { Retry }, 245., 444., 226., 35.);
    }
    if !hud.demo {
        add(Through, 23., 561., 249., 28.);
        add(Compact, 290., 561., 180., 28.);
    }
    add(Shortcut, 155., 599., 205., 32.);
    add(ResetShortcut, 367., 599., 104., 32.);
    add(Startup, 23., 662., 445., 30.);
    add(Updates, 23., 698., 300., 30.);
    if !matches!(
        hud.update,
        crate::updater::State::Checking | crate::updater::State::Downloading
    ) {
        add(CheckNow, 332., 698., 139., 29.);
    }
    if matches!(hud.update, crate::updater::State::Available(_)) {
        add(Install, 251., 731., 220., 28.);
    }
    add(Info, 22., 779., 121., 35.);
    add(Exit, 155., 779., 130., 35.);
    add(Done, 353., 779., 118., 35.);
    list
}
pub fn needs_cpu_admin(h: &Hud) -> bool {
    !h.demo && h.sample.pawn == crate::sensors::PawnStatus::Open(5) && !h.sample.sensors.valid()
}
pub fn hit(h: &Hud, x: f32, y: f32) -> Option<Action> {
    controls(h)
        .into_iter()
        .find(|c| c.contains(x, y))
        .map(|c| c.action)
}
pub fn next(h: &Hud, current: Option<Action>, back: bool) -> Action {
    let mut buttons = controls(h);
    buttons.remove(0);
    let n = buttons.len();
    let i = buttons.iter().position(|b| Some(b.action) == current);
    buttons[match i {
        Some(i) if back => (i + n - 1) % n,
        Some(i) => (i + 1) % n,
        None if back => n - 1,
        None => 0,
    }]
    .action
}

pub fn paint(c: &Canvas, h: &Hud, hover: Option<Action>, warning: Option<&str>, recording: bool) {
    use Action::*;
    let cfg = h.config;
    let p = cfg.theme.palette();
    let lang = cfg.language;
    c.clear();
    c.rect(0., 0., WIDTH - 1., HEIGHT - 1., 17., p.track);
    c.rect(1., 1., WIDTH - 3., HEIGHT - 3., 16., p.bg);
    c.line(
        &[
            (22., 31.),
            (27., 31.),
            (31., 22.),
            (36., 38.),
            (40., 28.),
            (45., 28.),
        ],
        2.5,
        p.accent,
    );
    c.text(
        57.,
        29.,
        19.,
        true,
        p.text,
        lang.text("Ajustes", "Settings"),
    );
    c.text(148., 31., 11., true, p.dim, "RUSTIMETER");
    let section = |y, s| c.text(23., y, 11., true, p.accent, s);
    if h.editing_fields {
        section(69., lang.text("MÉTRICAS POR MÓDULO", "METRICS BY MODULE"));
        c.text(
            23.,
            94.,
            12.,
            false,
            p.dim,
            lang.text(
                "Deja una opción marcada. Para ocultar toda la fila, desactiva el módulo.",
                "Keep one metric selected. To hide a whole row, turn off the module.",
            ),
        );
        for (i, m) in crate::config::Module::ALL.into_iter().enumerate() {
            let top = 117. + 117. * i as f32;
            c.rect(20., top, 452., 102., 10., p.panel);
            c.text(34., top + 22., 14., true, p.accent, m.label());
            let note = if !cfg.modules.has(m) {
                lang.text("Oculto", "Hidden")
            } else if cfg.fields[m as usize] == 0 {
                lang.text("Automático", "Automatic")
            } else {
                lang.text("Personalizado", "Custom")
            };
            c.text(365., top + 22., 11., true, p.dim, note);
            let sub = match m {
                crate::config::Module::Cpu => lang.text(
                    "Carga, temperatura, consumo y frecuencia",
                    "Load, temperature, power and clock",
                ),
                crate::config::Module::Gpu => lang.text(
                    "Carga, temperatura, consumo y memoria de vídeo",
                    "Load, temperature, power and video memory",
                ),
                crate::config::Module::Ram => lang.text(
                    "Memoria ocupada, porcentaje y capacidad",
                    "Used memory, percentage and capacity",
                ),
                crate::config::Module::Fps => lang.text(
                    "Fotogramas por segundo y 1% Low",
                    "Frames per second and 1% low",
                ),
                crate::config::Module::Frame => lang.text(
                    "Tiempo por fotograma y origen de la captura",
                    "Frame time and capture source",
                ),
            };
            c.text(34., top + 84., 11., false, p.dim, sub);
        }
    } else {
        section(64., lang.text("ESTILO", "LAYOUT"));
        section(134., lang.text("PALETA", "THEME"));
        section(356., lang.text("MÓDULOS VISIBLES", "VISIBLE MODULES"));
        for y in [216., 409., 752.] {
            c.line(&[(23., y), (470., y)], 1., p.track);
        }
        c.text(
            23.,
            239.,
            13.,
            true,
            p.text,
            lang.text("Opacidad del fondo", "Background opacity"),
        );
        c.text(
            23.,
            276.,
            13.,
            true,
            p.text,
            lang.text("Escala del HUD", "HUD scale"),
        );
        c.text(
            23.,
            316.,
            13.,
            true,
            p.text,
            lang.text("Actualización", "Refresh interval"),
        );
        c.text(
            422.,
            239.,
            13.,
            true,
            p.accent,
            &format!("{} %", cfg.opacity),
        );
        c.text(422., 276., 13., true, p.accent, &format!("{} %", cfg.scale));
        c.rect(16., 418., 461., 56., 10., p.panel);
        if h.demo {
            c.text(
                30.,
                435.,
                13.,
                true,
                p.text,
                lang.text("Captura de FPS", "FPS capture"),
            );
        }
        let status = if h.fps_error == Some(5) {
            lang.text("ETW · Acceso denegado", "ETW · Access denied")
                .into()
        } else if h.fps_error.is_some() {
            lang.text("ETW · Error de captura", "ETW · Capture failed")
                .into()
        } else {
            h.fps_status()
        };
        c.text(30., 457., 12., false, p.dim, &status);
        c.rect(16., 480., 461., 58., 10., p.panel);
        let source = h.sample.provider;
        let active = !matches!(source, Provider::Windows | Provider::Fallback(_));
        c.dot(35., 498., 4., if active { p.accent } else { p.dim });
        c.text(
            48.,
            497.,
            13.,
            true,
            p.text,
            &format!("CPU · {}", source.name(lang)),
        );
        let details = if needs_cpu_admin(h) {
            lang.text("PawnIO · Acceso denegado (5)", "PawnIO · Access denied (5)")
                .into()
        } else if let Provider::Fallback(issue) = source {
            issue.message(lang)
        } else if !active {
            lang.text(
                "Abre HWiNFO o LibreHardwareMonitor para ver °C y W.",
                "Open HWiNFO or LibreHardwareMonitor to see °C and W.",
            )
            .into()
        } else {
            let t = h
                .sample
                .sensors
                .temp
                .map_or_else(|| "—".into(), |v| format!("{v:.1} °C"));
            let w = h
                .sample
                .sensors
                .power
                .map_or_else(|| "—".into(), |v| format!("{v:.1} W"));
            format!(
                "{}   {t}       {}   {w}",
                lang.text("Temperatura", "Temperature"),
                lang.text("Potencia", "Power")
            )
        };
        c.text(30., 519., 12., false, p.dim, &details);
        if h.demo {
            c.text(
                23.,
                560.,
                13.,
                true,
                p.accent,
                lang.text(
                    "DEMO · No se guardan los cambios",
                    "DEMO · Changes are temporary",
                ),
            );
        }
        c.text(
            23.,
            599.,
            13.,
            true,
            p.text,
            lang.text("Atajo de clics", "Click-through key"),
        );
        let hint = if recording {
            lang.text(
                "Pulsa la combinación nueva o Esc para cancelar.",
                "Press the new shortcut or Esc to cancel.",
            )
        } else {
            lang.text(
                "El atajo activa y desactiva el paso de clics.",
                "The shortcut toggles click-through on and off.",
            )
        };
        c.text(
            23.,
            630.,
            11.,
            warning.is_some(),
            if warning.is_some() || recording {
                p.accent
            } else {
                p.dim
            },
            warning.unwrap_or(hint),
        );
    }
    for control in controls(h) {
        let Control {
            action,
            x,
            y,
            w,
            h: bh,
        } = control;
        let over = hover == Some(action);
        let button = |on: bool| {
            let bg = if on {
                mix(p.bg, p.accent, 0.17)
            } else {
                p.panel
            };
            c.rect(
                x,
                y - bh / 2.,
                w,
                bh,
                7.,
                if on || over { p.accent } else { p.track },
            );
            c.rect(
                x + 1.,
                y - bh / 2. + 1.,
                w - 2.,
                bh - 2.,
                6.,
                if over { mix(bg, p.accent, 0.09) } else { bg },
            );
        };
        let check = |on: bool, label: &str| {
            let color = if on { p.accent } else { p.dim };
            c.rect(
                x + 3.,
                y - 8.,
                16.,
                16.,
                4.,
                if over { p.text } else { color },
            );
            if on {
                c.line(
                    &[(x + 7., y), (x + 10., y + 3.), (x + 15., y - 3.)],
                    2.,
                    p.bg,
                );
            } else {
                c.rect(x + 4.5, y - 6.5, 13., 13., 3., p.bg);
            }
            c.text(
                x + 26.,
                y - 0.5,
                13.,
                true,
                if over { p.accent } else { p.text },
                label,
            );
        };
        match action {
            SetLanguage(locale) => {
                let on = lang == locale;
                button(on);
                c.text(
                    x + 20.,
                    y,
                    12.,
                    true,
                    if on { p.accent } else { p.text },
                    locale.text("Español", "English"),
                );
            }
            Shortcut => {
                button(recording);
                let label = cfg.shortcut.label();
                let title = if recording {
                    lang.text("Pulsa las teclas…", "Press keys…")
                } else {
                    &label
                };
                c.text(
                    x + 13.,
                    y,
                    12.,
                    true,
                    if recording || over { p.accent } else { p.text },
                    title,
                );
                let end = x + w - 19.;
                let ink = if over || recording { p.accent } else { p.dim };
                c.line(
                    &[
                        (end - 5., y + 5.),
                        (end - 4., y + 1.),
                        (end + 3., y - 6.),
                        (end + 6., y - 3.),
                        (end - 1., y + 4.),
                        (end - 5., y + 5.),
                    ],
                    1.3,
                    ink,
                );
                c.line(&[(end + 1., y - 4.), (end + 4., y - 1.)], 1.3, ink);
            }
            ResetShortcut => {
                button(false);
                c.text(
                    x + if lang == Language::Es { 16. } else { 36. },
                    y,
                    12.,
                    true,
                    p.text,
                    lang.text("Restablecer", "Reset"),
                );
            }
            Layout(l) => {
                let on = l == cfg.layout;
                button(on);
                let col = if on { p.accent } else { p.dim };
                let x = x + 15.;
                match l {
                    crate::config::Layout::Cards => {
                        for dy in [-5., 0., 5.] {
                            c.rect(x, y + dy - 1., 15., 2.5, 1., col);
                        }
                    }
                    crate::config::Layout::Minimal => c.rect(x, y - 2., 17., 4., 2., col),
                    crate::config::Layout::Vibrant => {
                        for (i, height) in [7., 13., 10., 16.].iter().enumerate() {
                            c.rect(x + i as f32 * 4., y + 7. - height, 2.4, *height, 1., col);
                        }
                    }
                }
                c.text(
                    x + 26.,
                    y,
                    14.,
                    true,
                    if on { p.accent } else { p.text },
                    l.label(),
                );
            }
            Theme(t) => {
                let on = t == cfg.theme;
                button(on);
                c.dot(x + 16., y, 5., t.palette().accent);
                if t == crate::config::Theme::Thermal {
                    c.dot(x + 21., y, 4., 0xffffd25c);
                    c.dot(x + 26., y, 3., 0xffff6564);
                }
                c.text(
                    x + 34.,
                    y - 0.5,
                    12.,
                    true,
                    if on { p.accent } else { p.text },
                    t.label(),
                );
            }
            Rate(ms) => {
                let on = ms == cfg.refresh_ms;
                button(on);
                c.text(
                    x + 23.,
                    y,
                    13.,
                    true,
                    if on { p.accent } else { p.text },
                    &format!("{ms} ms"),
                );
            }
            Opacity | Scale => {
                let t = if action == Opacity {
                    cfg.opacity as f32 / 100.
                } else {
                    (cfg.scale - 75) as f32 / 225.
                };
                c.bar(START, y, END - START, t * 100., p.track, p.accent);
                let px = START + t * (END - START);
                c.dot(px, y, if over { 9. } else { 7. }, p.accent);
                c.dot(px, y, 3.2, p.bg);
            }
            Module(m) => check(cfg.modules.has(m), m.label()),
            Capture => check(
                cfg.capture,
                lang.text("Captura de FPS · ETW", "FPS capture · ETW"),
            ),
            CpuClock => check(
                cfg.clock_enabled(),
                lang.text("Frecuencia CPU", "CPU clock"),
            ),
            Field(m, i) => check(cfg.selection(m) & (1 << i) != 0, m.metrics()[i].label(lang)),
            EditFields | ResetFields | CheckNow => {
                let label = match action {
                    EditFields if h.editing_fields => lang.text("Volver", "Back"),
                    EditFields => lang.text("Elegir métricas", "Choose metrics"),
                    ResetFields => lang.text("Restablecer métricas", "Reset metrics"),
                    _ => lang.text("Buscar ahora", "Check now"),
                };
                button(action != ResetFields);
                c.text(x + 17., y, 12., true, p.accent, label);
            }
            Updates => {
                use crate::updater::State::*;
                check(
                    cfg.check_updates,
                    lang.text(
                        "Buscar actualizaciones al iniciar",
                        "Check for updates at startup",
                    ),
                );
                let note = match h.update {
                    Current => lang.text("Al día", "Up to date"),
                    Checking => lang.text("Buscando…", "Checking…"),
                    Downloading => {
                        lang.text("Descargando y verificando…", "Downloading and verifying…")
                    }
                    Failed => lang.text("Error al actualizar", "Update failed"),
                    Network(code) => {
                        c.text(26., 731., 12., false, p.dim, &format!("WinHTTP · {code}"));
                        continue;
                    }
                    BadHash => {
                        lang.text("SHA-256 inválido · cancelado", "Invalid SHA-256 · canceled")
                    }
                    Elevated => lang.text(
                        "Abre sin Admin para actualizar",
                        "Run without admin to update",
                    ),
                    Idle => concat!("Rustimeter v", env!("CARGO_PKG_VERSION")),
                    Available(_) => lang.text("Nueva versión disponible", "New version available"),
                };
                c.text(26., 731., 12., false, p.dim, note);
            }
            Install => {
                if let crate::updater::State::Available(tag) = &h.update {
                    button(true);
                    c.text(
                        x + 12.,
                        y,
                        12.,
                        true,
                        p.accent,
                        &format!("{} {tag}", lang.text("Actualizar", "Update")),
                    );
                }
            }
            Startup => {
                use crate::startup::State;
                check(
                    h.startup == State::On,
                    lang.text("Iniciar con Windows", "Start with Windows"),
                );
                let note = match h.startup {
                    State::Moved => {
                        lang.text("Actualizar ruta del programa", "Update executable path")
                    }
                    State::Unavailable => {
                        lang.text("Revisar carpeta de Inicio", "Check Startup folder")
                    }
                    _ => lang.text(
                        "Al iniciar sesión · solo tu usuario",
                        "At sign-in · current user only",
                    ),
                };
                c.text(251., y, 12., false, p.dim, note);
            }
            Through => check(
                cfg.click_through,
                lang.text("Dejar pasar clics", "Click-through"),
            ),
            Compact => check(cfg.compact, lang.text("Ocultar cabecera", "Hide header")),
            Done if y < 40. => {
                if over {
                    c.rect(x, y - 15., 30., 30., 7., p.track);
                }
                c.line(&[(x + 10., y - 5.), (x + 20., y + 5.)], 1.6, p.text);
                c.line(&[(x + 10., y + 5.), (x + 20., y - 5.)], 1.6, p.text);
            }
            Done => {
                c.rect(
                    x,
                    y - bh / 2.,
                    w,
                    bh,
                    8.,
                    if over {
                        mix(p.accent, p.bg, 0.14)
                    } else {
                        p.accent
                    },
                );
                c.text(x + 43., y, 13., true, p.bg, lang.text("Listo", "Done"));
            }
            CpuAdmin => {
                button(true);
                c.text(
                    x + 12.,
                    y,
                    12.,
                    true,
                    p.accent,
                    lang.text("Reiniciar (Admin)", "Restart as admin"),
                );
            }
            Admin | Retry | Info | Exit => {
                let (title, left) = match action {
                    Admin => {
                        if lang == Language::Es {
                            ("Reiniciar con permisos (Admin)", 20.)
                        } else {
                            ("Restart as administrator", 43.)
                        }
                    }
                    Retry => (lang.text("Reintentar captura", "Retry capture"), 56.),
                    Info => (lang.text("Diagnóstico", "Diagnostics"), 22.),
                    _ => (lang.text("Cerrar HUD", "Close HUD"), 28.),
                };
                button(matches!(action, Admin | Retry));
                c.text(
                    x + left,
                    y,
                    12.,
                    true,
                    if matches!(action, Info | Exit) {
                        p.text
                    } else {
                        p.accent
                    },
                    title,
                );
            }
        }
    }
}

pub fn slider_x(t: f32) -> f32 {
    START + (END - START) * t
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_hit_and_permission_state() {
        let mut h = Hud::new(Config::default(), false);
        assert_eq!(hit(&h, 282., 30.), Some(Action::SetLanguage(Language::Es)));
        assert_eq!(hit(&h, 404., 30.), Some(Action::SetLanguage(Language::En)));
        assert_eq!(hit(&h, 210., 599.), Some(Action::Shortcut));
        assert_eq!(hit(&h, 397., 599.), Some(Action::ResetShortcut));
        assert_eq!(
            next(&h, Some(Action::Shortcut), false),
            Action::ResetShortcut
        );
        assert_eq!(hit(&h, 45., 698.), Some(Action::Updates));
        assert_eq!(hit(&h, 300., 698.), Some(Action::Updates));
        h.update = crate::updater::State::Available("v1.0.0".into());
        assert_eq!(hit(&h, 300., 731.), Some(Action::Install));
        assert_eq!(hit(&h, 350., 698.), Some(Action::CheckNow));
        h.update = crate::updater::State::Checking;
        assert_eq!(hit(&h, 350., 698.), None);
        h.editing_fields = true;
        assert_eq!(hit(&h, 45., 288.), Some(Action::Field(Module::Cpu, 0)));
        assert_eq!(hit(&h, 355., 735.), Some(Action::EditFields));
        h.editing_fields = false;
        assert_eq!(hit(&h, 45., 662.), Some(Action::Startup));
        assert_eq!(hit(&h, 180., 779.), Some(Action::Exit));
        assert_eq!(hit(&h, 340., 497.), Some(Action::CpuClock));
        Action::CpuClock.change(&mut h.config, 0.);
        assert!(!h.config.cpu_clock);
        assert!(hit(&h, 310., 446.).is_none());
        h.fps_error = Some(5);
        assert_eq!(hit(&h, 310., 446.), Some(Action::Admin));
        h.sample.pawn = crate::sensors::PawnStatus::Open(5);
        assert_eq!(hit(&h, 340., 521.), Some(Action::CpuAdmin));
        assert_eq!(hit(&h, 185., 99.), Some(Action::Layout(Layout::Minimal)));
        Action::Opacity.change(&mut h.config, 10.);
        assert_eq!(h.config.opacity, 0);
        Action::Scale.change(&mut h.config, 500.);
        assert_eq!(h.config.scale, 300);
    }
}
