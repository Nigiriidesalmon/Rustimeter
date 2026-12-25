//! Optional LibreHardwareMonitor data from a loopback-only connection.
use serde_json::Value;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    time::{Duration, Instant},
};

use super::Sensors;

const MAX_BYTES: usize = 2 * 1024 * 1024;

pub fn fetch(port: u16) -> Option<Sensors> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let timeout = Duration::from_millis(300);
    let deadline = Instant::now() + timeout;
    let mut stream = TcpStream::connect_timeout(&addr, timeout).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    write!(
        stream,
        "GET /data.json HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .ok()?;
    let mut bytes = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let left = deadline.checked_duration_since(Instant::now())?;
        stream.set_read_timeout(Some(left)).ok()?;
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        if bytes.len() + n > MAX_BYTES {
            return None;
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    let (headers, body) = std::str::from_utf8(&bytes).ok()?.split_once("\r\n\r\n")?;
    if headers.lines().next()?.split_whitespace().nth(1)? != "200" {
        return None;
    }
    parse(body)
}

fn parse(body: &str) -> Option<Sensors> {
    let json: Value = serde_json::from_str(body).ok()?;
    let mut stack = vec![&json];
    let mut output = Sensors::default();
    let (mut t_rank, mut w_rank) = (0, 0);
    while let Some(node) = stack.pop() {
        if let Some(children) = node["Children"].as_array() {
            stack.extend(children);
        }
        let Some(id) = node["SensorId"].as_str() else {
            continue;
        };
        if !["/amdcpu/0/", "/intelcpu/0/", "/cpu/0/"].iter().any(|s| {
            id.as_bytes()
                .get(..s.len())
                .is_some_and(|p| p.eq_ignore_ascii_case(s.as_bytes()))
        }) {
            continue;
        }
        let has_kind = |kind: &[u8]| {
            id.as_bytes()
                .windows(kind.len())
                .any(|part| part.eq_ignore_ascii_case(kind))
        };
        let temperature = has_kind(b"/temperature/");
        let power = has_kind(b"/power/");
        if !temperature && !power {
            continue;
        }
        let text = node["Value"].as_str().unwrap_or("");
        let Some(number) = text.split_whitespace().next() else {
            continue;
        };
        let normalized;
        let number = if number.contains(',') {
            normalized = number.replace(',', ".");
            normalized.as_str()
        } else {
            number
        };
        let Ok(v) = number.parse::<f32>() else {
            continue;
        };
        let name = node["Text"].as_str().unwrap_or("").to_ascii_lowercase();
        if temperature {
            let rank = if name.contains("tctl/tdie") {
                4
            } else if name.contains("package") || name == "cpu core" {
                3
            } else if name.contains("core average")
                || name.contains("core max")
                || name.contains("(tdie)")
            {
                2
            } else if name.contains("(tctl)") {
                1
            } else {
                0
            };
            let c = if text.contains('F') {
                (v - 32.) / 1.8
            } else {
                v
            };
            if rank > t_rank && (0.0..=150.).contains(&c) {
                output.temp = Some(c);
                t_rank = rank;
            }
        }
        if power && !text.contains("kW") {
            let rank = if name.contains("package") {
                3
            } else if name.contains("ppt") {
                2
            } else {
                0
            };
            if rank > w_rank && (0.0..=2000.).contains(&v) {
                output.power = Some(v);
                w_rank = rank;
            }
        }
    }
    Some(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_local_hardware_monitor_response() {
        use std::{net::TcpListener, thread};
        let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = server.local_addr().unwrap().port();
        let fixture = thread::spawn(move || {
            let (mut client, _) = server.accept().unwrap();
            let mut reader = std::io::BufReader::new(&client);
            let mut request = String::new();
            while !request.ends_with("\r\n\r\n") {
                assert!(std::io::BufRead::read_line(&mut reader, &mut request).unwrap() > 0);
            }
            assert!(request.starts_with("GET /data.json HTTP/1.0"));
            let body = r#"{"Children":[{"SensorId":"/amdcpu/0/power/0","Text":"Package","Value":"46,7 W"}]}"#;
            write!(
                client,
                "HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        });
        let result = fetch(port);
        fixture.join().unwrap();
        assert_eq!(
            result,
            Some(Sensors {
                temp: None,
                power: Some(46.7)
            })
        );
    }
    #[test]
    fn prefers_package_and_ignores_gpu() {
        let data = r#"{"Children":[{"SensorId":"/amdcpu/0/temperature/1","Value":"46,5 °C","Text":"Core (Tctl/Tdie)"},
        {"SensorId":"/amdcpu/0/power/0","Value":"58.1 W","Text":"CPU Package"},
        {"SensorId":"/gpu-nvidia/0/power/0","Value":"99 W","Text":"CPU Package"},
        {"SensorId":"/amdcpu/0/temperature/2","Value":"95 °C","Text":"Core Max"}]}"#;
        assert_eq!(
            parse(data),
            Some(Sensors {
                temp: Some(46.5),
                power: Some(58.1)
            })
        );
    }
    #[test]
    fn matches_only_primary_cpu_prefixes_without_skipping_descendants() {
        let data = r#"{"SensorId":"/IntelCPU/1/temperature/0","Text":"CPU Package","Value":"95,1 °C","Children":[
        {"SensorId":"/AMDCPU/0/Temperature/1","Text":"Core Max","Value":"42,5 °C"},
        {"SensorId":"/Cpu/0/POWER/3","Text":"CPU Package","Value":"55.5 W"},
        {"SensorId":"/cpu/00/temperature/0","Text":"CPU Package","Value":"88,5 °C"},
        {"SensorId":"/gpu/😀","Text":"CPU Package","Value":"90 W"}]}"#;
        assert_eq!(
            parse(data),
            Some(Sensors {
                temp: Some(42.5),
                power: Some(55.5)
            })
        );
    }
    #[test]
    fn converts_fahrenheit() {
        let data =
            r#"{"SensorId":"/intelcpu/0/temperature/2","Value":"104 °F","Text":"CPU Package"}"#;
        assert_eq!(parse(data).unwrap().temp, Some(40.));
    }
    #[test]
    fn bad_data_is_missing() {
        assert_eq!(parse("{"), None);
        assert_eq!(
            parse(r#"{"Text":"CPU Package","Value":"-"}"#),
            Some(Sensors::default())
        );
    }
}
