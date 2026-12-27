//! Single Win32 event loop. Settings are an owned top-level window with an
//! independent DPI scale. No Rust references are stored in the native callback.
use crate::{
    Options,
    canvas::Canvas,
    config::{Config, Language},
    fps::Capture,
    hud::{Hit, Hud},
    metrics::{Monitor, Sample},
    settings::{self, Action},
    shortcut::{Binding, Shortcut},
    startup, tray, updater,
};
use std::{
    os::windows::ffi::OsStrExt,
    ptr::{null, null_mut},
    sync::{
        Arc, Mutex,
        mpsc::{self, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
    core::w,
};

const LEAVE: u32 = 0x02a3;
const DPI_CHANGED: u32 = WM_APP + 10;
const SAMPLE: u32 = WM_APP + 11;
const DISMISS: u32 = WM_APP + 12;
const FINISH: u32 = WM_APP + 13;
const CANCEL_EDIT: u32 = WM_APP + 14;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn message(window: HWND, s: &str) {
    unsafe {
        MessageBoxW(
            window,
            wide(s).as_ptr(),
            w!("Rustimeter"),
            MB_OK | MB_ICONINFORMATION | MB_TOPMOST,
        );
    }
}
pub fn error(s: &str) {
    message(null_mut(), s);
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if tray::taskbar_created(msg) && GetWindow(h, GW_OWNER).is_null() {
            PostMessageW(h, tray::RESTORE, 0, 0);
            return 0;
        }
        match msg {
            // Shell callbacks can also arrive synchronously or in a modal loop.
            tray::CALLBACK => {
                if matches!(lp as u32, WM_LBUTTONUP | WM_RBUTTONUP | WM_CONTEXTMENU) {
                    PostMessageW(h, tray::EVENT, wp, lp);
                }
                0
            }
            WM_CLOSE => {
                let owner = GetWindow(h, GW_OWNER);
                if owner.is_null() {
                    PostMessageW(h, FINISH, 0, 0);
                } else {
                    PostMessageW(owner, DISMISS, 0, 0);
                }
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
            WM_KILLFOCUS => {
                PostMessageW(h, CANCEL_EDIT, 0, 0);
                DefWindowProcW(h, msg, wp, lp)
            }
            WM_ERASEBKGND => 1,
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}
fn make_window(position: Option<[i32; 2]>) -> Result<(HWND, HWND), String> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let name = w!("Rustimeter.Window");
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            // Shared module icon, owned by Windows for the class lifetime.
            hIcon: LoadIconW(instance, tray::ICON_RESOURCE),
            lpszClassName: name,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let mut r = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut r as *mut RECT).cast(), 0);
        let [x, y] = position
            .filter(|&[x, y]| {
                let area = RECT {
                    left: x,
                    top: y,
                    right: x + 48,
                    bottom: y + 20,
                };
                !MonitorFromRect(&area, MONITOR_DEFAULTTONULL).is_null()
            })
            .unwrap_or([r.left + 24, r.top + 24]);
        let flags = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        let h = CreateWindowExW(
            flags | WS_EX_NOACTIVATE,
            name,
            w!("Rustimeter"),
            WS_POPUP,
            x,
            y,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if h.is_null() {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let panel = CreateWindowExW(
            flags,
            name,
            w!("Rustimeter"),
            WS_POPUP,
            x,
            y,
            1,
            1,
            h,
            null_mut(),
            instance,
            null(),
        );
        if panel.is_null() {
            DestroyWindow(h);
            return Err(std::io::Error::last_os_error().to_string());
        }
        Ok((h, panel))
    }
}
fn rect(h: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        GetWindowRect(h, &mut r);
    }
    r
}
fn workarea(h: HWND) -> RECT {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut info);
    }
    info.rcWork
}
fn dpi(h: HWND) -> f32 {
    unsafe { GetDpiForWindow(h).max(96) as f32 / 96. }
}
fn panel_scale(h: HWND) -> f32 {
    let area = workarea(h);
    dpi(h)
        .min((area.bottom - area.top - 16) as f32 / settings::HEIGHT)
        .min((area.right - area.left - 16) as f32 / settings::WIDTH)
        .max(0.5)
}
fn drag(h: HWND, pt: POINT) {
    // Use the original free Win32 caption drag. No constraints, snap or anchor.
    let lp = (pt.x as u16 as usize) | ((pt.y as u16 as usize) << 16);
    unsafe {
        SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as usize, lp as isize);
    }
}
struct Poller {
    rates: Sender<u32>,
    // The sample and the notification have independent lifetimes. A Windows
    // modal loop can consume SAMPLE without running Window::receive.
    latest: Arc<Mutex<Option<Sample>>>,
}
impl Poller {
    fn new(h: HWND, port: Option<u16>, refresh: u32) -> Self {
        let (rates, rx) = mpsc::channel();
        let latest = Arc::new(Mutex::new(None));
        let output = Arc::downgrade(&latest);
        let window = h as usize;
        thread::spawn(move || {
            let mut monitor = Monitor::new(port);
            let mut interval = Duration::from_millis(refresh.into());
            let mut deadline = Instant::now() + interval;
            loop {
                match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                    Ok(ms) => {
                        interval = Duration::from_millis(u64::from(ms));
                        deadline = Instant::now() + interval;
                        continue;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    _ => {}
                }
                deadline = Instant::now() + interval;
                // Never wait on the UI or hold the lock while reading hardware.
                let sample = monitor.sample();
                let Some(slot) = output.upgrade() else {
                    break;
                };
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(sample);
                // Notify even if we overwrote an unread value. The next tick
                // also retries a transient PostMessage failure (e.g. queue full).
                unsafe {
                    PostMessageW(window as HWND, SAMPLE, 0, 0);
                }
            }
        });
        Self { rates, latest }
    }
    fn take(&self) -> Option<Sample> {
        self.latest.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}
struct Panel {
    h: HWND,
    canvas: Canvas,
    scale: f32,
    open: bool,
    focus: Option<Action>,
    slider: Option<Action>,
    notice: Option<&'static str>,
    recording: bool,
    unavailable: bool,
}
impl Panel {
    fn new(h: HWND, lang: Language) -> Result<Self, String> {
        let scale = panel_scale(h);
        Ok(Self {
            h,
            canvas: Canvas::new(settings::WIDTH, settings::HEIGHT, scale, lang)?,
            scale,
            open: false,
            focus: None,
            slider: None,
            notice: None,
            recording: false,
            unavailable: false,
        })
    }
    fn align(&mut self, owner: HWND, lang: Language) -> Result<(), String> {
        let scale = panel_scale(owner);
        if self.scale != scale {
            self.canvas = Canvas::new(settings::WIDTH, settings::HEIGHT, scale, lang)?;
            self.scale = scale;
        }
        let r = rect(owner);
        let a = workarea(owner);
        let w = (settings::WIDTH * scale).round() as i32;
        let h = (settings::HEIGHT * scale).round() as i32;
        let x = if r.right + 10 + w <= a.right {
            r.right + 10
        } else {
            r.left - w - 10
        };
        let x = x.max(a.left).min((a.right - w).max(a.left));
        let y = r.top.max(a.top).min((a.bottom - h).max(a.top));
        unsafe {
            SetWindowPos(
                self.h,
                HWND_TOPMOST,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        Ok(())
    }
    fn paint(&self, hud: &Hud) -> Result<(), String> {
        let lang = hud.config.language;
        let notice = self.notice.or_else(|| {
            (self.unavailable && !self.recording).then(|| {
                lang.text(
                    "Atajo no disponible. Elige otro para activar el paso de clics.",
                    "Shortcut unavailable. Choose another to enable click-through.",
                )
            })
        });
        settings::paint(&self.canvas, hud, self.focus, notice, self.recording);
        if !self.canvas.show(self.h) {
            return Err(lang
                .text("No se pudo dibujar Ajustes.", "Could not draw Settings.")
                .into());
        }
        Ok(())
    }
}
struct Window {
    h: HWND,
    hud: Hud,
    canvas: Canvas,
    scale: f32,
    panel: Panel,
    capture: Option<Capture>,
    poller: Option<Poller>,
    persistent: bool,
    locked: bool,
    binding: Binding,
    tray: Option<tray::Tray>,
    update_job: Option<updater::Job>,
    exit: bool,
}
impl Window {
    fn new(opts: &Options) -> Result<Self, String> {
        let (h, panel) = make_window(opts.cfg.position)?;
        let mut hud = Hud::new(opts.cfg, opts.demo);
        let scale = dpi(h) * opts.cfg.zoom();
        let (w, height) = hud.size();
        let canvas = Canvas::new(w, height, scale, opts.cfg.language)?;
        let capture = if opts.smoke {
            None
        } else {
            crate::start_capture(&mut hud)
        };
        let mut app = Self {
            h,
            hud,
            canvas,
            scale,
            panel: Panel::new(panel, opts.cfg.language)?,
            capture,
            poller: (!opts.demo).then(|| Poller::new(h, opts.port, opts.cfg.refresh_ms)),
            persistent: !opts.demo && !opts.smoke,
            locked: false,
            binding: Binding::default(),
            tray: None,
            update_job: None,
            exit: false,
        };
        app.update_title();
        if app.persistent {
            app.set_shortcut(opts.cfg.shortcut);
        }
        app.apply_lock();
        Ok(app)
    }
    fn resize(&mut self) -> Result<(), String> {
        self.scale = dpi(self.h) * self.hud.config.zoom();
        let (w, h) = self.hud.size();
        self.canvas = Canvas::new(w, h, self.scale, self.hud.config.language)?;
        Ok(())
    }
    fn redraw(&self) -> Result<(), String> {
        self.hud.paint(&self.canvas);
        // All-zero alpha pixels pass mouse input through layered windows. A single
        // alpha step preserves free dragging on-screen even with no visible backdrop.
        if self.hud.config.opacity == 0 {
            let (w, h) = self.hud.size();
            self.canvas.rect(1., 1., w - 3., h - 3., 9., 0x01000000);
        }
        if !self.canvas.show(self.h) {
            return Err(std::io::Error::last_os_error().to_string());
        }
        if self.panel.open {
            self.panel.paint(&self.hud)?;
        }
        Ok(())
    }
    fn save(&mut self) -> bool {
        if !self.persistent {
            return true;
        }
        let r = rect(self.h);
        self.hud.config.position = Some([r.left, r.top]);
        if Config::path().is_some_and(|p| self.hud.config.save(&p).is_ok()) {
            return true;
        }
        self.panel.notice = Some(self.hud.config.language.text(
            "No se pudo guardar config.json. Comprueba los permisos.",
            "Could not save config.json. Check file permissions.",
        ));
        false
    }
    fn open(&mut self) -> Result<(), String> {
        if self.persistent {
            self.hud.startup = startup::access(None);
        }
        self.panel.align(self.h, self.hud.config.language)?;
        self.panel.open = true;
        self.panel.recording = false;
        self.panel.focus = None;
        self.panel.paint(&self.hud)?;
        unsafe {
            ShowWindow(self.panel.h, SW_SHOW);
            SetForegroundWindow(self.panel.h);
        }
        Ok(())
    }
    fn hide(&mut self) {
        self.hud.editing_fields = false;
        self.panel.recording = false;
        if !self.save() {
            message(
                self.panel.h,
                self.hud.config.language.text(
                    "No se pudo guardar config.json. Los cambios siguen activos hasta cerrar.",
                    "Could not save config.json. Changes will last until you exit.",
                ),
            );
        }
        if self.panel.slider.take().is_some() {
            unsafe {
                ReleaseCapture();
            }
        }
        self.panel.open = false;
        unsafe {
            ShowWindow(self.panel.h, SW_HIDE);
        }
    }
    fn update_title(&self) {
        let title = self
            .hud
            .config
            .language
            .text("Rustimeter · Ajustes", "Rustimeter · Settings");
        unsafe {
            SetWindowTextW(self.panel.h, wide(title).as_ptr());
        }
    }
    fn set_shortcut(&mut self, candidate: Shortcut) {
        self.panel.recording = false;
        self.panel.notice = None;
        if self.persistent && !self.binding.bind(self.h, candidate) {
            self.panel.unavailable = !self.binding.active();
            if !self.panel.unavailable {
                self.panel.notice = Some(self.hud.config.language.text(
                    "Atajo en uso o reservado. Se mantiene la combinación anterior.",
                    "Shortcut in use or reserved. Your previous shortcut is still active.",
                ));
            }
            return;
        }
        self.panel.unavailable = false;
        self.hud.config.shortcut = candidate;
    }
    fn record_key(&mut self, key: u16) {
        match key {
            VK_ESCAPE => {
                self.panel.recording = false;
                self.panel.notice = None;
            }
            VK_CONTROL | VK_MENU | VK_SHIFT | VK_LWIN | VK_RWIN => {}
            _ => {
                if let Some(shortcut) = Shortcut::from_keydown(key) {
                    self.set_shortcut(shortcut);
                    self.save();
                } else {
                    self.panel.notice=Some(self.hud.config.language.text(
                        "Usa Ctrl, Alt o Shift con otra tecla, o una tecla F salvo F12. Esc cancela.",
                        "Use Ctrl, Alt or Shift with a key, or an F key except F12. Esc cancels."));
                }
            }
        }
    }
    fn hotkey(&mut self, id: usize) -> Result<(), String> {
        if self.binding.matches(id) {
            if self.panel.recording {
                self.record_key(VK_ESCAPE);
            } else {
                self.apply(Action::Through, 0.)?;
            }
        }
        Ok(())
    }
    fn apply_lock(&mut self) {
        if self.locked == self.hud.config.click_through {
            return;
        }
        if self.hud.config.click_through && !self.binding.active() {
            if self.persistent && self.binding.bind(self.h, self.hud.config.shortcut) {
                self.panel.unavailable = false;
            } else {
                // A failed registration must never strand a click-through HUD.
                self.panel.unavailable = true;
                self.hud.config.click_through = false;
                return;
            }
        }
        unsafe {
            let style = GetWindowLongPtrW(self.h, GWL_EXSTYLE);
            let bit = WS_EX_TRANSPARENT as isize;
            let next = if self.locked {
                style & !bit
            } else {
                style | bit
            };
            if SetWindowLongPtrW(self.h, GWL_EXSTYLE, next) == 0
                && GetWindowLongPtrW(self.h, GWL_EXSTYLE) != next
            {
                self.hud.config.click_through = self.locked;
                self.panel.notice = Some(self.hud.config.language.text(
                    "No se pudo cambiar el paso de clics.",
                    "Could not change click-through.",
                ));
                return;
            }
        }
        self.locked = self.hud.config.click_through;
        self.hud.hover = Hit::Drag;
    }
    fn restart_admin(&mut self, cpu: bool) {
        // Only an explicit click after ERROR_ACCESS_DENIED may request UAC.
        let denied = if cpu {
            settings::needs_cpu_admin(&self.hud)
        } else {
            self.hud.fps_error == Some(ERROR_ACCESS_DENIED)
        };
        if !denied || !self.persistent {
            return;
        }
        if !self.save() {
            return;
        }
        let Ok(path) = std::env::current_exe() else {
            self.panel.notice = Some(self.hud.config.language.text(
                "No se pudo localizar el ejecutable.",
                "Could not locate the executable.",
            ));
            return;
        };
        let exe: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        // The elevated instance must be able to reserve the same global shortcut.
        self.binding.clear(self.h);
        let rc = unsafe {
            ShellExecuteW(
                self.panel.h,
                w!("runas"),
                exe.as_ptr(),
                if cpu { w!("--settings") } else { w!("--fps") },
                null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        if rc > 32 {
            self.exit = true;
        } else {
            self.set_shortcut(self.hud.config.shortcut);
            if !self.binding.active() {
                self.hud.config.click_through = false;
                self.apply_lock();
                self.save();
                return;
            }
            self.panel.notice = Some(self.hud.config.language.text(
                "Elevación cancelada o denegada. La sesión sigue abierta.",
                "Elevation canceled or denied. The current session is still open.",
            ));
        }
    }
    fn check_updates(&mut self, manual: bool) {
        if self.update_job.is_some() {
            return;
        }
        self.hud.update = updater::State::Idle;
        if self.persistent && (manual || self.hud.config.check_updates) {
            self.hud.update = updater::State::Checking;
            self.update_job = Some(updater::start(None));
        }
    }

    fn poll_update(&mut self) {
        let Some(job) = &self.update_job else { return };
        let event = match job.try_recv() {
            Ok(event) => event,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => updater::Event::Status(updater::State::Failed),
        };
        self.update_job = None;
        match event {
            updater::Event::Status(status) => self.hud.update = status,
            updater::Event::Ready(setup) => {
                if self.save() && setup.launch() {
                    self.exit = true
                } else {
                    self.hud.update = updater::State::Failed
                }
            }
        }
    }

    fn apply(&mut self, action: Action, x: f32) -> Result<(), String> {
        self.panel.notice = None;
        self.panel.recording = false;
        let before = self.hud.config;
        match action {
            Action::Tab(tab) => {
                self.hud.settings_tab = tab;
                self.panel.focus = None;
                return Ok(());
            }
            Action::EditFields => {
                self.hud.editing_fields = !self.hud.editing_fields;
                self.panel.focus = None;
                return Ok(());
            }
            Action::CheckNow => {
                if self.persistent {
                    self.check_updates(true)
                } else {
                    self.panel.notice = Some(before.language.text(
                        "Modo demo · Sin conexión a GitHub",
                        "Demo mode · GitHub disabled",
                    ));
                }
                return Ok(());
            }
            Action::Install => {
                if let updater::State::Available(tag) = &self.hud.update {
                    if self.persistent && self.update_job.is_none() {
                        self.update_job = Some(updater::start(Some(tag.clone())));
                        self.hud.update = updater::State::Downloading;
                    }
                }
                return Ok(());
            }
            Action::Startup => {
                let enable = self.hud.startup != startup::State::On;
                if !self.persistent {
                    self.hud.startup = if enable {
                        startup::State::On
                    } else {
                        startup::State::Off
                    };
                } else {
                    self.hud.startup = startup::access(Some(enable));
                    if self.hud.startup == startup::State::Unavailable
                        || (self.hud.startup == startup::State::On) != enable
                    {
                        self.hud.startup = startup::access(None);
                        self.panel.notice = Some(before.language.text(
                            "No se pudo cambiar el inicio. Revisa Rustimeter.lnk en shell:startup.",
                            "Could not change startup. Check Rustimeter.lnk in shell:startup.",
                        ));
                    }
                }
                return Ok(());
            }
            Action::Shortcut => {
                self.panel.recording = true;
                unsafe {
                    SetFocus(self.panel.h);
                }
                return Ok(());
            }
            Action::ResetShortcut => self.set_shortcut(Shortcut::default()),
            Action::Done => {
                self.hide();
                return Ok(());
            }
            Action::Exit => {
                self.exit = true;
                return Ok(());
            }
            Action::Info => {
                message(self.panel.h, &crate::diagnosis(&self.hud));
                self.receive();
                return Ok(());
            }
            Action::Admin | Action::CpuAdmin => {
                self.restart_admin(action == Action::CpuAdmin);
                return Ok(());
            }
            _ => action.change(&mut self.hud.config, x),
        }
        let after = self.hud.config;
        if !before.check_updates && after.check_updates {
            self.check_updates(false);
        }
        if before.language != after.language {
            self.update_title();
        }
        if before.refresh_ms != after.refresh_ms {
            if let Some(p) = &self.poller {
                let _ = p.rates.send(after.refresh_ms);
            }
        }
        if before.wants_fps() != after.wants_fps() || action == Action::Retry {
            self.capture.take();
            self.capture = crate::start_capture(&mut self.hud);
        }
        self.apply_lock();
        if before.layout != after.layout
            || before.scale != after.scale
            || before.fields != after.fields
            || before.order != after.order
            || before.modules != after.modules
            || before.compact != after.compact
        {
            self.resize()?;
        }
        if !action.slider() {
            self.save();
        }
        Ok(())
    }
    fn panel_event(&mut self, m: &MSG) -> Result<bool, String> {
        let x = (m.lParam as i16) as f32 / self.panel.scale;
        let y = ((m.lParam >> 16) as i16) as f32 / self.panel.scale;
        let hit = || settings::hit(&self.hud, x, y);
        match m.message {
            CANCEL_EDIT => {
                if !self.panel.recording {
                    return Ok(false);
                }
                self.record_key(VK_ESCAPE);
            }
            WM_LBUTTONDOWN => {
                let action = hit();
                if self.panel.recording {
                    self.record_key(VK_ESCAPE);
                    if action == Some(Action::Shortcut) {
                        return Ok(true);
                    }
                }
                if let Some(a) = action {
                    self.panel.focus = Some(a);
                    if a.slider() {
                        self.panel.slider = Some(a);
                        unsafe {
                            SetCapture(self.panel.h);
                        }
                    }
                    self.apply(a, x)?;
                } else if y < 56. {
                    drag(self.panel.h, m.pt);
                    self.receive();
                }
            }
            WM_LBUTTONUP => {
                if let Some(a) = self.panel.slider.take() {
                    unsafe {
                        ReleaseCapture();
                    }
                    self.apply(a, x)?;
                    self.save();
                }
            }
            WM_MOUSEMOVE => {
                if let Some(a) = self.panel.slider {
                    if m.wParam & 1 == 0 {
                        self.panel.slider = None;
                        unsafe {
                            ReleaseCapture();
                        }
                        self.save();
                    } else {
                        self.apply(a, x)?;
                    }
                } else {
                    let item = hit();
                    let cursor = match item {
                        Some(a) if a.slider() => IDC_SIZEWE,
                        Some(_) => IDC_HAND,
                        None if y < 56. => IDC_SIZEALL,
                        _ => IDC_ARROW,
                    };
                    track_mouse(self.panel.h, cursor);
                    if self.panel.focus == item {
                        return Ok(false);
                    }
                    self.panel.focus = item;
                }
            }
            LEAVE => {
                if self.panel.slider.is_none() {
                    self.panel.focus = None;
                }
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if self.panel.recording => {
                if m.lParam & (1 << 30) == 0 {
                    self.record_key(m.wParam as u16);
                }
            }
            WM_KEYDOWN => {
                let key = m.wParam as u16;
                match key {
                    VK_ESCAPE if self.hud.editing_fields => self.apply(Action::EditFields, 0.)?,
                    VK_ESCAPE => self.hide(),
                    VK_TAB => {
                        let back = unsafe { GetKeyState(VK_SHIFT.into()) } < 0;
                        self.panel.focus = Some(settings::next(&self.hud, self.panel.focus, back));
                    }
                    VK_RETURN | VK_SPACE if m.lParam & (1 << 30) == 0 => {
                        if let Some(a) = self.panel.focus.filter(|a| !a.slider()) {
                            self.apply(a, 0.)?;
                        }
                    }
                    VK_LEFT | VK_RIGHT => {
                        let incr = if key == VK_LEFT { -1 } else { 1 };
                        let cfg = self.hud.config;
                        if let Some(a) = self.panel.focus.filter(Action::slider) {
                            let t = if a == Action::Opacity {
                                (cfg.opacity as i32 + incr) as f32 / 100.
                            } else {
                                (cfg.scale as i32 - 75 + 5 * incr) as f32 / 225.
                            };
                            self.apply(a, settings::slider_x(t))?;
                            self.save();
                        }
                    }
                    _ => {}
                }
            }
            DPI_CHANGED => {
                let scale = panel_scale(self.panel.h);
                if self.panel.scale != scale {
                    self.panel.scale = scale;
                    self.panel.canvas = Canvas::new(
                        settings::WIDTH,
                        settings::HEIGHT,
                        scale,
                        self.hud.config.language,
                    )?;
                }
            }
            _ => {
                dispatch(m);
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn receive(&mut self) -> bool {
        let Some(mut sample) = self.poller.as_ref().and_then(Poller::take) else {
            return false;
        };
        if self.capture.as_ref().is_some_and(Capture::stopped) {
            self.capture.take();
            self.hud.clear_frames();
            self.hud.fps_error = Some(ERROR_OPERATION_ABORTED);
        }
        sample.frames = self.capture.as_ref().and_then(Capture::sample);
        self.hud.record(sample);
        true
    }
    fn smoke(&mut self) -> Result<(), String> {
        if self.poller.is_some() {
            let until = Instant::now() + Duration::from_secs(8);
            while !self.receive() {
                if Instant::now() >= until {
                    return Err(self
                        .hud
                        .config
                        .language
                        .text(
                            "No se recibió la primera muestra.",
                            "The first sample did not arrive.",
                        )
                        .into());
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
        self.panel.align(self.h, self.hud.config.language)?;
        self.panel.open = true;
        self.hud.fps_error = Some(5);
        for language in [Language::Es, Language::En] {
            self.apply(Action::SetLanguage(language), 0.)?;
            for l in crate::config::Layout::ALL {
                self.apply(Action::Layout(l), 0.)?;
                for t in crate::config::Theme::ALL {
                    self.apply(Action::Theme(t), 0.)?;
                    self.redraw()?;
                }
            }
        }
        self.apply(Action::EditFields, 0.)?;
        for m in crate::config::Module::ALL {
            self.apply(Action::Field(m, 0), 0.)?;
        }
        self.redraw()?;
        self.apply(Action::EditFields, 0.)?;
        for layout in crate::config::Layout::ALL {
            self.apply(Action::Layout(layout), 0.)?;
            self.redraw()?;
        }
        self.apply(Action::ResetFields, 0.)?;
        for r in crate::config::RATES {
            self.apply(Action::Rate(r), 0.)?;
        }
        for a in [
            Action::Opacity,
            Action::Scale,
            Action::Compact,
            Action::Module(crate::config::Module::Cpu),
        ] {
            self.apply(a, 0.)?;
            self.redraw()?;
        }
        self.hide();
        Ok(())
    }
    fn run(&mut self, opts: &Options) -> Result<(), String> {
        self.redraw()?;
        if opts.smoke {
            return self.smoke();
        }
        unsafe {
            ShowWindow(self.h, SW_SHOWNOACTIVATE);
        }
        if self.persistent {
            self.tray = tray::Tray::new(self.h);
            // SAFETY: null requests a normal restart without any CLI overrides.
            use windows_sys::Win32::System::Recovery::*;
            unsafe {
                RegisterApplicationRestart(
                    null(),
                    RESTART_NO_CRASH | RESTART_NO_HANG | RESTART_NO_REBOOT,
                );
            }
            self.check_updates(false);
        }
        if opts.settings {
            self.open()?;
        }
        let mut m = MSG::default();
        while !self.exit {
            match unsafe { GetMessageW(&mut m, null_mut(), 0, 0) } {
                0 => break,
                -1 => return Err(std::io::Error::last_os_error().to_string()),
                _ => {}
            }
            if m.hwnd == self.panel.h {
                if self.panel_event(&m)? {
                    self.redraw()?;
                }
                continue;
            }
            let hit = || {
                self.hud.hit(
                    (m.lParam as i16) as f32 / self.scale,
                    ((m.lParam >> 16) as i16) as f32 / self.scale,
                )
            };
            match m.message {
                tray::EVENT => {
                    let action = self.tray.as_ref().and_then(|icon| {
                        icon.action(m.lParam as u32, self.hud.config.language, self.locked)
                    });
                    self.receive();
                    match action {
                        Some(tray::Action::Open) => self.open()?,
                        Some(tray::Action::Through) => self.apply(Action::Through, 0.)?,
                        Some(tray::Action::Exit) => break,
                        None => continue,
                    }
                }
                tray::RESTORE => {
                    if let Some(icon) = &mut self.tray {
                        icon.restore();
                    }
                    continue;
                }
                WM_TIMER if m.wParam == tray::RETRY => {
                    if let Some(icon) = &mut self.tray {
                        icon.retry();
                    }
                    continue;
                }
                FINISH => break,
                DISMISS => self.hide(),
                SAMPLE => {
                    self.poll_update();
                    if !self.receive() {
                        continue;
                    }
                }
                WM_HOTKEY => self.hotkey(m.wParam)?,
                DPI_CHANGED => self.resize()?,
                WM_MOUSEMOVE => {
                    let item = hit();
                    track_mouse(
                        self.h,
                        if item == Hit::Drag {
                            IDC_SIZEALL
                        } else {
                            IDC_HAND
                        },
                    );
                    if self.hud.hover == item {
                        continue;
                    }
                    self.hud.hover = item;
                }
                LEAVE => self.hud.hover = Hit::Drag,
                WM_RBUTTONUP => self.open()?,
                WM_LBUTTONDOWN => match hit() {
                    Hit::Drag => {
                        drag(self.h, m.pt);
                        self.receive();
                        self.save();
                    }
                    Hit::Close => break,
                    Hit::Menu => self.open()?,
                    Hit::Compact => self.apply(Action::Compact, 0.)?,
                },
                _ => {
                    dispatch(&m);
                    continue;
                }
            }
            self.redraw()?;
        }
        if !self.save() {
            message(
                self.h,
                self.hud.config.language.text(
                    "No se pudo guardar la configuración.",
                    "Could not save settings.",
                ),
            );
        }
        Ok(())
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        self.tray.take();
        self.poller.take();
        self.capture.take();
        self.binding.clear(self.h);
        unsafe {
            DestroyWindow(self.h);
        }
    }
}
fn dispatch(m: &MSG) {
    unsafe {
        TranslateMessage(m);
        DispatchMessageW(m);
    }
}
fn track_mouse(h: HWND, cursor: *const u16) {
    unsafe {
        SetCursor(LoadCursorW(null_mut(), cursor));
        let mut t = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE,
            hwndTrack: h,
            ..Default::default()
        };
        TrackMouseEvent(&mut t);
    }
}
pub fn run(opts: &Options) -> Result<(), String> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    Window::new(opts)?.run(opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next_notification(h: HWND, timeout: Duration) -> MSG {
        let until = Instant::now() + timeout;
        let mut m = MSG::default();
        loop {
            if unsafe { PeekMessageW(&mut m, h, SAMPLE, SAMPLE, PM_REMOVE) } != 0 {
                return m;
            }
            assert!(
                Instant::now() < until,
                "sampler failed to signal after a consumed notification"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn shortcut_toggles_native_transparency_and_cancel_keeps_binding() {
        let _runtime = crate::canvas::Runtime::start(Language::En).unwrap();
        let opts = Options {
            demo: true,
            ..Default::default()
        };
        let mut window = Window::new(&opts).unwrap();
        window.apply(Action::SetLanguage(Language::En), 0.).unwrap();
        assert!(crate::diagnosis(&window.hud).contains("CPU sensors"));
        assert_eq!(window.hud.fps_status(), "Demo data");
        let key: Shortcut = serde_json::from_str(r#""Ctrl + Alt + Shift + F21""#).unwrap();
        window.set_shortcut(key);
        assert!(window.binding.bind(window.h, key));
        let transparent =
            |h| unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) & WS_EX_TRANSPARENT as isize != 0 };
        window.hotkey(1).unwrap();
        assert!(transparent(window.h));
        assert!(window.hud.config.click_through);
        window.panel.recording = true;
        window.record_key(VK_F12);
        assert!(window.panel.notice.is_some());
        window.record_key(VK_ESCAPE);
        assert!(!window.panel.recording);
        assert_eq!(window.hud.config.shortcut, key);
        window.hotkey(2).unwrap();
        assert!(transparent(window.h));
        window.hotkey(1).unwrap();
        assert!(!transparent(window.h));
        assert!(!window.hud.config.click_through);
        window.binding.clear(window.h);
        window.apply(Action::Through, 0.).unwrap();
        assert!(!transparent(window.h));
        window.apply(Action::ResetShortcut, 0.).unwrap();
        assert_eq!(window.hud.config.shortcut, Shortcut::default());
        window.apply(Action::SetLanguage(Language::Es), 0.).unwrap();
        assert!(crate::diagnosis(&window.hud).contains("Sensores CPU"));
    }

    #[test]
    fn updates_resume_after_nested_message_loop() {
        let _runtime = crate::canvas::Runtime::start(Language::Es).unwrap();
        let opts = Options {
            smoke: true,
            cfg: Config {
                refresh_ms: 250,
                capture: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut window = Window::new(&opts).unwrap();
        // Windows moves and modal dialogs can dispatch the notification without
        // ever passing through our normal GetMessage loop. Leave the data unread.
        let first = next_notification(window.h, Duration::from_secs(8));
        dispatch(&first);
        let second = next_notification(window.h, Duration::from_secs(2));
        dispatch(&second);
        assert!(window.hud.sample.ram.is_none());
        next_notification(window.h, Duration::from_secs(2));
        assert!(window.receive());
        assert!(!window.receive(), "no backlog of stale samples");
        assert!(window.hud.sample.ram.is_some());
        // A normal update after recovery must still arrive.
        next_notification(window.h, Duration::from_secs(2));
        assert!(window.receive());
        window.redraw().unwrap();
        // Exercise the slow setting after a rate change, including the fast
        // path used on return from a native drag or the diagnostic dialog.
        for rate in [500, 1000] {
            window.apply(Action::Rate(rate), 0.).unwrap();
            let timeout = Duration::from_secs(4);
            dispatch(&next_notification(window.h, timeout));
            dispatch(&next_notification(window.h, timeout));
            assert!(window.receive());
            assert!(!window.receive());
            next_notification(window.h, timeout);
            assert!(window.receive());
        }
    }
}
