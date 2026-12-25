//! Foreground Present telemetry. DXGI and D3D9 are tracked per swap chain.
//! Kernel Present is a separate fallback for other paths, including Vulkan.
use std::{
    cell::Cell,
    collections::{HashMap, VecDeque},
    ptr::{null, null_mut},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::GetLastError,
        System::Diagnostics::Etw::*,
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
    core::{GUID, w},
};

const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
const D3D9: GUID = GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9);
const DXGK: GUID = GUID::from_u128(0x802ec45a_1e99_4b83_9920_87c98277ba9d);
#[derive(Default, Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub enum Source {
    #[default]
    Dxgi,
    D3d9,
    Kernel,
}
impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dxgi => "DXGI",
            Self::D3d9 => "D3D9",
            Self::Kernel => "DxgKrnl · Present",
        }
    }
}
const SECOND: i64 = 10_000_000; // ProcessTrace converts QPC timestamps to 100 ns.
const LOG_NAME: *const u16 = w!("Rustimeter.DXGI");

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub source: Source,
    pub fps: f32,
    pub low: Option<f32>,
    pub ms: f32,
    pub recent_ms: [f32; 32],
}

#[derive(Default)]
struct Stream {
    last: i64,
    samples: VecDeque<(i64, i64)>,
    deltas: Vec<i64>,
}
impl Stream {
    fn push(&mut self, now: i64) {
        if now <= self.last {
            return;
        }
        let delta = now - self.last;
        if delta > 2 * SECOND {
            self.samples.clear();
        } else if self.last != 0 {
            self.samples.push_back((now, delta));
        }
        self.last = now;
        while self.samples.len() > 20000
            || self
                .samples
                .front()
                .is_some_and(|s| now - s.0 > 10 * SECOND)
        {
            self.samples.pop_front();
        }
    }
    fn stats(&mut self, source: Source) -> Option<Stats> {
        let (sum, n) = self
            .samples
            .iter()
            .rev()
            .take_while(|s| self.last - s.0 < SECOND)
            .fold((0i64, 0usize), |(sum, n), s| (sum + s.1, n + 1));
        if n < 2 {
            return None;
        }
        let ms = sum as f32 / (n as f32 * 10000.);
        let low = if self.samples.len() >= 100 {
            let deltas = &mut self.deltas;
            deltas.clear();
            deltas.extend(self.samples.iter().map(|&(_, d)| d));
            let count = deltas.len().div_ceil(100);
            deltas.select_nth_unstable_by(count - 1, |a, b| b.cmp(a));
            Some((SECOND * count as i64) as f32 / deltas[..count].iter().sum::<i64>() as f32)
        } else {
            None
        };
        let mut recent_ms = [0.; 32];
        for (slot, &(_, ticks)) in recent_ms.iter_mut().rev().zip(self.samples.iter().rev()) {
            *slot = ticks as f32 / 10000.;
        }
        Some(Stats {
            source,
            recent_ms,
            fps: 1000. / ms,
            ms,
            low,
        })
    }
}

#[derive(Default)]
struct Frames {
    pid: u32,
    updated: Option<Instant>,
    streams: HashMap<(Source, u64), Stream>,
}
impl Frames {
    fn push(&mut self, pid: u32, source: Source, swap: u64, now: i64) {
        let chain = (source, swap);
        if self.pid != pid {
            self.pid = pid;
            self.streams.clear();
        }
        self.updated = Some(Instant::now());
        if self.streams.len() >= 32 && !self.streams.contains_key(&chain) {
            self.streams.retain(|_, s| now - s.last < SECOND);
            if self.streams.len() >= 32 {
                return;
            }
        }
        self.streams.entry(chain).or_default().push(now);
    }
    fn best(&mut self) -> Option<Stats> {
        if self.updated?.elapsed() > Duration::from_secs(2) {
            return None;
        }
        let last = self.streams.values().map(|s| s.last).max()?;
        // Do not add a kernel event to a DXGI frame or combine swap chains.
        let ((src, _), stream) = self
            .streams
            .iter_mut()
            .filter(|(_, s)| last - s.last < SECOND / 2 && s.samples.len() >= 2)
            .max_by_key(|((src, _), s)| {
                (
                    *src != Source::Kernel,
                    s.samples
                        .iter()
                        .rev()
                        .take_while(|t| last - t.0 < SECOND)
                        .count(),
                )
            })?;
        stream.stats(*src)
    }
}

const FOREGROUND_TTL: Duration = Duration::from_millis(16);
thread_local! {
    // Each ProcessTrace consumer has a dedicated thread. Keep the fast path
    // independent of the shared frame lock and of the ETW payload lifetime.
    static FOREGROUND: Cell<Option<(Instant, u32)>> = const { Cell::new(None) };
}

fn cached_pid(
    cache: &Cell<Option<(Instant, u32)>>,
    now: Instant,
    query: impl FnOnce() -> u32,
) -> u32 {
    if let Some((checked, pid)) = cache.get() {
        if now.duration_since(checked) < FOREGROUND_TTL {
            return pid;
        }
    }
    let pid = query();
    cache.set(Some((now, pid)));
    pid
}

