//! Optional NVIDIA driver API. Only resolve the system copy of NVML.
use crate::metrics::Gpu;
use std::{
    ffi::{CStr, c_void},
    ptr::null_mut,
};
use windows_sys::{
    Win32::{
        Foundation::{FreeLibrary, HMODULE},
        System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
    },
    core::w,
};

type Device = *mut c_void;
type Init = unsafe extern "C" fn() -> i32;
type ByIndex = unsafe extern "C" fn(u32, *mut Device) -> i32;
type Temperature = unsafe extern "C" fn(Device, u32, *mut u32) -> i32;
type Power = unsafe extern "C" fn(Device, *mut u32) -> i32;
type Usage = unsafe extern "C" fn(Device, *mut Util) -> i32;
type Memory = unsafe extern "C" fn(Device, *mut Vram) -> i32;

#[repr(C)]
#[derive(Default)]
struct Util {
    gpu: u32,
    memory: u32,
}
#[repr(C)]
#[derive(Default)]
struct Vram {
    total: u64,
    free: u64,
    used: u64,
}

pub struct Nvml {
    dll: HMODULE,
    shutdown: Option<Init>,
    device: Device,
    temp: Option<Temperature>,
    power: Option<Power>,
    usage: Option<Usage>,
    memory: Option<Memory>,
}

// SAFETY: Each call below must pair the symbol with its exact NVML C signature.
// Function pointers are private and cannot outlive the owning module.
unsafe fn resolve<T: Copy>(dll: HMODULE, name: &CStr) -> Option<T> {
    let ptr = unsafe { GetProcAddress(dll, name.as_ptr().cast()) }?;
    assert_eq!(size_of::<T>(), size_of_val(&ptr));
    Some(unsafe { std::mem::transmute_copy(&ptr) })
}

impl Nvml {
    pub fn open() -> Option<Self> {
        unsafe {
            let dll = LoadLibraryExW(w!("nvml.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
            if dll.is_null() {
                return None;
            }
            let mut nv = Self {
                dll,
                shutdown: None,
                device: null_mut(),
                temp: resolve(dll, c"nvmlDeviceGetTemperature"),
                power: resolve(dll, c"nvmlDeviceGetPowerUsage"),
                usage: resolve(dll, c"nvmlDeviceGetUtilizationRates"),
                memory: resolve(dll, c"nvmlDeviceGetMemoryInfo"),
            };
            let init: Init = resolve(dll, c"nvmlInit_v2")?;
            let shutdown: Init = resolve(dll, c"nvmlShutdown")?;
            let get: ByIndex = resolve(dll, c"nvmlDeviceGetHandleByIndex_v2")?;
            if init() != 0 {
                return None;
            }
            nv.shutdown = Some(shutdown);
            if get(0, &mut nv.device) != 0 || nv.device.is_null() {
                return None;
            }
            Some(nv)
        }
    }

    pub fn sample(&self) -> Gpu {
        let mut t = 0;
        let mut watts = 0;
        let mut util = Util::default();
        let mut ram = Vram::default();
        let d = self.device;
        unsafe {
            Gpu {
                temp: self.temp.filter(|f| f(d, 0, &mut t) == 0).map(|_| t as f32),
                power: self
                    .power
                    .filter(|f| f(d, &mut watts) == 0)
                    .map(|_| watts as f32 / 1000.),
                load: self
                    .usage
                    .filter(|f| f(d, &mut util) == 0)
                    .map(|_| util.gpu as f32),
                memory: self
                    .memory
                    .filter(|f| f(d, &mut ram) == 0 && ram.total > 0)
                    .map(|_| (ram.used, ram.total)),
            }
        }
    }
}

impl Drop for Nvml {
    fn drop(&mut self) {
        unsafe {
            if let Some(close) = self.shutdown {
                close();
            }
            FreeLibrary(self.dll);
        }
    }
}
