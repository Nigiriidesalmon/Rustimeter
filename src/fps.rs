//! Opt-in DXGI Present_Start monitor. No process handles, hooks or trace files.
//! Only the foreground process is counted. See README for the limits of this estimate.
use std::{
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
const SECOND: i64 = 10_000_000; // ProcessTrace converts QPC timestamps to 100 ns.
const LOG_NAME: *const u16 = w!("FerriteHUD.DXGI");

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub fps: f32,
    pub low: Option<f32>,
    pub ms: f32,
}

#[derive(Default)]
struct Stream {
    last: i64,
    samples: VecDeque<(i64, i64)>,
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
    fn stats(&self) -> Option<Stats> {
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
            let mut deltas: Vec<_> = self.samples.iter().map(|&(_, d)| d).collect();
            let count = deltas.len().div_ceil(100);
            deltas.select_nth_unstable_by(count - 1, |a, b| b.cmp(a));
            Some((SECOND * count as i64) as f32 / deltas[..count].iter().sum::<i64>() as f32)
        } else {
            None
        };
        Some(Stats {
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
    streams: HashMap<u64, Stream>,
}
impl Frames {
    fn push(&mut self, pid: u32, chain: u64, now: i64) {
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
    fn best(&self) -> Option<Stats> {
        if self.updated?.elapsed() > Duration::from_secs(2) {
            return None;
        }
        let last = self.streams.values().map(|s| s.last).max()?;
        self.streams
            .values()
            .filter(|s| last - s.last < SECOND / 2)
            .max_by_key(|s| {
                s.samples
                    .iter()
                    .rev()
                    .take_while(|t| last - t.0 < SECOND)
                    .count()
            })?
            .stats()
    }
}

fn foreground() -> u32 {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    }
    pid
}

unsafe extern "system" fn on_event(ptr: *mut EVENT_RECORD) {
    if ptr.is_null() {
        return;
    }
    // SAFETY: ProcessTrace owns the record and payload for this callback.
    let rec = unsafe { &*ptr };
    let h = &rec.EventHeader;
    if h.ProviderId.data1 != DXGI.data1
        || h.ProviderId.data2 != DXGI.data2
        || h.ProviderId.data3 != DXGI.data3
        || h.ProviderId.data4 != DXGI.data4
        || h.EventDescriptor.Id != 42
        || h.ProcessId == std::process::id()
        || h.ProcessId != foreground()
        || rec.UserContext.is_null()
        || rec.UserData.is_null()
        || rec.UserDataLength < 12
    {
        return;
    }
    let data = rec.UserData.cast::<u8>();
    let chain = unsafe { data.cast::<u64>().read_unaligned() };
    let flags = unsafe { data.add(8).cast::<u32>().read_unaligned() };
    if flags & 1 != 0 {
        return;
    } // DXGI_PRESENT_TEST
    // The consumer thread retains an Arc until ProcessTrace returns.
    let lock = unsafe { &*rec.UserContext.cast::<Mutex<Frames>>() };
    if let Ok(mut frames) = lock.lock() {
        frames.push(h.ProcessId, chain, h.TimeStamp);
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
            session,
            frames: frames.clone(),
            consumer: None,
        };
        let rc = unsafe {
            EnableTraceEx2(
                session,
                &DXGI,
                EVENT_CONTROL_CODE_ENABLE_PROVIDER,
                TRACE_LEVEL_VERBOSE as u8,
                2,
                0,
                1000,
                null(),
            )
        };
        if rc != 0 {
            return Err(rc);
        }
        let mut name: Vec<u16> = "FerriteHUD.DXGI".encode_utf16().chain([0]).collect();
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
    pub fn sample(&self) -> Option<Stats> {
        let pid = foreground();
        let frames = self.frames.lock().ok()?;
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
    fn rate_low_and_long_pause() {
        let mut s = Stream::default();
        for n in 1..=100 {
            s.push(n * 100000);
        }
        assert!(s.stats().unwrap().low.is_none());
        s.push(10400000);
        let result = s.stats().unwrap();
        assert_eq!(result.low, Some(25.));
        assert!(result.fps < 100. && result.fps > 90.);
        s.push(40000000);
        assert!(s.stats().is_none());
    }
    #[test]
    fn isolates_foreground_and_swap_chains() {
        let mut f = Frames::default();
        for i in 1..=120 {
            f.push(1, 10, i * 100000);
            if i % 2 == 0 {
                f.push(1, 20, i * 100000);
            }
        }
        assert_eq!(f.best().unwrap().fps, 100.);
        f.push(2, 10, 12100000);
        assert!(f.best().is_none());
    }
}