fn foreground() -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    }
    pid
}

fn same(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}
fn decode(provider: &GUID, id: u16, payload: &[u8]) -> Option<(Source, u64)> {
    if same(provider, &DXGK) && id == 184 {
        return Some((Source::Kernel, 0));
    }
    let source = if same(provider, &DXGI) && matches!(id, 42 | 55) {
        Source::Dxgi
    } else if same(provider, &D3D9) && id == 1 {
        Source::D3d9
    } else {
        return None;
    };
    let chain = u64::from_le_bytes(payload.get(..8)?.try_into().ok()?);
    let flags = u32::from_le_bytes(payload.get(8..12)?.try_into().ok()?);
    if source == Source::Dxgi && flags & 1 != 0 {
        return None;
    }
    Some((source, chain))
}
unsafe extern "system" fn on_event(ptr: *mut EVENT_RECORD) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: ProcessTrace owns this record only for the lifetime of this callback.
    let rec = unsafe { &*ptr };
    let h = &rec.EventHeader;
    if h.ProcessId == 0 || h.ProcessId == std::process::id() || rec.UserContext.is_null() {
        return;
    }
    let payload = if rec.UserData.is_null() {
        &[][..]
    } else {
        unsafe {
            std::slice::from_raw_parts(rec.UserData.cast::<u8>(), usize::from(rec.UserDataLength))
        }
    };
    let Some((source, chain)) = decode(&h.ProviderId, h.EventDescriptor.Id, payload) else {
        return;
    };
    if h.ProcessId != FOREGROUND.with(|cache| cached_pid(cache, Instant::now(), foreground)) {
        return;
    }
    // The consumer retains its Arc until ProcessTrace returns.
    let lock = unsafe { &*rec.UserContext.cast::<Mutex<Frames>>() };
    if let Ok(mut frames) = lock.lock() {
        frames.push(h.ProcessId, source, chain, h.TimeStamp);
    }
}

#[repr(C)]
struct EventIds {
    include: u8,
    reserved: u8,
    count: u16,
    ids: [u16; 2],
}
fn enable(session: CONTROLTRACE_HANDLE, id: &GUID, keywords: u64, ids: &[u16]) -> u32 {
    let mut list = EventIds {
        include: 1,
        reserved: 0,
        count: ids.len() as u16,
        ids: [0; 2],
    };
    list.ids[..ids.len()].copy_from_slice(ids);
    let mut filter = EVENT_FILTER_DESCRIPTOR {
        Ptr: std::ptr::addr_of!(list) as u64,
        Size: 4 + 2 * ids.len() as u32,
        Type: EVENT_FILTER_TYPE_EVENT_ID,
    };
    let params = ENABLE_TRACE_PARAMETERS {
        Version: ENABLE_TRACE_PARAMETERS_VERSION_2,
        EnableFilterDesc: &mut filter,
        FilterDescCount: 1,
        ..Default::default()
    };
    // Synchronous enable keeps all filter descriptors alive through the API call.
    unsafe {
        EnableTraceEx2(
            session,
            id,
            EVENT_CONTROL_CODE_ENABLE_PROVIDER,
            TRACE_LEVEL_VERBOSE as u8,
            keywords,
            0,
            1000,
            &params,
        )
    }
}

// EVENT_TRACE_PROPERTIES is followed by storage for the UTF-16 session name.
#[repr(C)]
struct Properties {
    data: EVENT_TRACE_PROPERTIES,
    name: [u16; 128],
}
impl Properties {
    fn new() -> Self {
        let mut data = EVENT_TRACE_PROPERTIES::default();
        data.Wnode.BufferSize = size_of::<Self>() as u32;
        data.Wnode.ClientContext = 1;
        data.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        data.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        data.BufferSize = 32;
        data.MinimumBuffers = 4;
        data.MaximumBuffers = 64;
        data.FlushTimer = 1;
        data.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        Self {
            data,
            name: [0; 128],
        }
    }
}

pub struct Capture {
    pub providers: [bool; 3],
    session: CONTROLTRACE_HANDLE,
    frames: Arc<Mutex<Frames>>,
    consumer: Option<(PROCESSTRACE_HANDLE, thread::JoinHandle<()>)>,
}

