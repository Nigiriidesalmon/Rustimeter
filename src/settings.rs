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
pub const HEIGHT: f32 = 650.;
const START: f32 = 161.;
const END: f32 = 401.;
const ACCENTS: [Option<u32>; 7] = [
    None,
    Some(0x4be4ae),
    Some(0x6acfff),
    Some(0xc795ff),
    Some(0xffae45),
    Some(0xff6b8b),
    Some(0xf4f7fa),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Appearance,
    Sensors,
    System,
}
impl Tab {
    pub const ALL: [Self; 3] = [Self::Appearance, Self::Sensors, Self::System];
    pub fn label(self, l: Language) -> &'static str {
        match self {
            Self::Appearance => l.text("Aspecto", "Appearance"),
            Self::Sensors => l.text("Módulos", "Modules"),
            Self::System => l.text("Sistema", "System"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    SetLanguage(Language),
    Tab(Tab),
    Shortcut,
    ResetShortcut,
    Layout(Layout),
    Theme(Theme),
    Accent(Option<u32>),
    Opacity,
    Scale,
    Rate(u32),
    TextOnly,
    Module(Module),
    MoveModule(Module, isize),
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
    ResetOrder,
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
            Self::Accent(color) => c.accent = color,
            Self::Opacity => c.opacity = (t * 100.).round() as u8,
            Self::Scale => c.scale = 75 + 5 * (t * 45.).round() as u16,
            Self::Rate(r) => c.refresh_ms = r,
            Self::TextOnly => c.text_only = !c.text_only,
            Self::Field(m, i) => c.toggle_metric(m, i),
            Self::ResetOrder => c.order = Module::ALL,
            Self::ResetFields => c.fields = [0; 5],
            Self::Module(m) => c.modules.flip(m),
            Self::MoveModule(m, delta) => c.move_module(m, delta),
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
        for (row, m) in hud.config.order.into_iter().enumerate() {
            for i in 0..m.metrics().len() {
                add(
                    Field(m, i),
                    31. + i as f32 * 110.,
                    162. + row as f32 * 90.,
                    106.,
                    30.,
                );
            }
        }
        add(ResetFields, 22., 614., 200., 35.);
        add(EditFields, 319., 614., 151., 35.);
        return list;
    }
    add(SetLanguage(Language::Es), 258., 30., 84., 29.);
    add(SetLanguage(Language::En), 348., 30., 84., 29.);
    for (i, t) in self::Tab::ALL.into_iter().enumerate() {
        add(Tab(t), 22. + 152. * i as f32, 74., 146., 30.);
    }
    match hud.settings_tab {
        self::Tab::Appearance => {
            for (i, l) in crate::config::Layout::ALL.into_iter().enumerate() {
                add(Layout(l), 22. + 152. * i as f32, 148., 146., 36.);
            }
            for (i, t) in crate::config::Theme::ALL.into_iter().enumerate() {
                add(
                    Theme(t),
                    22. + 152. * (i % 3) as f32,
                    211. + 35. * (i / 3) as f32,
                    146.,
                    30.,
                );
            }
            for (i, color) in ACCENTS.into_iter().enumerate() {
                add(
                    Accent(color),
                    22. + if i == 0 {
                        0.
                    } else {
                        78. + (i - 1) as f32 * 63.
                    },
                    308.,
                    if i == 0 { 70. } else { 56. },
                    26.,
                );
            }
            add(Opacity, START - 8., 362., END - START + 16., 28.);
            add(Scale, START - 8., 402., END - START + 16., 28.);
            for (i, ms) in RATES.into_iter().enumerate() {
                add(Rate(ms), 151. + 109. * i as f32, 445., 102., 31.);
            }
            add(TextOnly, 23., 506., 220., 28.);
            if !hud.demo {
                add(Compact, 258., 506., 212., 28.);
                add(Through, 23., 544., 249., 28.);
            }
        }
        self::Tab::Sensors => {
            if hud.config.order != crate::config::Module::ALL {
                add(ResetOrder, 305., 547., 165., 28.);
            }
            add(EditFields, 305., 116., 165., 27.);
            for (i, m) in hud.config.order.into_iter().enumerate() {
                let y = 161. + i as f32 * 44.;
                add(Module(m), 30., y, 145., 28.);
                if i > 0 {
                    add(MoveModule(m, -1), 402., y, 28., 24.);
                }
                if i < 4 {
                    add(MoveModule(m, 1), 434., y, 28., 24.);
                }
            }
            if !hud.demo {
                add(Capture, 23., 400., 213., 27.);
            }
            if let Some(code) = hud.fps_error {
                add(if code == 5 { Admin } else { Retry }, 245., 413., 226., 34.);
            }
            add(CpuClock, 318., 472., 152., 26.);
            if needs_cpu_admin(hud) {
                add(CpuAdmin, 320., 502., 148., 24.);
            }
        }
        self::Tab::System => {
            add(Shortcut, 155., 150., 205., 32.);
            add(ResetShortcut, 367., 150., 104., 32.);
            add(Startup, 23., 258., 445., 30.);
            add(Updates, 23., 298., 300., 30.);
            if !matches!(
                hud.update,
                crate::updater::State::Checking | crate::updater::State::Downloading
            ) {
                add(CheckNow, 332., 298., 139., 29.);
            }
            if matches!(hud.update, crate::updater::State::Available(_)) {
                add(Install, 251., 334., 220., 28.);
            }
        }
    }
    add(Info, 22., 614., 121., 35.);
    add(Exit, 155., 614., 130., 35.);
    add(Done, 353., 614., 118., 35.);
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
    let p = cfg.theme.palette_with(cfg.accent);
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
            92.,
            12.,
            false,
            p.dim,
            lang.text(
                "Deja una opción marcada. Para ocultar toda la fila, desactiva el módulo.",
                "Keep one metric selected. To hide a whole row, turn off the module.",
            ),
        );
        for (i, m) in cfg.order.into_iter().enumerate() {
            let top = 115. + 90. * i as f32;
            c.rect(20., top, 452., 78., 10., p.panel);
            c.text(34., top + 20., 14., true, p.accent, m.label());
            let note = if !cfg.modules.has(m) {
                lang.text("Oculto", "Hidden")
            } else if cfg.fields[m as usize] == 0 {
                lang.text("Automático", "Automatic")
            } else {
                lang.text("Personalizado", "Custom")
            };
            c.text(365., top + 20., 11., true, p.dim, note);
        }
    } else {
        c.line(&[(23., 98.), (470., 98.)], 1., p.track);
        c.line(&[(23., 582.), (470., 582.)], 1., p.track);
        match h.settings_tab {
            self::Tab::Appearance => {
                section(116., lang.text("ESTILO", "LAYOUT"));
                section(186., lang.text("PALETA", "THEME"));
                section(282., lang.text("COLOR DE ACENTO", "ACCENT COLOR"));
                c.line(&[(23., 335.), (470., 335.)], 1., p.track);
                c.text(
                    23.,
                    362.,
                    13.,
                    true,
                    p.text,
                    lang.text("Opacidad del fondo", "Background opacity"),
                );
                c.text(
                    23.,
                    402.,
                    13.,
                    true,
                    p.text,
                    lang.text("Escala del HUD", "HUD scale"),
                );
                c.text(
                    23.,
                    445.,
                    13.,
                    true,
                    p.text,
                    lang.text("Actualización", "Refresh interval"),
                );
                c.text(
                    422.,
                    362.,
                    13.,
                    true,
                    p.accent,
                    &format!("{} %", cfg.opacity),
                );
                c.text(422., 402., 13., true, p.accent, &format!("{} %", cfg.scale));
                c.line(&[(23., 478.), (470., 478.)], 1., p.track);
                if h.demo {
                    c.text(
                        258.,
                        506.,
                        13.,
                        true,
                        p.accent,
                        lang.text("DEMO · Cambios temporales", "DEMO · Temporary changes"),
                    );
                }
            }
            self::Tab::Sensors => {
                section(
                    116.,
                    lang.text("MÓDULOS VISIBLES Y ORDEN", "VISIBLE MODULES & ORDER"),
                );
                for (i, m) in cfg.order.into_iter().enumerate() {
                    let top = 142. + i as f32 * 44.;
                    c.rect(20., top, 452., 38., 8., p.panel);
                    let note = if !cfg.modules.has(m) {
                        lang.text("Oculto", "Hidden")
                    } else if cfg.fields[m as usize] == 0 {
                        lang.text("Automático", "Automatic")
                    } else {
                        lang.text("Personalizado", "Custom")
                    };
                    c.text(210., top + 19., 11., true, p.dim, note);
                }
                c.line(&[(23., 370.), (470., 370.)], 1., p.track);
                c.rect(16., 382., 461., 62., 10., p.panel);
                if h.demo {
                    c.text(
                        30.,
                        400.,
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
                c.text(30., 425., 12., false, p.dim, &status);
                c.rect(16., 454., 461., 70., 10., p.panel);
                let source = h.sample.provider;
                let active = !matches!(source, Provider::Windows | Provider::Fallback(_));
                c.dot(35., 472., 4., if active { p.accent } else { p.dim });
                c.text(
                    48.,
                    472.,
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
                c.text(30., 500., 12., false, p.dim, &details);
            }
            self::Tab::System => {
                c.line(&[(23., 374.), (470., 374.)], 1., p.track);
                section(398., lang.text("PERFIL ACTUAL", "CURRENT PROFILE"));
                c.rect(22., 418., 449., 100., 10., p.panel);
                c.text(
                    36.,
                    440.,
                    14.,
                    true,
                    p.text,
                    &format!(
                        "{}  ·  {}  ·  {} %",
                        cfg.layout.label(),
                        cfg.theme.label(),
                        cfg.scale
                    ),
                );
                let order = cfg
                    .ordered_visible()
                    .map(|m| m.label())
                    .collect::<Vec<_>>()
                    .join("   /   ");
                c.text(
                    36.,
                    468.,
                    12.,
                    true,
                    p.accent,
                    if order.is_empty() {
                        lang.text("Sin módulos visibles", "No visible modules")
                    } else {
                        &order
                    },
                );
                c.text(
                    36.,
                    495.,
                    12.,
                    false,
                    p.dim,
                    &format!(
                        "Rustimeter v{}   ·   Windows x64   ·   {} ms",
                        env!("CARGO_PKG_VERSION"),
                        cfg.refresh_ms
                    ),
                );
                section(118., lang.text("ATAJO DE TECLADO", "SHORTCUT"));
                c.text(
                    23.,
                    150.,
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
                    182.,
                    11.,
                    warning.is_some(),
                    if warning.is_some() || recording {
                        p.accent
                    } else {
                        p.dim
                    },
                    warning.unwrap_or(hint),
                );
                c.line(&[(23., 206.), (470., 206.)], 1., p.track);
                section(
                    224.,
                    lang.text("INICIO Y ACTUALIZACIONES", "STARTUP & UPDATES"),
                );
            }
        }
    }
    if let Some(message) =
        warning.filter(|_| h.settings_tab != self::Tab::System || h.editing_fields)
    {
        c.text(23., 570., 11., true, p.accent, message);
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
            Tab(tab) => {
                let on = h.settings_tab == tab;
                button(on);
                if tab == self::Tab::System
                    && matches!(h.update, crate::updater::State::Available(_))
                {
                    c.dot(x + w - 14., y, 4., p.accent);
                }
                c.text(
                    x + 34.,
                    y,
                    13.,
                    true,
                    if on { p.accent } else { p.text },
                    tab.label(lang),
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
            Accent(color) => {
                let on = cfg.accent == color;
                button(on);
                if let Some(rgb) = color {
                    c.dot(x + w / 2., y, 7., 0xff00_0000 | rgb);
                } else {
                    c.text(
                        x + 19.,
                        y,
                        12.,
                        true,
                        if on { p.accent } else { p.text },
                        "Auto",
                    );
                }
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
            TextOnly => check(
                cfg.text_only,
                lang.text("Sin fondo con sombra", "Transparent with shadow"),
            ),
            Module(m) => check(cfg.modules.has(m), m.label()),
            MoveModule(_, delta) => {
                button(false);
                let col = if over { p.accent } else { p.text };
                if delta < 0 {
                    c.line(
                        &[(x + 9., y + 3.), (x + 14., y - 3.), (x + 19., y + 3.)],
                        1.6,
                        col,
                    );
                } else {
                    c.line(
                        &[(x + 9., y - 3.), (x + 14., y + 3.), (x + 19., y - 3.)],
                        1.6,
                        col,
                    );
                }
            }
            Capture => check(
                cfg.capture,
                lang.text("Captura de FPS · ETW", "FPS capture · ETW"),
            ),
            CpuClock => check(
                cfg.clock_enabled(),
                lang.text("Frecuencia CPU", "CPU clock"),
            ),
            Field(m, i) => check(cfg.selection(m) & (1 << i) != 0, m.metrics()[i].label(lang)),
            EditFields | ResetFields | ResetOrder | CheckNow => {
                let label = match action {
                    EditFields if h.editing_fields => lang.text("Volver", "Back"),
                    EditFields => lang.text("Elegir métricas", "Choose metrics"),
                    ResetOrder => lang.text("Restaurar orden", "Reset order"),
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
                        c.text(26., 334., 12., false, p.dim, &format!("WinHTTP · {code}"));
                        continue;
                    }
                    BadHash => {
                        lang.text("SHA-256 inválido · cancelado", "Invalid SHA-256 · canceled")
                    }
                    Elevated => lang.text(
                        "Abre sin Admin para actualizar",
                        "Run without admin to update",
                    ),
                    Idle => lang.text("Sin comprobar", "Not checked"),
                    Available(_) => lang.text("Nueva versión disponible", "New version available"),
                };
                c.text(26., 334., 12., false, p.dim, note);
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
    fn metric_controls_follow_order_and_reset_keeps_fields() {
        let mut h = Hud::new(Config::default(), true);
        h.settings_tab = Tab::Sensors;
        h.config.fields[Module::Cpu as usize] = 6;
        Action::MoveModule(Module::Cpu, -1).change(&mut h.config, 0.);
        assert_eq!(hit(&h, 340., 547.), Some(Action::ResetOrder));
        h.editing_fields = true;
        assert_eq!(hit(&h, 45., 162.), Some(Action::Field(Module::Cpu, 0)));
        Action::ResetOrder.change(&mut h.config, 0.);
        assert_eq!(h.config.order, Module::ALL);
        assert_eq!(h.config.selection(Module::Cpu), 6);
    }
    #[test]
    fn settings_hit_and_permission_state() {
        let mut h = Hud::new(Config::default(), false);
        assert_eq!(hit(&h, 282., 30.), Some(Action::SetLanguage(Language::Es)));
        assert_eq!(hit(&h, 404., 30.), Some(Action::SetLanguage(Language::En)));
        assert_eq!(hit(&h, 185., 148.), Some(Action::Layout(Layout::Minimal)));
        assert_eq!(hit(&h, 45., 506.), Some(Action::TextOnly));
        Action::TextOnly.change(&mut h.config, 0.);
        assert!(h.config.text_only);
        assert_eq!(hit(&h, 120., 308.), Some(Action::Accent(Some(0x4be4ae))));
        Action::Opacity.change(&mut h.config, 10.);
        assert_eq!(h.config.opacity, 0);
        Action::Scale.change(&mut h.config, 500.);
        assert_eq!(h.config.scale, 300);

        h.settings_tab = Tab::Sensors;
        assert_eq!(hit(&h, 340., 472.), Some(Action::CpuClock));
        Action::CpuClock.change(&mut h.config, 0.);
        assert!(!h.config.cpu_clock);
        assert_eq!(
            hit(&h, 440., 161.),
            Some(Action::MoveModule(Module::Fps, 1))
        );
        assert!(hit(&h, 310., 413.).is_none());
        h.fps_error = Some(5);
        assert_eq!(hit(&h, 310., 413.), Some(Action::Admin));
        h.sample.pawn = crate::sensors::PawnStatus::Open(5);
        assert_eq!(hit(&h, 340., 502.), Some(Action::CpuAdmin));

        h.settings_tab = Tab::System;
        assert_eq!(hit(&h, 210., 150.), Some(Action::Shortcut));
        assert_eq!(hit(&h, 397., 150.), Some(Action::ResetShortcut));
        assert_eq!(
            next(&h, Some(Action::Shortcut), false),
            Action::ResetShortcut
        );
        assert_eq!(hit(&h, 45., 258.), Some(Action::Startup));
        assert_eq!(hit(&h, 45., 298.), Some(Action::Updates));
        h.update = crate::updater::State::Available("v1.0.0".into());
        assert_eq!(hit(&h, 300., 334.), Some(Action::Install));
        assert_eq!(hit(&h, 350., 298.), Some(Action::CheckNow));
        h.update = crate::updater::State::Checking;
        assert_eq!(hit(&h, 350., 298.), None);

        h.editing_fields = true;
        assert_eq!(hit(&h, 45., 252.), Some(Action::Field(Module::Cpu, 0)));
        assert_eq!(hit(&h, 355., 614.), Some(Action::EditFields));
        h.editing_fields = false;
        assert_eq!(hit(&h, 180., 614.), Some(Action::Exit));
    }
}
