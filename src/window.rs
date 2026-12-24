//! Single Win32 event loop. Settings are an owned top-level window with an
//! independent DPI scale. No Rust references are stored in the native callback.
use crate::{
    Options,
    canvas::Canvas,
    config::Config,
    fps::Capture,
    hud::{Hit, Hud},
    metrics::{Monitor, Sample},
    settings::{self, Action},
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
            WM_ERASEBKGND => 1,
            _ => DefWindowProcW(h, msg, wp, lp),
        }
    }
}
fn make_window(position: Option<[i32; 2]>) -> Result<(HWND, HWND), String> {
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
            w!("Ferrite HUD"),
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
            w!("Ferrite HUD · Ajustes"),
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
}
impl Panel {
    fn new(h: HWND) -> Result<Self, String> {
        let scale = panel_scale(h);
        Ok(Self {
            h,
            canvas: Canvas::new(settings::WIDTH, settings::HEIGHT, scale)?,
            scale,
            open: false,
            focus: None,
            slider: None,
            notice: None,
        })
    }
    fn align(&mut self, owner: HWND) -> Result<(), String> {
        let scale = panel_scale(owner);
        if self.scale != scale {
            self.canvas = Canvas::new(settings::WIDTH, settings::HEIGHT, scale)?;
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
        settings::paint(&self.canvas, hud, self.focus, self.notice);
        if !self.canvas.show(self.h) {
            return Err("No se pudo dibujar Ajustes.".into());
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
    exit: bool,
}
impl Window {
    fn new(opts: &Options) -> Result<Self, String> {
        let (h, panel) = make_window(opts.cfg.position)?;
        let mut hud = Hud::new(opts.cfg, opts.demo);
        let scale = dpi(h) * opts.cfg.zoom();
        let (w, height) = hud.size();
        let canvas = Canvas::new(w, height, scale)?;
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
            panel: Panel::new(panel)?,
            capture,
            poller: (!opts.demo).then(|| Poller::new(h, opts.port, opts.cfg.refresh_ms)),
            persistent: !opts.demo && !opts.smoke,
            locked: false,
            exit: false,
        };
        app.apply_lock();
        Ok(app)
    }
    fn resize(&mut self) -> Result<(), String> {
        self.scale = dpi(self.h) * self.hud.config.zoom();
        let (w, h) = self.hud.size();
        self.canvas = Canvas::new(w, h, self.scale)?;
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
        self.panel.notice = Some("No se pudo guardar config.json. Comprueba los permisos.");
        false
    }
    fn open(&mut self) -> Result<(), String> {
        self.panel.align(self.h)?;
        self.panel.open = true;
        self.panel.focus = None;
        self.panel.paint(&self.hud)?;
        unsafe {
            ShowWindow(self.panel.h, SW_SHOW);
            SetForegroundWindow(self.panel.h);
        }
        Ok(())
    }
    fn hide(&mut self) {
        if !self.save() {
            message(
                self.panel.h,
                "No se pudo guardar config.json. Los cambios siguen activos hasta cerrar.",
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
    fn apply_lock(&mut self) {
        if self.locked == self.hud.config.click_through {
            return;
        }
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
                    self.panel.notice =
                        Some("Ctrl + Alt + F8 está en uso. El visor sigue siendo interactivo.");
                    self.hud.config.click_through = false;
                    return;
                }
                SetWindowLongPtrW(self.h, GWL_EXSTYLE, style | bit);
            }
        }
        self.locked = self.hud.config.click_through;
        self.hud.hover = Hit::Drag;
    }
    fn restart_admin(&mut self) {
        // Only an explicit click after ERROR_ACCESS_DENIED may request UAC.
        if self.hud.fps_error != Some(ERROR_ACCESS_DENIED) || !self.persistent {
            return;
        }
        if !self.save() {
            return;
        }
        let Ok(path) = std::env::current_exe() else {
            self.panel.notice = Some("No se pudo localizar el ejecutable.");
            return;
        };
        let exe: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let rc = unsafe {
            ShellExecuteW(
                self.panel.h,
                w!("runas"),
                exe.as_ptr(),
                w!("--fps"),
                null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        if rc > 32 {
            self.exit = true;
        } else {
            self.panel.notice = Some("Elevación cancelada o denegada. La sesión sigue abierta.");
        }
    }
    fn apply(&mut self, action: Action, x: f32) -> Result<(), String> {
        self.panel.notice = None;
        let before = self.hud.config;
        match action {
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
            Action::Admin => {
                self.restart_admin();
                return Ok(());
            }
            _ => action.change(&mut self.hud.config, x),
        }
        let after = self.hud.config;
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
            WM_LBUTTONDOWN => {
                if let Some(a) = hit() {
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
            WM_KEYDOWN => {
                let key = m.wParam as u16;
                match key {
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
                    self.panel.canvas = Canvas::new(settings::WIDTH, settings::HEIGHT, scale)?;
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
                    return Err("No se recibió la primera muestra.".into());
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
        self.panel.align(self.h)?;
        self.panel.open = true;
        self.hud.fps_error = Some(5);
        for l in crate::config::Layout::ALL {
            self.apply(Action::Layout(l), 0.)?;
            for t in crate::config::Theme::ALL {
                self.apply(Action::Theme(t), 0.)?;
                self.redraw()?;
            }
        }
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
                FINISH => break,
                DISMISS => self.hide(),
                SAMPLE => {
                    if !self.receive() {
                        continue;
                    }
                }
                WM_HOTKEY if m.wParam == 1 && self.locked => self.apply(Action::Through, 0.)?,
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
            message(self.h, "No se pudo guardar la configuración.");
        }
        Ok(())
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        self.poller.take();
        self.capture.take();
        unsafe {
            if self.locked {
                UnregisterHotKey(self.h, 1);
            }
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
    fn updates_resume_after_nested_message_loop() {
        let _runtime = crate::canvas::Runtime::start().unwrap();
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
