//! Les serveurs RustMusic du réseau local, trouvés en mDNS (`_rustmusic._tcp.local`).
//!
//! Une question « legacy » (port source ≠ 5353, RFC 6762 §6.7) part sur chaque carte réseau ;
//! le serveur répond à nous seuls, en unicast, avec PTR, SRV, TXT (`id`, `name`, `api`) et A.
//! Rien à ouvrir dans le pare-feu, et le service mDNS du système n'est pas dérangé.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;

const SERVICE: &str = "_rustmusic._tcp.local";
const MDNS: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::new(224, 0, 0, 251), 5353);
const TYPE_A: u16 = 1;
const TYPE_PTR: u16 = 12;
const TYPE_TXT: u16 = 16;
const TYPE_SRV: u16 = 33;

/// Un serveur trouvé.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// Identifiant stable du serveur (le même que `GET /api/server`).
    pub id: String,
    pub name: String,
    /// `http://ip:port`.
    pub url: String,
}

/// La question : PTR de `_rustmusic._tcp.local`, réponse en unicast demandée.
fn query() -> Vec<u8> {
    let mut p = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in SERVICE.split('.') {
        p.push(label.len() as u8);
        p.extend_from_slice(label.as_bytes());
    }
    p.push(0);
    p.extend_from_slice(&TYPE_PTR.to_be_bytes());
    p.extend_from_slice(&0x8001u16.to_be_bytes());
    p
}

/// Un nom DNS, pointeurs de compression suivis (boucles refusées) ; rend (nom, position après).
fn read_name(p: &[u8], mut pos: usize) -> Option<(String, usize)> {
    let mut labels = Vec::new();
    let mut end = None;
    for _ in 0..64 {
        let len = *p.get(pos)? as usize;
        if len == 0 {
            return Some((labels.join("."), end.unwrap_or(pos + 1)));
        }
        if len & 0xC0 == 0xC0 {
            let target = ((len & 0x3F) << 8) | *p.get(pos + 1)? as usize;
            end.get_or_insert(pos + 2);
            pos = target;
            continue;
        }
        labels.push(String::from_utf8_lossy(p.get(pos + 1..pos + 1 + len)?).into_owned());
        pos += 1 + len;
    }
    None
}

#[derive(Default)]
struct Records {
    instances: Vec<String>,
    srv: HashMap<String, (u16, String)>,
    txt: HashMap<String, HashMap<String, String>>,
    a: HashMap<String, Ipv4Addr>,
}

/// Lit les enregistrements d'une réponse.
fn parse(p: &[u8], out: &mut Records) -> Option<()> {
    if p.len() < 12 || p[2] & 0x80 == 0 {
        return None;
    }
    let count = |i: usize| u16::from_be_bytes([p[i], p[i + 1]]) as usize;
    let (qd, records) = (count(4), count(6) + count(8) + count(10));
    let mut pos = 12;
    for _ in 0..qd {
        pos = read_name(p, pos)?.1 + 4;
    }
    for _ in 0..records {
        let (name, after) = read_name(p, pos)?;
        let header = p.get(after..after + 10)?;
        let rtype = u16::from_be_bytes([header[0], header[1]]);
        let len = u16::from_be_bytes([header[8], header[9]]) as usize;
        let data = after + 10;
        let rdata = p.get(data..data + len)?;
        let key = name.to_ascii_lowercase();
        match rtype {
            TYPE_PTR if key == SERVICE => {
                let (instance, _) = read_name(p, data)?;
                out.instances.push(instance.to_ascii_lowercase());
            }
            TYPE_SRV if rdata.len() > 6 => {
                let port = u16::from_be_bytes([rdata[4], rdata[5]]);
                let (target, _) = read_name(p, data + 6)?;
                out.srv.insert(key, (port, target.to_ascii_lowercase()));
            }
            TYPE_TXT => {
                let mut entries = HashMap::new();
                let mut i = 0;
                while i < rdata.len() {
                    let n = rdata[i] as usize;
                    let entry = String::from_utf8_lossy(rdata.get(i + 1..i + 1 + n).unwrap_or_default()).into_owned();
                    if let Some((k, v)) = entry.split_once('=') {
                        entries.insert(k.to_ascii_lowercase(), v.to_string());
                    }
                    i += 1 + n;
                }
                out.txt.insert(key, entries);
            }
            TYPE_A if rdata.len() == 4 => {
                out.a.insert(key, Ipv4Addr::new(rdata[0], rdata[1], rdata[2], rdata[3]));
            }
            _ => {}
        }
        pos = data + len;
    }
    Some(())
}