impl Capture {
    pub fn start() -> Result<Self, u32> {
        let mut props = Properties::new();
        let mut session = CONTROLTRACE_HANDLE::default();
        // Never stop or attach to a session that we did not create.
        let rc = unsafe { StartTraceW(&mut session, LOG_NAME, &mut props.data) };
        if rc != 0 {
            return Err(rc);
        }
        let frames = Arc::new(Mutex::new(Frames::default()));
        let mut capture = Self {
            providers: [false; 3],
            session,
            frames: frames.clone(),
            consumer: None,
        };
        let codes = [
            enable(session, &DXGI, 2, &[42, 55]),
            enable(session, &D3D9, 2, &[1]),
            enable(session, &DXGK, 0x0800_0001, &[184]),
        ];
        capture.providers = codes.map(|rc| rc == 0);
        if !capture.providers.iter().any(|&v| v) {
            return Err(if codes.contains(&5) { 5 } else { codes[0] });
        }
        let mut name: Vec<u16> = "Rustimeter.DXGI".encode_utf16().chain([0]).collect();
        let mut log = EVENT_TRACE_LOGFILEW {
            LoggerName: name.as_mut_ptr(),
            Context: Arc::as_ptr(&frames).cast_mut().cast(),
            ..Default::default()
        };
        log.Anonymous1.ProcessTraceMode =
            PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        log.Anonymous2.EventRecordCallback = Some(on_event);
        let handle = unsafe { OpenTraceW(&mut log) };
        if handle.Value == u64::MAX {
            return Err(unsafe { GetLastError() });
        }
        let worker = thread::Builder::new().name("dxgi".into()).spawn(move || {
            unsafe {
                ProcessTrace(&handle, 1, null(), null());
            }
            drop((frames, name));
        });
        match worker {
            Ok(worker) => capture.consumer = Some((handle, worker)),
            Err(_) => {
                unsafe {
                    CloseTrace(handle);
                }
                return Err(8);
            }
        }
        Ok(capture)
    }
    pub fn stopped(&self) -> bool {
        self.consumer.as_ref().is_some_and(|(_, h)| h.is_finished())
    }
    pub fn sample(&self) -> Option<Stats> {
        let pid = foreground();
        let mut frames = self.frames.lock().ok()?;
        if frames.pid != pid {
            return None;
        }
        frames.best()
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let mut props = Properties::new();
        unsafe {
            ControlTraceW(
                self.session,
                null_mut(),
                &mut props.data,
                EVENT_TRACE_CONTROL_STOP,
            );
        }
        if let Some((handle, worker)) = self.consumer.take() {
            unsafe {
                CloseTrace(handle);
            }
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn event_ids_flags_and_kernel_fallback() {
        let mut b = [0u8; 12];
        b[0] = 42;
        assert_eq!(decode(&DXGI, 42, &b), Some((Source::Dxgi, 42)));
        assert_eq!(decode(&DXGI, 55, &b), Some((Source::Dxgi, 42)));
        b[8] = 1;
        assert_eq!(decode(&DXGI, 42, &b), None);
        assert_eq!(decode(&D3D9, 1, &b), Some((Source::D3d9, 42)));
        assert_eq!(decode(&DXGK, 184, &[]), Some((Source::Kernel, 0)));
        assert_eq!(decode(&DXGI, 42, &b[..8]), None);
        let mut f = Frames::default();
        for n in 1..=50 {
            f.push(1, Source::Kernel, 0, n * 100000);
        }
        assert_eq!(f.best().unwrap().source, Source::Kernel);
        for n in 51..=100 {
            f.push(1, Source::Dxgi, 42, n * 100000);
            f.push(1, Source::Kernel, 0, n * 100000 + 10);
        }
        let m = f.best().unwrap();
        assert_eq!(m.source, Source::Dxgi);
        assert_eq!(m.fps, 100.);
    }
    #[test]
    fn rate_low_and_long_pause() {
        let mut s = Stream::default();
        for n in 1..=100 {
            s.push(n * 100000);
        }
        assert!(s.stats(Source::Dxgi).unwrap().low.is_none());
        s.push(10400000);
        let result = s.stats(Source::Dxgi).unwrap();
        assert_eq!(result.low, Some(25.));
        assert_eq!(result.recent_ms[31], 40.);
        assert_eq!(result.recent_ms[30], 10.);
        assert!(result.fps < 100. && result.fps > 90.);
        let buffer = s.deltas.as_ptr();
        assert_eq!(s.stats(Source::Dxgi).unwrap().low, Some(25.));
        assert_eq!(s.deltas.as_ptr(), buffer);
        s.push(40000000);
        assert!(s.stats(Source::Dxgi).is_none());
    }
    #[test]
    fn foreground_queries_are_bounded_and_refresh_after_focus_changes() {
        let cache = Cell::new(None);
        let start = Instant::now();
        assert_eq!(cached_pid(&cache, start, || 42), 42);
        for ms in 0..16 {
            assert_eq!(
                cached_pid(&cache, start + Duration::from_millis(ms), || panic!(
                    "extra query"
                )),
                42
            );
        }
        assert_eq!(cached_pid(&cache, start + FOREGROUND_TTL, || 0), 0);
        assert_eq!(cached_pid(&cache, start + FOREGROUND_TTL * 2, || 73), 73);
    }
    #[test]
    fn isolates_foreground_and_swap_chains() {
        let mut f = Frames::default();
        for i in 1..=120 {
            f.push(1, Source::Dxgi, 10, i * 100000);
            if i % 2 == 0 {
                f.push(1, Source::Dxgi, 20, i * 100000);
            }
        }
        assert_eq!(f.best().unwrap().fps, 100.);
        f.push(2, Source::Dxgi, 10, 12100000);
        assert!(f.best().is_none());
    }
}
