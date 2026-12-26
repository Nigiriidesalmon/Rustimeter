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
mod updater;
mod window;

use config::{Config, Language, Layout, Theme};
use hud::Hud;
use metrics::{Monitor, gib};
use std::{
    ffi::OsString,
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    Foundation::INVALID_HANDLE_VALUE,
    Storage::FileSystem::{FILE_TYPE_DISK, FILE_TYPE_PIPE, GetFileType},
    System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetConsoleMode, GetStdHandle, STD_ERROR_HANDLE,
        STD_OUTPUT_HANDLE,
    },
};

enum Command {
    Run(Options),
    Print(String),
}

fn help(lang: Language) -> String {
    format!(
        "Rustimeter {}
{}

  -h, --help       {}
  -V, --version    {}
  --lang es|en     --settings     --compact     --demo
  --scale 0.75..3  --opacity 0..100
  --layout Cards|Minimal|Vibrant
  --theme Mint|Amethyst|Amber|Cyan|Monochrome|Thermal
  --fps | --no-fps     --clock | --no-clock     --lhm 8085
  --snapshot hud.png   --report report.txt",
        env!("CARGO_PKG_VERSION"),
        lang.text(
            "Uso: rustimeter.exe [opciones]",
            "Usage: rustimeter.exe [options]"
        ),
        lang.text("Mostrar esta ayuda", "Show this help"),
        lang.text("Mostrar versión", "Show version")
    )
}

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
    fn parse(args: &[OsString], load: impl FnOnce() -> Config) -> Result<Command, String> {
        let demo = args.iter().any(|a| a == "--demo");
        let smoke = args.iter().any(|a| a == "--smoke-test");
        let mut opts = Self {
            demo,
            smoke,
            cfg: if demo || smoke {
                Config::default()
            } else {
                load()
            },
            ..Default::default()
        };
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let lang = opts.cfg.language;
            match arg.to_str() {
                Some("--help" | "-h") => return Ok(Command::Print(help(lang))),
                Some("--version" | "-V") => {
                    return Ok(Command::Print(format!(
                        "Rustimeter {}",
                        env!("CARGO_PKG_VERSION")
                    )));
                }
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
                Some("--clock") => opts.cfg.set_clock(true),
                Some("--no-clock") => opts.cfg.set_clock(false),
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
                            .filter(|p| !p.is_empty() && !p.as_encoded_bytes().starts_with(b"-"))
                            .ok_or(lang.text("Indica una ruta PNG.", "Specify a PNG file path."))?
                            .into(),
                    )
                }
                Some("--report") => {
                    opts.report = Some(
                        args.next()
                            .filter(|p| !p.is_empty() && !p.as_encoded_bytes().starts_with(b"-"))
                            .ok_or(
                                lang.text("Indica una ruta de texto.", "Specify a text file path."),
                            )?
                            .into(),
                    )
                }
                _ => {
                    return Err(format!(
                        "{} {}\n\n{}",
                        lang.text("Opción desconocida:", "Unknown option:"),
                        arg.to_string_lossy(),
                        help(lang)
                    ));
                }
            }
        }
        Ok(Command::Run(opts))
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
        match s.provider {
            sensors::Provider::Fallback(issue) => format!("Windows · {}", issue.message(lang)),
            other => other.name(lang).into(),
        },
        if s.pawn == sensors::PawnStatus::Pending {
            frames
        } else {
            format!("PawnIO · {}\n{frames}", s.pawn.label(lang))
        },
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
fn run(opts: Options) -> Result<(), String> {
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
// A GUI executable can inherit redirected handles even without a console.
// Preserve pipes/files and only attach when interactive output needs it.
fn console_output(message: &str, error: bool) -> bool {
    let stream = if error {
        STD_ERROR_HANDLE
    } else {
        STD_OUTPUT_HANDLE
    };
    // SAFETY: standard handles are borrowed, never closed, and the mode pointer
    // is valid for this call. No console is allocated for Explorer launches.
    let available = unsafe {
        let handle = GetStdHandle(stream);
        let mut mode = 0;
        let inherited = !handle.is_null()
            && handle != INVALID_HANDLE_VALUE
            && (matches!(GetFileType(handle), FILE_TYPE_PIPE | FILE_TYPE_DISK)
                || GetConsoleMode(handle, &mut mode) != 0);
        inherited || AttachConsole(ATTACH_PARENT_PROCESS) != 0
    };
    if !available {
        return false;
    }
    if error {
        let _ = writeln!(io::stderr().lock(), "{message}");
    } else {
        let _ = writeln!(io::stdout().lock(), "{message}");
    }
    true
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let command = Options::parse(&args, || {
        Config::path().map(|p| Config::load(&p)).unwrap_or_default()
    });
    let result = match command {
        Ok(Command::Print(message)) => {
            if !console_output(&message, false) {
                window::error(&message);
            }
            return ExitCode::SUCCESS;
        }
        Ok(Command::Run(opts)) => run(opts),
        Err(error) => Err(error),
    };
    if let Err(error) = result {
        let unattended = args
            .iter()
            .any(|a| a == "--smoke-test" || a == "--report" || a == "--snapshot");
        if !console_output(&error, true) && !unattended {
            window::error(&error);
        }
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(args: &[&str]) -> Result<Command, String> {
        let args: Vec<_> = args.iter().map(OsString::from).collect();
        Options::parse(&args, Config::default)
    }
    fn options(args: &[&str]) -> Options {
        let Command::Run(opts) = parse(args).unwrap() else {
            panic!("expected a normal launch")
        };
        opts
    }

    #[test]
    fn cli_flags_and_case_insensitive_names() {
        let o = options(&[
            "--settings",
            "--compact",
            "--lang",
            "EN",
            "--no-fps",
            "--lhm",
            "8085",
            "--layout",
            "vIBraNt",
            "--theme",
            "aMeThYsT",
            "--snapshot",
            "vista previa.png",
            "--report",
            "informe.txt",
        ]);
        assert!(o.settings && o.cfg.compact && !o.cfg.capture);
        assert_eq!(o.cfg.language, Language::En);
        assert_eq!(o.cfg.layout, Layout::Vibrant);
        assert_eq!(o.cfg.theme, Theme::Amethyst);
        assert_eq!(o.port, Some(8085));
        assert_eq!(o.snapshot, Some("vista previa.png".into()));
        assert_eq!(o.report, Some("informe.txt".into()));
        assert!(options(&["--no-fps", "--fps"]).cfg.wants_fps());
        assert!(!options(&["--no-clock"]).cfg.cpu_clock);
        assert!(options(&["--no-clock", "--clock"]).cfg.cpu_clock);
        assert_eq!(options(&[]).cfg, Config::default());
    }

    #[test]
    fn cli_demo_and_smoke_ignore_saved_preferences() {
        for flag in ["--demo", "--smoke-test"] {
            let cmd = Options::parse(&[flag.into()], || panic!("unexpected profile read")).unwrap();
            let Command::Run(o) = cmd else {
                panic!("unexpected command")
            };
            assert_eq!(o.demo, flag == "--demo");
            assert_eq!(o.smoke, flag == "--smoke-test");
        }
    }

    #[test]
    fn cli_ranges() {
        for (scale, pct) in [("0.75", 75), ("1.25", 125), ("3", 300)] {
            assert_eq!(options(&["--scale", scale]).cfg.scale, pct);
        }
        for opacity in ["0", "50", "100"] {
            assert_eq!(
                options(&["--opacity", opacity]).cfg.opacity,
                opacity.parse::<u8>().unwrap()
            );
        }
        for v in ["0.74", "3.01", "NaN", "inf", "oops", "-1"] {
            assert!(parse(&["--scale", v]).is_err());
        }
        for v in ["-1", "101", "256", "0.1", "abc"] {
            assert!(parse(&["--opacity", v]).is_err());
        }
    }
    #[test]
    fn cli_rejects_bad_or_missing_values() {
        for flag in [
            "--scale",
            "--opacity",
            "--lhm",
            "--lang",
            "--layout",
            "--theme",
            "--report",
            "--snapshot",
            "--unknown",
            "-v",
        ] {
            assert!(parse(&[flag]).is_err(), "{flag}");
        }
        for pair in [
            ["--layout", "bad"],
            ["--theme", "bad"],
            ["--lang", "xx"],
            ["--lhm", "65536"],
            ["--lhm", "0"],
            ["--report", "--demo"],
            ["--snapshot", ""],
        ] {
            assert!(parse(&pair).is_err(), "{pair:?}");
        }
    }
    #[test]
    fn cli_information_commands_do_not_launch_the_hud() {
        for flag in ["--help", "-h", "--version", "-V"] {
            let Command::Print(msg) = parse(&["--lang", "en", flag]).unwrap() else {
                panic!("unexpected launch")
            };
            assert!(msg.contains(env!("CARGO_PKG_VERSION")));
            assert_eq!(msg.contains("Usage:"), flag == "-h" || flag == "--help");
        }
    }
}
