//! The event loop owns the entire HUD. The Win32 callback never stores Rust references.
use crate::{
    Options,
    canvas::Canvas,
    fps::Capture,
    hud::{Hit, Hud, WIDTH},
    metrics::{Monitor, Sample},
};
use std::{
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};
use windows_sys::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};

const LEAVE: u32 = 0x02a3;
const DPI_CHANGED: u32 = WM_APP + 10;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn message(window: HWND, s: &str) {
    unsafe {
        MessageBoxW(
            window,
            wide(s).as_ptr(),
            w!("Ferrite HUD"),
            MB_OK | MB_ICONINFORMATION | MB_TOPMOST,
        );
    }
}
pub fn error(s: &str) {
    message(null_mut(), s);
}

unsafe extern "system" fn procedure(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            WM_DPICHANGED => {
                if lp != 0 {
                    let r = &*(lp as *const RECT);
                    SetWindowPos(
                        h,
                        null_mut(),
                        r.left,
                        r.top,
                        0,
                        0,
                        SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
                    );
                }
                PostMessageW(h, DPI_CHANGED, 0, 0);
                0
            }
            WM_ERASEBKGND => 1,
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}

fn make_window() -> Result<HWND, String> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let name = w!("FerriteHUD.Window");
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: name,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut r = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            name,
            w!("Ferrite HUD"),
            WS_POPUP,
            r.left + 24,
            r.top + 24,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok(hwnd)
    }
}

struct Poller {
    ports: Sender<Option<u16>>,
    data: Receiver<Sample>,
}
impl Poller {
    fn new(port: Option<u16>) -> Self {
        let (ports, rx) = mpsc::channel();
        let (tx, data) = mpsc::sync_channel(1);
        thread::spawn(move || {
            let mut monitor = Monitor::new();
            let mut port = port;
            loop {
                match rx.recv_timeout(Duration::from_millis(500)) {
                    Ok(p) => port = p,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    _ => {}
                }
                let s = monitor.sample(port);
                if let Err(mpsc::TrySendError::Disconnected(_)) = tx.try_send(s) {
                    break;
                }
            }
        });
        Self { ports, data }
    }
}

