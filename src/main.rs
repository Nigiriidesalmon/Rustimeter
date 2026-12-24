#![windows_subsystem = "windows"]
//! Rustimeter — a portable Windows performance panel.
#[cfg(not(all(windows, target_arch = "x86_64")))]
compile_error!("Rustimeter targets 64-bit Windows on x86-64.");

mod canvas;
mod config;
mod fps;
mod hud;
mod metrics;
mod nvidia;
mod palette;
mod sensors;
mod settings;
mod shortcut;
mod startup;
mod tray;
mod window;

use config::{Config, Language, Layout, Theme};
use hud::Hud;
use metrics::{Monitor, gib};
use std::{path::PathBuf, thread, time::Duration};

#[derive(Default)]
struct Options {
    demo: bool,
    smoke: bool,
    port: Option<u16>,
    settings: bool,
    snapshot: Option<PathBuf>,
    report: Option<PathBuf>,
    cfg: Config,
}
impl Options {
    fn parse() -> Result<Self, String> {
        let mut opts = Self {
            demo: std::env::args_os().any(|a| a == "--demo"),
            smoke: std::env::args_os().any(|a| a == "--smoke-test"),
            ..Default::default()
        };
        if !opts.demo && !opts.smoke {
            if let Some(path) = Config::path() {
                opts.cfg = Config::load(&path);
            }
        }
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            let lang = opts.cfg.language;
            match arg.to_str() {
                Some("--lang") => {
                    opts.cfg.language = match args
                        .next()
                        .and_then(|v| v.to_str().map(str::to_ascii_lowercase))
                        .as_deref()
                    {
                        Some("es") => Language::Es,
                        Some("en") => Language::En,
                        _ => {
                            return Err(lang
                                .text("Usa --lang es o --lang en.", "Use --lang es or --lang en.")
                                .into());
                        }
                    };
                }
                Some("--demo" | "--smoke-test") => {}
                Some("--settings") => opts.settings = true,
                Some("--compact") => opts.cfg.compact = true,
                Some("--fps") => {
                    opts.cfg.capture = true;
                    if !opts.cfg.wants_fps() {
                        opts.cfg.modules.fps = true;
                    }
                }
                Some("--no-fps") => opts.cfg.capture = false,
                Some("--lhm") => {
                    opts.port = Some(
                        args.next()
                            .and_then(|v| v.to_str()?.parse().ok())
                            .filter(|p| *p > 0)
                            .ok_or(lang.text(
                                "Indica el puerto local, por ejemplo --lhm 8085.",
                                "Specify a local port, e.g. --lhm 8085.",
                            ))?,
                    )
                }
                Some("--scale") => {
                    let factor: f32 = args
                        .next()
                        .and_then(|v| v.to_str()?.parse().ok())
                        .filter(|s| (0.75..=3.).contains(s))
                        .ok_or(lang.text(
                            "Usa una escala entre 0.75 y 3.",
                            "Use a scale between 0.75 and 3.",
                        ))?;
                    opts.cfg.scale = (factor * 100.).round() as u16;
                }
                Some("--opacity") => {
                    opts.cfg.opacity = args
                        .next()
                        .and_then(|v| v.to_str()?.parse().ok())
                        .filter(|&v| v <= 100)
                        .ok_or(lang.text(
                            "Usa una opacidad de 0 a 100.",
                            "Use an opacity between 0 and 100.",
                        ))?
                }
                Some("--layout") => {
                    let name = args
                        .next()
                        .ok_or(lang.text("Falta el estilo.", "Specify a layout."))?;
                    opts.cfg.layout = Layout::ALL
                        .into_iter()
                        .find(|l| name.eq_ignore_ascii_case(l.label()))
                        .ok_or(lang.text("Estilo desconocido.", "Unknown layout."))?;
                }
                Some("--theme") => {
                    let name = args
                        .next()
                        .ok_or(lang.text("Falta la paleta.", "Specify a theme."))?;
                    opts.cfg.theme = Theme::ALL
                        .into_iter()
                        .find(|t| name.eq_ignore_ascii_case(t.label()))
                        .ok_or(lang.text("Paleta desconocida.", "Unknown theme."))?;
                }
                Some("--snapshot") => {
                    opts.snapshot = Some(
                        args.next()
                            .ok_or(lang.text("Indica una ruta PNG.", "Specify a PNG file path."))?
                            .into(),
                    )
                }
                Some("--report") => {
                    opts.report = Some(
                        args.next()
                            .ok_or(
                                lang.text("Indica una ruta de texto.", "Specify a text file path."),
                            )?
                            .into(),
                    )
                }
                _ => {
                    return Err(format!(
                        "{}\n\n--lang es|en   --settings   --demo   --compact\n--scale 1.25   --opacity 80   --fps   --no-fps\n--layout Cards   --theme Mint   --lhm 8085\n--snapshot hud.png   --report report.txt",
                        lang.text("Opciones de Rustimeter", "Rustimeter options")
                    ));
                }
            }
        }
        Ok(opts)
    }
}
fn diagnosis(h: &Hud) -> String {
    let lang = h.config.language;
    let s = h.sample;
    let value =
        |v: Option<f32>, unit: &str| v.map_or_else(|| "—".into(), |v| format!("{v:.1} {unit}"));
    let memory = |m: Option<(u64, u64)>| {
        m.map_or_else(
            || "—".into(),
            |(u, t)| format!("{:.1} / {:.1} GiB", gib(u), gib(t)),
        )
    };
    let mode = if h.demo {
        lang.text("DEMO · valores simulados", "DEMO · simulated readings")
    } else {
        lang.text("Lectura local", "Local readings")
    };
    let frames = match (h.fps_error, s.frames) {
        (_, Some(f)) => format!(
            "{:.0} FPS · {:.1} ms · 1% low {} · {}",
            f.fps,
            f.ms,
            value(f.low, "FPS"),
            f.source.label()
        ),
        (Some(code), _) => format!(
            "{} {code} · {}",
            lang.text("Error ETW", "ETW error"),
            h.fps_status()
        ),
        _ => h.fps_status(),
    };
    let sources = ["DXGI", "D3D9", "DxgKrnl"]
        .into_iter()
        .zip(h.providers)
        .filter_map(|(name, ok)| ok.then_some(name))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "Rustimeter {} · {}\n{} · {} · {} ms\n\nCPU     {}   ·   {}   ·   {}   ·   {}\nGPU     {}   ·   {}   ·   {}\nVRAM   {}\nRAM     {}\n\n{} · {}\n{}\n{} · {}",
        env!("CARGO_PKG_VERSION"),
        mode,
        h.config.layout.label(),
        h.config.theme.label(),
        h.config.refresh_ms,
        value(s.cpu, "%"),
        match s.clock {
            Some(sensors::pdh::Clock::Estimated(mhz)) => format!(
                "{mhz:.1} MHz ({})",
                lang.text("media estimada", "estimated average")
            ),
            Some(sensors::pdh::Clock::Reported(mhz)) if !h.demo => format!(
                "{mhz:.1} MHz ({})",
                lang.text("Windows, puede ser nominal", "Windows, may be nominal")
            ),
            clock => value(clock.map(sensors::pdh::Clock::mhz), "MHz"),
        },
        value(s.sensors.temp, "°C"),
        value(s.sensors.power, "W"),
        value(s.gpu.load, "%"),
        value(s.gpu.temp, "°C"),
        value(s.gpu.power, "W"),
        memory(s.gpu.memory),
        memory(s.ram),
        lang.text("Sensores CPU", "CPU sensors"),
        s.provider.name(lang),
        frames,
        lang.text("Proveedores ETW", "ETW providers"),
        if sources.is_empty() { "—" } else { &sources }
    )
}
fn start_capture(h: &mut Hud) -> Option<fps::Capture> {
    h.clear_frames();
    if !h.config.wants_fps() || h.demo {
        return None;
    }
    match fps::Capture::start() {
        Ok(c) => {
            h.providers = c.providers;
            Some(c)
        }
        Err(e) => {
            h.fps_error = Some(e);
            None
        }
    }
}
fn run() -> Result<(), String> {
    let opts = Options::parse()?;
    let _runtime = canvas::Runtime::start(opts.cfg.language)?;
    if opts.report.is_none() && opts.snapshot.is_none() {
        return window::run(&opts);
    }
    let mut hud = Hud::new(opts.cfg, opts.demo);
    if !opts.demo {
        let mut mon = Monitor::new(opts.port);
        let capture = start_capture(&mut hud);
        for _ in 0..if capture.is_some() { 12 } else { 6 } {
            thread::sleep(Duration::from_millis(250));
            let mut s = mon.sample();
            s.frames = capture.as_ref().and_then(fps::Capture::sample);
            hud.record(s);
        }
    }
    if let Some(path) = opts.report {
        std::fs::write(path, diagnosis(&hud)).map_err(|e| e.to_string())?;
    }
    if let Some(path) = opts.snapshot {
        let (w, h) = if opts.settings {
            (settings::WIDTH, settings::HEIGHT)
        } else {
            hud.size()
        };
        let surface = canvas::Canvas::new(w, h, opts.cfg.zoom(), opts.cfg.language)?;
        if opts.settings {
            if !opts.demo {
                hud.startup = startup::access(None);
            }
            settings::paint(&surface, &hud, None, None, false);
        } else {
            hud.paint(&surface);
        }
        surface.save(&path, opts.cfg.language)?;
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        if !std::env::args_os().any(|a| a == "--smoke-test" || a == "--report" || a == "--snapshot")
        {
            window::error(&e);
        }
        std::process::exit(1);
    }
}
