#![windows_subsystem = "windows"]
//! Ferrite HUD — a portable Windows performance panel.
#[cfg(not(all(windows, target_arch = "x86_64")))]
compile_error!("Ferrite HUD currently targets 64-bit Windows on x86-64.");

mod canvas;
mod fps;
mod hud;
mod metrics;
mod nvidia;
mod sensors;
mod window;

use hud::Hud;
use metrics::{Monitor, gib};
use std::{path::PathBuf, thread, time::Duration};

struct Options {
    demo: bool,
    compact: bool,
    fps: bool,
    smoke: bool,
    port: Option<u16>,
    zoom: f32,
    snapshot: Option<PathBuf>,
    report: Option<PathBuf>,
}
impl Options {
    fn parse() -> Result<Self, String> {
        let mut opts = Self {
            demo: false,
            compact: false,
            fps: false,
            smoke: false,
            port: None,
            zoom: 1.,
            snapshot: None,
            report: None,
        };
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str(){
                Some("--demo")=>opts.demo=true,
                Some("--compact")=>opts.compact=true,
                Some("--fps")=>opts.fps=true,
                Some("--smoke-test")=>opts.smoke=true,
                Some("--lhm")=>opts.port=Some(args.next().and_then(|v|v.to_str()?.parse().ok()).filter(|p|*p>0).ok_or("Indica el puerto local, por ejemplo --lhm 8085.")?),
                Some("--scale")=>opts.zoom=args.next().and_then(|v|v.to_str()?.parse().ok()).filter(|s|(0.75..=3.).contains(s)).ok_or("Usa una escala entre 0.75 y 3.")?,
                Some("--snapshot")=>opts.snapshot=Some(args.next().ok_or("Indica una ruta PNG.")?.into()),
                Some("--report")=>opts.report=Some(args.next().ok_or("Indica una ruta de texto.")?.into()),
                _=>return Err("Opciones de Ferrite HUD\n\n--compact   --scale 1.25   --demo\n--fps   --lhm 8085\n--snapshot captura.png   --report informe.txt".into()),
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
            "{:.0} FPS · {:.1} ms · 1% low {}",
            f.fps,
            f.ms,
            value(f.low, "FPS")
        ),
        (Some(code), _) => format!("Error ETW {code}"),
        _ if h.fps_enabled => "Sin eventos DXGI en primer plano".to_string(),
        _ => "Desactivado".to_string(),
    };
    let sensors = if h.demo {
        "DEMO"
    } else if !h.lhm {
        "Desactivado"
    } else if s.sensors.temp.is_none() && s.sensors.power.is_none() {
        "Sin lecturas compatibles"
    } else {
        "Conectado"
    };
    format!(
        "Ferrite HUD {} · {}\n\nCPU     {}   ·   {}   ·   {}\nGPU     {}   ·   {}   ·   {}\nVRAM   {}\nRAM     {}\n\nLibreHardwareMonitor   {}\nDXGI   {}\n\nBotón derecho para abrir el menú.",
        env!("CARGO_PKG_VERSION"),
        mode,
        value(s.cpu, "%"),
        value(s.sensors.temp, "°C"),
        value(s.sensors.power, "W"),
        value(s.gpu.load, "%"),
        value(s.gpu.temp, "°C"),
        value(s.gpu.power, "W"),
        memory(s.gpu.memory),
        memory(s.ram),
        sensors,
        frames
    )
}

fn run() -> Result<(), String> {
    let opts = Options::parse()?;
    let _runtime = canvas::Runtime::start()?;
    if opts.report.is_none() && opts.snapshot.is_none() {
        return window::run(&opts);
    }
    let mut hud = Hud::new(opts.demo, opts.compact);
    if !opts.demo {
        let mut mon = Monitor::new();
        let capture = if opts.fps {
            match fps::Capture::start() {
                Ok(cap) => {
                    hud.fps_enabled = true;
                    Some(cap)
                }
                Err(code) => {
                    hud.fps_error = Some(code);
                    None
                }
            }
        } else {
            None
        };
        hud.lhm = opts.port.is_some();
        for _ in 0..if capture.is_some() { 12 } else { 6 } {
            thread::sleep(Duration::from_millis(if capture.is_some() {
                250
            } else {
                160
            }));
            let mut s = mon.sample(opts.port);
            s.frames = capture.as_ref().and_then(fps::Capture::sample);
            hud.record(s);
        }
    }
    if let Some(path) = opts.report {
        std::fs::write(path, diagnosis(&hud)).map_err(|e| e.to_string())?;
    }
    if let Some(path) = opts.snapshot {
        let surface = canvas::Canvas::new(hud::WIDTH, hud.height(), opts.zoom)?;
        hud.paint(&surface);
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