struct Window {
    h: HWND,
    hud: Hud,
    canvas: Canvas,
    scale: f32,
    zoom: f32,
    opacity: u8,
    locked: bool,
    capture: Option<Capture>,
    poller: Option<Poller>,
    port: u16,
}
impl Window {
    fn new(opts: &Options) -> Result<Self, String> {
        let h = make_window()?;
        let mut hud = Hud::new(opts.demo, opts.compact);
        hud.lhm = opts.port.is_some();
        let scale = dpi(h) * opts.zoom;
        let canvas = Canvas::new(WIDTH, hud.height(), scale)?;
        let mut app = Self {
            h,
            hud,
            canvas,
            scale,
            zoom: opts.zoom,
            opacity: 255,
            locked: false,
            capture: None,
            poller: (!opts.demo).then(|| Poller::new(opts.port)),
            port: opts.port.unwrap_or(8085),
        };
        if opts.fps && !opts.demo {
            app.toggle_fps(false);
        }
        Ok(app)
    }
    fn toggle_fps(&mut self, help: bool) {
        if self.hud.demo {
            return;
        }
        if self.capture.take().is_none() {
            match Capture::start() {
                Ok(cap) => {
                    self.capture = Some(cap);
                    self.hud.fps_error = None;
                }
                Err(code) => {
                    self.hud.fps_error = Some(code);
                    if help {
                        let why = match code {
                            5 => {
                                "Windows ha denegado la sesión ETW. Para medir FPS se necesitan permisos de registro de rendimiento."
                            }
                            183 => {
                                "Ya existe una sesión FerriteHUD.DXGI. Comprueba si hay otra instancia abierta."
                            }
                            _ => "No se ha podido abrir la sesión DXGI.",
                        };
                        message(
                            self.h,
                            &format!(
                                "{why}\n\nCódigo de Windows {code}. El resto del visor sigue funcionando."
                            ),
                        );
                    }
                }
            }
        }
        self.hud.fps_enabled = self.capture.is_some();
        self.hud.sample.frames = None;
        self.hud.fps_history.clear();
    }
    fn toggle_lhm(&mut self) {
        if self.hud.demo {
            return;
        }
        if !self.hud.lhm {
            let help = format!(
                "Para leer la temperatura y los vatios de la CPU, abre LibreHardwareMonitor y activa su servidor web solo en la dirección local 127.0.0.1, puerto {}.\n\nFerrite consultará únicamente /data.json en esa dirección. No instala controladores.\n\n¿Activar la lectura local?",
                self.port
            );
            if unsafe {
                MessageBoxW(
                    self.h,
                    wide(&help).as_ptr(),
                    w!("Sensores de CPU"),
                    MB_YESNO | MB_ICONINFORMATION | MB_TOPMOST,
                )
            } != IDYES
            {
                return;
            }
        }
        self.hud.lhm = !self.hud.lhm;
        if let Some(p) = &self.poller {
            let _ = p.ports.send(self.hud.lhm.then_some(self.port));
        }
        self.hud.sample.sensors = Default::default();
    }
    fn toggle_lock(&mut self) {
        unsafe {
            let style = GetWindowLongPtrW(self.h, GWL_EXSTYLE);
            let bit = WS_EX_TRANSPARENT as isize;
            if self.locked {
                SetWindowLongPtrW(self.h, GWL_EXSTYLE, style & !bit);
                UnregisterHotKey(self.h, 1);
            } else {
                if RegisterHotKey(
                    self.h,
                    1,
                    MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
                    VK_F8.into(),
                ) == 0
                {
                    message(
                        self.h,
                        "Ctrl + Alt + F8 está en uso. El visor sigue siendo interactivo.",
                    );
                    return;
                }
                SetWindowLongPtrW(self.h, GWL_EXSTYLE, style | bit);
            }
            self.locked = !self.locked;
            self.hud.hover = Hit::Drag;
        }
    }
    fn redraw(&self) -> Result<(), String> {
        self.hud.paint(&self.canvas);
        if !self.canvas.show(self.h, self.opacity) {
            return Err(format!(
                "Error al dibujar la ventana. {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(())
    }
    fn resize(&mut self) -> Result<(), String> {
        self.scale = dpi(self.h) * self.zoom;
        self.canvas = Canvas::new(WIDTH, self.hud.height(), self.scale)?;
        Ok(())
    }
    fn menu(&self) -> usize {
        unsafe {
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            let popup = CreatePopupMenu();
            let add = |id: usize, text: &str, checked: bool| {
                let mut flags = if id == 0 { MF_SEPARATOR } else { MF_STRING };
                if checked {
                    flags |= MF_CHECKED;
                }
                AppendMenuW(popup, flags, id, wide(text).as_ptr());
            };
            add(1, "Modo compacto", self.hud.compact);
            if !self.hud.demo {
                add(2, "Medir FPS con DXGI", self.hud.fps_enabled);
                add(3, "Sensores de CPU · LibreHardwareMonitor", self.hud.lhm);
            }
            add(
                4,
                "Dejar pasar clics   ·   Ctrl + Alt + F8 para volver",
                self.locked,
            );
            add(0, "", false);
            for (i, pct) in [80, 100, 125, 150].iter().enumerate() {
                add(
                    10 + i,
                    &format!("Tamaño   {pct} %"),
                    self.zoom == *pct as f32 / 100.,
                );
            }
            add(0, "", false);
            for (i, (a, pct)) in [(166, 65), (217, 85), (255, 100)].iter().enumerate() {
                add(20 + i, &format!("Opacidad   {pct} %"), self.opacity == *a);
            }
            add(0, "", false);
            add(5, "Diagnóstico", false);
            add(6, "Cerrar Ferrite HUD", false);
            SetForegroundWindow(self.h);
            let id = TrackPopupMenu(
                popup,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                p.x,
                p.y,
                0,
                self.h,
                null(),
            ) as usize;
            DestroyMenu(popup);
            id
        }
    }
    fn action(&mut self, id: usize) -> Result<(), String> {
        match id {
            1 => {
                self.hud.compact = !self.hud.compact;
                self.resize()?;
            }
            2 => self.toggle_fps(true),
            3 => self.toggle_lhm(),
            4 => self.toggle_lock(),
            5 => message(self.h, &crate::diagnosis(&self.hud)),
            6 => unsafe {
                PostMessageW(self.h, WM_CLOSE, 0, 0);
            },
            10..=13 => {
                self.zoom = [0.8, 1., 1.25, 1.5][id - 10];
                self.resize()?;
            }
            20..=22 => self.opacity = [166, 217, 255][id - 20],
            _ => {}
        }
        self.hud.hover = Hit::Drag;
        Ok(())
    }

    fn run(&mut self, smoke: bool) -> Result<(), String> {
        self.redraw()?;
        if smoke {
            if let Some(poller) = &self.poller {
                let sample = poller
                    .data
                    .recv_timeout(Duration::from_secs(8))
                    .map_err(|e| e.to_string())?;
                self.hud.record(sample);
                self.redraw()?;
            }
            self.action(1)?;
            self.action(20)?;
            self.redraw()?;
            self.action(1)?;
            self.action(12)?;
            self.redraw()?;
            unsafe {
                DestroyWindow(self.h);
            }
            return Ok(());
        }
        unsafe {
            ShowWindow(self.h, SW_SHOWNOACTIVATE);
            if SetTimer(self.h, 1, 250, None) == 0 {
                return Err("Error al iniciar el temporizador.".into());
            }
        }
        let mut m = MSG::default();
        loop {
            match unsafe { GetMessageW(&mut m, null_mut(), 0, 0) } {
                0 => break,
                -1 => return Err(std::io::Error::last_os_error().to_string()),
                _ => {}
            }
            let hit = || {
                self.hud.hit(
                    (m.lParam as i16) as f32 / self.scale,
                    ((m.lParam >> 16) as i16) as f32 / self.scale,
                )
            };
            match m.message {
                WM_TIMER => {
                    let Some(mut sample) =
                        self.poller.as_ref().and_then(|p| p.data.try_recv().ok())
                    else {
                        continue;
                    };
                    sample.frames = self.capture.as_ref().and_then(Capture::sample);
                    if !self.hud.lhm {
                        sample.sensors = Default::default();
                    }
                    self.hud.record(sample);
                }
                WM_HOTKEY if m.wParam == 1 && self.locked => self.toggle_lock(),
                DPI_CHANGED => self.resize()?,
                WM_MOUSEMOVE => {
                    let item = hit();
                    unsafe {
                        SetCursor(LoadCursorW(
                            null_mut(),
                            if item == Hit::Drag {
                                IDC_SIZEALL
                            } else {
                                IDC_HAND
                            },
                        ));
                        let mut t = TRACKMOUSEEVENT {
                            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: self.h,
                            ..Default::default()
                        };
                        TrackMouseEvent(&mut t);
                    }
                    if self.hud.hover == item {
                        continue;
                    }
                    self.hud.hover = item;
                }
                LEAVE => self.hud.hover = Hit::Drag,
                WM_RBUTTONUP => {
                    let id = self.menu();
                    self.action(id)?;
                }
                WM_LBUTTONDOWN => match hit() {
                    Hit::Drag => unsafe {
                        let lp = (m.pt.x as u16 as usize) | ((m.pt.y as u16 as usize) << 16);
                        SendMessageW(self.h, WM_NCLBUTTONDOWN, HTCAPTION as usize, lp as isize);
                    },
                    Hit::Close => self.action(6)?,
                    Hit::Menu => {
                        let id = self.menu();
                        self.action(id)?;
                    }
                    Hit::Sensors => self.action(3)?,
                    Hit::Fps => self.action(2)?,
                    Hit::Compact => self.action(1)?,
                },
                _ => {
                    unsafe {
                        TranslateMessage(&m);
                        DispatchMessageW(&m);
                    }
                    continue;
                }
            }
            self.redraw()?;
        }
        Ok(())
    }
}
fn dpi(h: HWND) -> f32 {
    unsafe { GetDpiForWindow(h).max(96) as f32 / 96. }
}
pub fn run(opts: &Options) -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    Window::new(opts)?.run(opts.smoke)
}
