//! Settings drawn with the same GDI+ backend, in a separate native window.
//! A single geometry table serves rendering, pointer input and keyboard focus.
use crate::{
    canvas::Canvas,
    config::{Config, Layout, Module, RATES, Theme},
    hud::Hud,
    palette::mix,
    sensors::Provider,
};
pub const WIDTH: f32 = 494.;
pub const HEIGHT: f32 = 656.;
const START: f32 = 161.;
const END: f32 = 401.;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Layout(Layout),
    Theme(Theme),
    Opacity,
    Scale,
    Rate(u32),
    Module(Module),
    Capture,
    Admin,
    Retry,
    Compact,
    Through,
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
            Self::Layout(l) => c.layout = l,
            Self::Theme(t) => c.theme = t,
            Self::Opacity => c.opacity = (t * 100.).round() as u8,
            Self::Scale => c.scale = 75 + 5 * (t * 45.).round() as u16,
            Self::Rate(r) => c.refresh_ms = r,
            Self::Module(m) => c.modules.flip(m),
            Self::Compact => c.compact = !c.compact,
            Self::Through => c.click_through = !c.click_through,
            Self::Capture => c.capture = !c.capture,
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
    let mut list = Vec::with_capacity(26);
    let mut add = |action, x, y, w, h| list.push(Control { action, x, y, w, h });
    add(Done, 445., 30., 30., 30.);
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
    if let Some(code) = hud.fps_error {
        add(if code == 5 { Admin } else { Retry }, 245., 444., 226., 35.);
    }
    if !hud.demo {
        add(Through, 23., 561., 249., 28.);
        add(Compact, 290., 561., 180., 28.);
    }
    add(Info, 22., 619., 121., 35.);
    add(Exit, 155., 619., 130., 35.);
    add(Done, 353., 619., 118., 35.);
    list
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

pub fn paint(c: &Canvas, h: &Hud, hover: Option<Action>, warning: Option<&str>) {
    use Action::*;
    let cfg = h.config;
    let p = cfg.theme.palette();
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
    c.text(57., 29., 19., true, p.text, "Ajustes");
    c.text(144., 31., 11., true, p.dim, "FERRITE HUD");
    let section = |y, s| c.text(23., y, 11., true, p.accent, s);
    section(64., "ESTILO");
    section(134., "PALETA");
    section(356., "MÓDULOS VISIBLES");
    for y in [216., 409., 592.] {
        c.line(&[(23., y), (470., y)], 1., p.track);
    }
    c.text(23., 239., 13., true, p.text, "Opacidad del fondo");
    c.text(23., 276., 13., true, p.text, "Escala del HUD");
    c.text(23., 316., 13., true, p.text, "Actualización");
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
        c.text(30., 435., 13., true, p.text, "Captura de FPS");
    }
    let status = if h.fps_error == Some(5) {
        "ETW · Acceso denegado".into()
    } else if h.fps_error.is_some() {
        "ETW · Error de captura".into()
    } else {
        h.fps_status()
    };
    c.text(30., 457., 12., false, p.dim, &status);
    c.rect(16., 480., 461., 58., 10., p.panel);
    let source = h.sample.provider;
    let active = source != Provider::Windows;
    c.dot(35., 498., 4., if active { p.accent } else { p.dim });
    c.text(
        48.,
        497.,
        13.,
        true,
        p.text,
        &format!("Sensores CPU · {}", source.name()),
    );
    let details = if !active {
        "Abre HWiNFO o LibreHardwareMonitor para ver °C y W.".into()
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
        format!("Temperatura   {t}       Potencia   {w}")
    };
    c.text(30., 519., 12., false, p.dim, &details);
    if h.demo {
        c.text(
            23.,
            560.,
            13.,
            true,
            p.accent,
            "DEMO · No se guardan los cambios",
        );
    }
    if let Some(w) = warning {
        c.text(23., 580., 11., true, p.accent, w);
    } else if !h.demo {
        c.text(
            48.,
            581.,
            11.,
            false,
            p.dim,
            "Ctrl + Alt + F8 para recuperar el control",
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
            Capture => check(cfg.capture, "Captura de FPS · ETW"),
            Through => check(cfg.click_through, "Dejar pasar clics"),
            Compact => check(cfg.compact, "Ocultar cabecera"),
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
                c.text(x + 43., y, 13., true, p.bg, "Listo");
            }
            Admin | Retry | Info | Exit => {
                let (title, left) = match action {
                    Admin => ("Reiniciar con permisos (Admin)", 20.),
                    Retry => ("Reintentar captura", 56.),
                    Info => ("Diagnóstico", 22.),
                    _ => ("Cerrar HUD", 28.),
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
        assert!(hit(&h, 310., 446.).is_none());
        h.fps_error = Some(5);
        assert_eq!(hit(&h, 310., 446.), Some(Action::Admin));
        assert_eq!(hit(&h, 185., 99.), Some(Action::Layout(Layout::Minimal)));
        Action::Opacity.change(&mut h.config, 10.);
        assert_eq!(h.config.opacity, 0);
        Action::Scale.change(&mut h.config, 500.);
        assert_eq!(h.config.scale, 300);
    }
}