/// Les serveurs décrits par les réponses ; `from` : l'adresse de qui a répondu, à défaut d'A.
fn servers(records: &Records, from: &HashMap<String, Ipv4Addr>) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    for instance in &records.instances {
        let Some((port, host)) = records.srv.get(instance) else { continue };
        let Some(ip) = records.a.get(host).or_else(|| from.get(instance)) else { continue };
        let txt = records.txt.get(instance);
        let id = txt.and_then(|t| t.get("id")).cloned().unwrap_or_else(|| instance.clone());
        if out.iter().any(|f| f.id == id) {
            continue;
        }
        let name = txt.and_then(|t| t.get("name")).cloned().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| ip.to_string());
        out.push(Found { id, name, url: format!("http://{ip}:{port}") });
    }
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

/// Cherche pendant `wait` les serveurs RustMusic du réseau local.
pub async fn discover(wait: Duration) -> Vec<Found> {
    let packet = query();
    let mut tasks = Vec::new();
    let deadline = tokio::time::Instant::now() + wait;
    for ip in crate::core::network_player::interfaces::local_ipv4s() {
        let Ok(socket) = crate::core::network_player::discovery::open_socket(ip) else { continue };
        let packet = packet.clone();
        tasks.push(tokio::spawn(async move {
            // Deux envois : l'UDP multicast se perd volontiers.
            for _ in 0..2 {
                let _ = socket.send_to(&packet, MDNS).await;
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
            let mut replies: Vec<(Vec<u8>, SocketAddr)> = Vec::new();
            let mut buf = vec![0u8; 9000];
            while let Ok(Ok((n, from))) = tokio::time::timeout_at(deadline, socket.recv_from(&mut buf)).await {
                replies.push((buf[..n].to_vec(), from));
            }
            replies
        }));
    }
    let mut records = Records::default();
    let mut from: HashMap<String, Ipv4Addr> = HashMap::new();
    for task in tasks {
        for (packet, addr) in task.await.unwrap_or_default() {
            let before = records.instances.len();
            if parse(&packet, &mut records).is_some() {
                if let SocketAddr::V4(v4) = addr {
                    for instance in &records.instances[before..] {
                        from.entry(instance.clone()).or_insert(*v4.ip());
                    }
                }
            }
        }
    }
    servers(&records, &from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(out: &mut Vec<u8>, n: &str) {
        for l in n.split('.') {
            out.push(l.len() as u8);
            out.extend_from_slice(l.as_bytes());
        }
        out.push(0);
    }

    fn record(out: &mut Vec<u8>, owner: &str, rtype: u16, rdata: &[u8]) {
        name(out, owner);
        out.extend_from_slice(&rtype.to_be_bytes());
        out.extend_from_slice(&[0, 1, 0, 0, 0, 120]);
        out.extend_from_slice(&(rdata.len() as u16).to_be_bytes());
        out.extend_from_slice(rdata);
    }

    /// Une réponse comme celle du serveur (PTR, puis SRV, TXT et A en sus).
    fn reply() -> Vec<u8> {
        let instance = "RustMusic-1a2b3c4d._rustmusic._tcp.local";
        let mut p = vec![0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 3];
        let mut ptr = Vec::new();
        name(&mut ptr, instance);
        record(&mut p, SERVICE, TYPE_PTR, &ptr);
        let mut srv = vec![0, 0, 0, 0, 0x0B, 0xB8];
        name(&mut srv, "rustmusic-1a2b3c4d.local");
        record(&mut p, instance, TYPE_SRV, &srv);
        let mut txt = Vec::new();
        for e in ["id=1a2b3c4d-0000", "name=Salon", "api=1"] {
            txt.push(e.len() as u8);
            txt.extend_from_slice(e.as_bytes());
        }
        record(&mut p, instance, TYPE_TXT, &txt);
        record(&mut p, "rustmusic-1a2b3c4d.local", TYPE_A, &[192, 168, 1, 20]);
        p
    }

    #[test]
    fn a_server_reply_gives_its_name_and_address() {
        let mut r = Records::default();
        parse(&reply(), &mut r).unwrap();
        let found = servers(&r, &HashMap::new());
        assert_eq!(found, vec![Found { id: "1a2b3c4d-0000".into(), name: "Salon".into(), url: "http://192.168.1.20:3000".into() }]);
    }

    #[test]
    fn questions_and_broken_packets_are_ignored() {
        let mut r = Records::default();
        assert!(parse(&query(), &mut r).is_none());
        assert!(parse(&reply()[..30], &mut r).is_none() || r.instances.is_empty());
        // Pointeur qui boucle sur lui-même.
        assert!(read_name(&[0xC0, 0x00], 0).is_none());
    }
}
