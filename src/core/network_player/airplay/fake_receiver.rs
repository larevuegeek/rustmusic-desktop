//! Faux appareil AirPlay 2 des essais, sur 127.0.0.1 : il demande une association et refuse
//! tout code. Aucun vrai appareil n'est contacté.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use karbon_audio::output::airplay::{Airplay2Device, AirplayCredentials, AirplayDevice, AirplayDisplay, AirplayEncryption, AirplayEndpoint};

/// Clés et association en cours sont communes à tout le programme : leurs essais passent un par un.
pub fn alone() -> MutexGuard<'static, ()> {
    static ALONE: Mutex<()> = Mutex::new(());
    ALONE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct FakeReceiver {
    port: u16,
    seen: Arc<Mutex<Vec<String>>>,
}

impl FakeReceiver {
    pub fn start() -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let paths = Arc::clone(&seen);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let paths = Arc::clone(&paths);
                std::thread::spawn(move || serve(stream, &paths));
            }
        });
        Self { port, seen }
    }

    /// L'appareil tel que la recherche le donnerait ; `flags` : ses réglages annoncés.
    pub fn device(&self, flags: u64) -> Airplay2Device {
        let mut device = Airplay2Device::at("Bureau", Ipv4Addr::LOCALHOST, self.port);
        device.flags = flags;
        device
    }

    /// Requêtes reçues pour `path`.
    pub fn count(&self, path: &str) -> usize {
        self.seen.lock().unwrap().iter().filter(|seen| *seen == path).count()
    }
}

fn serve(stream: TcpStream, seen: &Mutex<Vec<String>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let mut writer = stream;
    loop {
        let (mut path, mut length, mut kind, mut sequence) = (String::new(), 0, String::new(), String::new());
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let line = line.trim_end();
            if path.is_empty() {
                path = line.split(' ').nth(1).unwrap_or_default().to_string();
            } else if line.is_empty() {
                break;
            } else if let Some((key, value)) = line.split_once(": ") {
                match key {
                    "Content-Length" => length = value.parse().unwrap_or(0),
                    "X-Apple-HKP" => kind = value.to_string(),
                    "CSeq" => sequence = value.to_string(),
                    _ => {}
                }
            }
        }
        let mut body = vec![0; length];
        if reader.read_exact(&mut body).is_err() {
            return;
        }
        seen.lock().unwrap().push(path.clone());
        let (status, answer) = answer(&path, &kind, &body);
        let head = format!("RTSP/1.0 {status}\r\nCSeq: {sequence}\r\nContent-Length: {}\r\n\r\n", answer.len());
        if writer.write_all(&[head.as_bytes(), &answer].concat()).is_err() {
            return;
        }
    }
}

fn answer(path: &str, kind: &str, body: &[u8]) -> (&'static str, Vec<u8>) {
    match path {
        "/pair-pin-start" => ("200 OK", Vec::new()),
        // Association sans code : « Connection Authorization Required ».
        "/pair-setup" if kind == "4" => ("470 Connection Authorization Required", Vec::new()),
        // Champs TLV : état 2, sel, clé publique ; puis erreur 2, code faux.
        "/pair-setup" if body.windows(3).any(|field| field == [6, 1, 1]) => {
            let mut fields = vec![6, 1, 2, 2, 16];
            fields.extend([9; 16]);
            for size in [255, 129] {
                fields.extend([3, size]);
                fields.extend(std::iter::repeat_n(5, usize::from(size)));
            }
            ("200 OK", fields)
        }
        "/pair-setup" => ("200 OK", vec![6, 1, 4, 7, 1, 2]),
        _ => ("404 Not Found", Vec::new()),
    }
}

/// Un appareil des deux générations (`airplay1`) ou d'AirPlay 2 seul.
pub fn endpoint(id: &str, device: Airplay2Device, airplay1: bool) -> AirplayEndpoint {
    let first = AirplayDevice {
        id: id.into(),
        name: device.name.clone(),
        model: "AppleTV14,1".into(),
        ip: device.ip,
        port: device.port,
        encryption: AirplayEncryption::None,
        display: AirplayDisplay::default(),
    };
    let mut endpoint = AirplayEndpoint::from(device);
    endpoint.id = id.into();
    endpoint.model = first.model.clone();
    endpoint.airplay1 = airplay1.then_some(first);
    endpoint
}

/// Clés inventées, bien formées.
pub fn credentials() -> AirplayCredentials {
    let key = "ab".repeat(32);
    AirplayCredentials::import(&format!("airplay2-1:5345:{key}:4445:{key}")).unwrap()
}
