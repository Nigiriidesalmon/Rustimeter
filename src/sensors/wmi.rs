//! COM objects are created, used and released on the sensor worker only.
use super::{Candidates, Provider, Reading, Sensors};
use std::time::{Duration, Instant};
use windows::{
    Win32::System::{
        Com::*,
        Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE},
        Variant::VARIANT,
        Wmi::*,
    },
    core::{BSTR, PCWSTR, w},
};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}
pub(super) struct Reader {
    locator: IWbemLocator,
    services: [Option<IWbemServices>; 2],
    retry: [Instant; 2],
    // Dropped after the proxies.
    _apartment: Apartment,
}
fn prop(o: &IWbemClassObject, key: PCWSTR) -> Option<VARIANT> {
    let mut value = VARIANT::default();
    unsafe { o.Get(key, 0, &mut value, None, None) }.ok()?;
    Some(value)
}
fn query(s: &IWbemServices) -> Option<Sensors> {
    let text = BSTR::from(
        "SELECT Identifier, Name, SensorType, Value FROM Sensor WHERE SensorType='Temperature' OR SensorType='Power'",
    );
    let rows = unsafe {
        s.ExecQuery(
            &BSTR::from("WQL"),
            &text,
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )
    }
    .ok()?;
    let mut ranked = Candidates::default();
    for _ in 0..1024 {
        let mut row = [None];
        let mut n = 0;
        let rc = unsafe { rows.Next(200, &mut row, &mut n) };
        if rc.is_err() {
            return None;
        }
        if n == 0 {
            break;
        }
        let Some(obj) = &row[0] else {
            break;
        };
        let string = |key| {
            prop(obj, key)
                .and_then(|v| BSTR::try_from(&v).ok())
                .map(|b| b.to_string())
                .unwrap_or_default()
        };
        let id = string(w!("Identifier")).to_ascii_lowercase();
        if !["/amdcpu/0/", "/intelcpu/0/", "/cpu/0/"]
            .iter()
            .any(|prefix| id.starts_with(prefix))
        {
            continue;
        }
        let Some(v) = prop(obj, w!("Value")) else {
            continue;
        };
        // VariantToDouble accepts VT_EMPTY as zero. A missing measurement must stay absent.
        if unsafe { v.Anonymous.Anonymous.vt.0 } <= 1 {
            continue;
        }
        let Ok(value) = f64::try_from(&v) else {
            continue;
        };
        let ty = string(w!("SensorType"));
        ranked.add(
            ty.eq_ignore_ascii_case("temperature"),
            &string(w!("Name")),
            value as f32,
        );
    }
    ranked.values.valid().then_some(ranked.values)
}
impl Reader {
    pub(super) fn new() -> Option<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .ok()?;
        let apartment = Apartment;
        let locator = unsafe { CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER) }.ok()?;
        Some(Self {
            locator,
            services: [None, None],
            retry: [Instant::now(); 2],
            _apartment: apartment,
        })
    }
    fn connect(&self, namespace: &str) -> Option<IWbemServices> {
        let empty = BSTR::new();
        let service = unsafe {
            self.locator.ConnectServer(
                &BSTR::from(namespace),
                &empty,
                &empty,
                &empty,
                WBEM_FLAG_CONNECT_USE_MAX_WAIT.0,
                &empty,
                None,
            )
        }
        .ok()?;
        unsafe {
            CoSetProxyBlanket(
                &service,
                RPC_C_AUTHN_WINNT,
                RPC_C_AUTHZ_NONE,
                PCWSTR::null(),
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )
        }
        .ok()?;
        Some(service)
    }
    pub(super) fn sample(&mut self) -> Option<Reading> {
        for (i, (namespace, kind)) in [
            (r"ROOT\LibreHardwareMonitor", Provider::Libre),
            (r"ROOT\OpenHardwareMonitor", Provider::Open),
        ]
        .into_iter()
        .enumerate()
        {
            if self.retry[i] > Instant::now() {
                continue;
            }
            if self.services[i].is_none() {
                self.services[i] = self.connect(namespace);
            }
            if let Some(s) = self.services[i].as_ref().and_then(query) {
                return Some((s, kind));
            }
            self.services[i] = None;
            self.retry[i] = Instant::now() + Duration::from_secs(4);
        }
        None
    }
}
