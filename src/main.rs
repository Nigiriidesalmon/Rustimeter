#![windows_subsystem = "windows"]
//! Ferrite HUD — a portable Windows performance panel.
#[cfg(not(all(windows, target_arch = "x86_64")))]
compile_error!("Ferrite HUD targets 64-bit Windows on x86-64.");

mod canvas;
mod config;
mod fps;
mod hud;
mod metrics;
mod nvidia;
mod palette;
mod sensors;
mod settings;
mod window;

use config::{Config, Layout, Theme};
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
            match arg.to_str(){
                Some("--demo"|"--smoke-test")=>{},
                Some("--settings")=>opts.settings=true,
                Some("--compact")=>opts.cfg.compact=true,
                Some("--fps")=>{
                    opts.cfg.capture=true;
                    if !opts.cfg.wants_fps(){opts.cfg.modules.fps=true;}
                }
                Some("--no-fps")=>opts.cfg.capture=false,
                Some("--lhm")=>opts.port=Some(args.next().and_then(|v|v.to_str()?.parse().ok()).filter(|p|*p>0).ok_or("Indica el puerto local, por ejemplo --lhm 8085.")?),
                Some("--scale")=>{
                    let factor:f32=args.next().and_then(|v|v.to_str()?.parse().ok()).filter(|s|(0.75..=3.).contains(s)).ok_or("Usa una escala entre 0.75 y 3.")?;
                    opts.cfg.scale=(factor*100.).round() as u16;
                }
                Some("--opacity")=>opts.cfg.opacity=args.next().and_then(|v|v.to_str()?.parse().ok()).filter(|&v|v<=100).ok_or("Usa una opacidad de 0 a 100.")?,
                Some("--layout")=>{
                    let name=args.next().ok_or("Falta el estilo.")?;
                    opts.cfg.layout=Layout::ALL.into_iter().find(|l|name.eq_ignore_ascii_case(l.label())).ok_or("Estilo desconocido.")?;
                }
                Some("--theme")=>{
                    let name=args.next().ok_or("Falta la paleta.")?;
                    opts.cfg.theme=Theme::ALL.into_iter().find(|t|name.eq_ignore_ascii_case(t.label())).ok_or("Paleta desconocida.")?;
                }
                Some("--snapshot")=>opts.snapshot=Some(args.next().ok_or("Indica una ruta PNG.")?.into()),
                Some("--report")=>opts.report=Some(args.next().ok_or("Indica una ruta de texto.")?.into()),
                _=>return Err("Opciones de Ferrite HUD\n\n--compact   --scale 1.25   --opacity 80   --demo\n--fps   --no-fps   --lhm 8085   --settings\n--layout Cards   --theme Mint\n--snapshot captura.png   --report informe.txt".into()),
            }
        }
        Ok(opts)
    }
}
fn diagnosis(h: &Hud) -> String {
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
        "DEMO · valores simulados"
    } else {
        "Lectura local"
    };
    let frames = match (h.fps_error, s.frames) {
        (_, Some(f)) => format!(
            "{:.0} FPS · {:.1} ms · 1% low {} · {}",
            f.fps,
            f.ms,
            value(f.low, "FPS"),
            f.source.label()
        ),
        (Some(code), _) => format!("Error ETW {code} · {}", h.fps_status()),
        _ => h.fps_status(),
    };
    let sources = ["DXGI", "D3D9", "DxgKrnl"]
        .into_iter()
        .zip(h.providers)
        .filter_map(|(name, ok)| ok.then_some(name))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "Ferrite HUD {} · {}\n{} · {} · {} ms\n\nCPU     {}   ·   {}   ·   {}   ·   {}\nGPU     {}   ·   {}   ·   {}\nVRAM   {}\nRAM     {}\n\nSensores CPU · {}\n{}\nProveedores ETW · {}",
        env!("CARGO_PKG_VERSION"),
        mode,
        h.config.layout.label(),
        h.config.theme.label(),
        h.config.refresh_ms,
        value(s.cpu, "%"),
        value(s.mhz, "MHz"),
        value(s.sensors.temp, "°C"),
        value(s.sensors.power, "W"),
        value(s.gpu.load, "%"),
        value(s.gpu.temp, "°C"),
        value(s.gpu.power, "W"),
        memory(s.gpu.memory),
        memory(s.ram),
        s.provider.name(),
        frames,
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
    let _runtime = canvas::Runtime::start()?;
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
        let surface = canvas::Canvas::new(w, h, opts.cfg.zoom())?;
        if opts.settings {
            settings::paint(&surface, &hud, None, None);
        } else {
            hud.paint(&surface);
        }
        surface.save(&path)?;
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
