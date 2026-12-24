//! English PDH names work on localized editions of Windows.
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::System::Performance::*,
    core::{PCWSTR, w},
};

pub struct Counters {
    query: PDH_HQUERY,
    clock: PDH_HCOUNTER,
    load: PDH_HCOUNTER,
}
impl Counters {
    pub fn new() -> Option<Self> {
        let mut query = null_mut();
        if unsafe { PdhOpenQueryW(null(), 0, &mut query) } != 0 {
            return None;
        }
        let add = |path: PCWSTR| {
            let mut c = null_mut();
            if unsafe { PdhAddEnglishCounterW(query, path, 0, &mut c) } == 0 {
                c
            } else {
                null_mut()
            }
        };
        let clock = add(w!("\\Processor Information(_Total)\\Processor Frequency"));
        let load = add(w!("\\Processor(_Total)\\% Processor Time"));
        unsafe {
            PdhCollectQueryData(query);
        }
        Some(Self { query, clock, load })
    }
    pub fn read(&mut self) -> (Option<f32>, Option<f32>) {
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return (None, None);
        }
        let value = |c: PDH_HCOUNTER| {
            if c.is_null() {
                return None;
            }
            let mut val = PDH_FMT_COUNTERVALUE::default();
            if unsafe { PdhGetFormattedCounterValue(c, PDH_FMT_DOUBLE, null_mut(), &mut val) } != 0
                || val.CStatus > 1
            {
                return None;
            }
            let n = unsafe { val.Anonymous.doubleValue } as f32;
            n.is_finite().then_some(n)
        };
        (
            value(self.clock).filter(|&v| v > 0.),
            value(self.load).map(|v| v.clamp(0., 100.)),
        )
    }
}
impl Drop for Counters {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
