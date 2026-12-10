use super::*;
use crate::core::jellyfin::client::Server as Jellyfin;
use crate::core::subsonic::client::{Auth, Server as Subsonic};

#[test]
fn stored_credentials_round_trip() {
    let j = Backend::Jellyfin(Jellyfin { base: "http://nas:8096".into(), token: "tok".into(), user_id: "u1".into(), api_key: false, flavor: Default::default(), proxy: Default::default() });
    let back = Backend::restore(Kind::Jellyfin, "http://nas:8096".into(), "david".into(), j.stored()).unwrap();
    assert!(matches!(back, Backend::Jellyfin(ref x) if x.token == "tok" && x.user_id == "u1" && !x.api_key));
    let s = Backend::Subsonic(Subsonic { base: "http://nas:4533".into(), auth: Auth::ApiKey("k".into()), proxy: Default::default() });
    assert!(matches!(Backend::restore(Kind::Subsonic, "x".into(), "d".into(), s.stored()).unwrap(), Backend::Subsonic(ref x) if x.auth == Auth::ApiKey("k".into())));
    assert!(Backend::restore(Kind::Jellyfin, "x".into(), "d".into(), Stored::default()).is_err());
    assert_eq!(Kind::parse("JellyFin"), Kind::Jellyfin);
    assert_eq!(Kind::parse("navidrome"), Kind::Subsonic);
    // Emby : enregistré sous sa propre sorte, rouvert avec son en-tête.
    let e = Backend::restore(Kind::Emby, "http://nas:8096".into(), "david".into(), j.stored()).unwrap();
    assert!(matches!(e, Backend::Jellyfin(ref x) if x.flavor == crate::core::jellyfin::client::Flavor::Emby));
    assert_eq!(e.kind(), Kind::Emby);
    assert_eq!(Kind::parse(Kind::Emby.as_str()), Kind::Emby);
    assert_eq!((source_of("remote://12/al/s"), source_of(r"C:\Musique\a.flac"), source_of("remote://x/a")), (12, 0, 0));
    assert!(matches!(Backend::restore(Kind::Dlna, "http://nas:8200/rootDesc.xml".into(), String::new(), Stored::default()).unwrap(), Backend::Dlna(_)));
}

#[tokio::test]
async fn subsonic_stream_urls() {
    let s = Backend::Subsonic(Subsonic { base: "http://nas:4533".into(), auth: Auth::ApiKey("k".into()), proxy: Default::default() });
    let raw = s.stream_url("s1", None).await.unwrap().to_string();
    assert!(raw.contains("/rest/stream?") && raw.contains("format=raw") && raw.contains("id=s1"));
    let mp3 = s.stream_url("s1", Some(("mp3", 192))).await.unwrap().to_string();
    assert!(mp3.contains("format=mp3") && mp3.contains("maxBitRate=192"));
}

mod private_headers {
    use super::super::proxy::{hop_allowed, is_local, validate, HeaderEntry, ProxyHeaders};
    use super::super::*;
    use crate::helper::error::app_error::ErrorCode;
    use std::sync::{Arc, Mutex};

    const SECRET: &str = "s3cr3t-value-42";

    fn h(name: &str, value: &str) -> HeaderEntry {
        HeaderEntry::new(name, value)
    }

    fn url(u: &str) -> reqwest::Url {
        reqwest::Url::parse(u).unwrap()
    }

    #[test]
    fn names_and_values_are_checked() {
        let ok = [h("CF-Access-Client-Id", "abc.access"), h("X-Token", " tok en ")];
        assert_eq!(validate(&ok, Kind::Subsonic).unwrap().len(), 2);
        for (bad, code) in [
            (h("X Token", "v"), ErrorCode::ProxyHeaderName),
            (h("X:Token", "v"), ErrorCode::ProxyHeaderName),
            (h("", "v"), ErrorCode::ProxyHeaderName),
            (h("Été", "v"), ErrorCode::ProxyHeaderName),
            (h("X-Token", ""), ErrorCode::ProxyHeaderValue),
            (HeaderEntry { name: "X-Token".into(), value: "a\r\nHost: evil".into() }, ErrorCode::ProxyHeaderValue),
            (h("X-Token", "café"), ErrorCode::ProxyHeaderValue),
            (h("X-Token", &"a".repeat(5000)), ErrorCode::ProxyHeaderValue),
            (h("Host", "evil"), ErrorCode::ProxyHeaderReserved),
            (h("content-length", "1"), ErrorCode::ProxyHeaderReserved),
            (h("X-RustMusic-Device", "x"), ErrorCode::ProxyHeaderReserved),
            (h("X-Emby-Token", "x"), ErrorCode::ProxyHeaderReserved),
            (h("X-Profil-Id", "1"), ErrorCode::ProxyHeaderReserved),
        ] {
            assert_eq!(validate(&[bad.clone()], Kind::Subsonic).unwrap_err(), (0, code), "{bad:?}");
        }
        assert_eq!(validate(&[h("X-A", "1"), h("x-a", "2")], Kind::Subsonic).unwrap_err(), (1, ErrorCode::ProxyHeaderDuplicate));
        let many: Vec<_> = (0..17).map(|i| h(&format!("X-{i}"), "v")).collect();
        assert_eq!(validate(&many, Kind::Subsonic).unwrap_err().1, ErrorCode::ProxyHeadersTooMany);
        assert!(validate(&[h("X-A", "1")], Kind::Dlna).is_err());
    }

    #[test]
    fn authorization_is_free_only_where_the_server_does_not_use_it() {
        let basic = [HeaderEntry::basic("user", "pass")];
        assert_eq!(basic[0].value, "Basic dXNlcjpwYXNz");
        assert!(validate(&basic, Kind::Subsonic).is_ok());
        assert!(validate(&basic, Kind::Emby).is_ok());
        assert_eq!(validate(&basic, Kind::Jellyfin).unwrap_err().1, ErrorCode::ProxyHeaderReserved);
        assert_eq!(validate(&basic, Kind::RustMusic).unwrap_err().1, ErrorCode::ProxyHeaderReserved);
    }

    #[test]
    fn plain_http_only_on_the_local_network() {
        for local in ["http://192.168.1.20:4533", "http://10.0.0.2", "http://172.20.1.1", "http://127.0.0.1:3000", "http://nas:4533", "http://nas.local", "http://music.lan", "http://box.home.arpa", "http://100.101.2.3", "http://[fd00::1]:4533", "http://[::1]"] {
            assert!(is_local(&url(local)), "{local}");
            assert!(ProxyHeaders::new(local, &[h("X-A", "1")], Kind::Subsonic).is_ok(), "{local}");
        }
        for public in ["http://music.example.com", "http://8.8.8.8", "http://172.32.0.1", "http://[2001:db8::1]"] {
            assert!(!is_local(&url(public)), "{public}");
            assert_eq!(ProxyHeaders::new(public, &[h("X-A", "1")], Kind::Subsonic).unwrap_err(), ErrorCode::ProxyHeadersNeedHttps, "{public}");
        }
        assert!(ProxyHeaders::new("https://music.example.com", &[h("X-A", "1")], Kind::Subsonic).is_ok());
        assert_eq!(ProxyHeaders::new("ftp://nas", &[h("X-A", "1")], Kind::Subsonic).unwrap_err(), ErrorCode::BadUrl);
        // Sans en-tête, aucune règle : rien ne change pour les serveurs existants.
        assert!(ProxyHeaders::new("http://music.example.com", &[], Kind::Subsonic).unwrap().is_empty());
    }

    #[test]
    fn headers_reach_the_server_origin_only() {
        let p = ProxyHeaders::new("https://music.example.com/sub", &[h("X-Token", SECRET)], Kind::Subsonic).unwrap();
        let sent = |u: &str| p.get(u).build().unwrap().headers().get("x-token").map(|v| v.to_str().unwrap().to_string());
        assert_eq!(sent("https://music.example.com/rest/ping").as_deref(), Some(SECRET));
        assert_eq!(sent("https://MUSIC.example.com:443/x").as_deref(), Some(SECRET));
        for other in ["https://evil.example.com/rest", "http://music.example.com/rest", "https://music.example.com:8443/rest", "https://music.example.com.evil.io/"] {
            assert_eq!(sent(other), None, "{other}");
        }
        assert!(p.get("https://music.example.com/").build().unwrap().headers().get("x-token").unwrap().is_sensitive());
    }

    #[test]
    fn redirects_keep_the_origin() {
        let a = "https://nas.example.com/rest/stream";
        assert!(hop_allowed(&url(a), &url("https://nas.example.com/other"), 1));
        assert!(!hop_allowed(&url(a), &url("https://cdn.example.com/f"), 1));
        assert!(!hop_allowed(&url(a), &url("http://nas.example.com/rest"), 1));
        assert!(!hop_allowed(&url(a), &url("https://nas.example.com:444/"), 1));
        assert!(!hop_allowed(&url(a), &url("https://nas.example.com/x"), 11));
    }

    #[test]
    fn secrets_never_show_in_debug() {
        let entries = [h("X-Token", SECRET), HeaderEntry::basic("david", SECRET)];
        let p = ProxyHeaders::new("https://nas.example.com", &entries, Kind::Subsonic).unwrap();
        let shown = format!("{p:?} {entries:?} {:?}", p.get("https://nas.example.com/").build().unwrap());
        assert!(!shown.contains(SECRET) && !shown.contains(&entries[1].value), "{shown}");
        assert!(shown.contains("X-Token"));
        let draft = crate::models::servers::HeaderDraft { name: "X-Token".into(), value: SECRET.into(), basic: false, user: String::new() };
        assert!(!format!("{draft:?}").contains(SECRET));
    }

    #[test]
    fn stored_headers_come_back_and_are_rechecked() {
        use crate::core::subsonic::client::{Auth, Server as Subsonic};
        let entries = vec![h("CF-Access-Client-Id", "id.access"), h("CF-Access-Client-Secret", SECRET)];
        let proxy = ProxyHeaders::new("https://nas.example.com", &entries, Kind::Subsonic).unwrap();
        let s = Backend::Subsonic(Subsonic { base: "https://nas.example.com".into(), auth: Auth::ApiKey("k".into()), proxy });
        let stored = s.stored();
        assert_eq!(stored.headers, entries);
        let back = Backend::restore(Kind::Subsonic, "https://nas.example.com".into(), "d".into(), stored).unwrap();
        assert_eq!(back.proxy().unwrap().entries(), entries);
        // Réglage devenu invalide (adresse passée en HTTP public) : refusé plutôt qu'envoyé.
        let stored = Stored { api_key: Some("k".into()), headers: entries.clone(), ..Default::default() };
        assert!(Backend::restore(Kind::Subsonic, "http://nas.example.com".into(), "d".into(), stored).is_err());
    }

    /// Petit serveur HTTP local : note chaque requête (chemin et en-tête privé), répond selon le chemin.
    async fn spawn(log: Arc<Mutex<Vec<String>>>, redirect_to: Option<String>) -> u16 {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let (log, redirect_to) = (log.clone(), redirect_to.clone());
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
                    let token = req.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("x-token: ").map(|_| l[9..].trim().to_string()));
                    log.lock().unwrap().push(format!("{path} {}", token.unwrap_or_default()));
                    let resp = match (&redirect_to, path.as_str()) {
                        (Some(to), "/away") => format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
                        (_, "/hop") => "HTTP/1.1 302 Found\r\nLocation: /ok\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(),
                        _ => "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok".to_string(),
                    };
                    let _ = sock.write_all(resp.as_bytes()).await;
                });
            }
        });
        port
    }

    #[tokio::test]
    async fn a_redirect_elsewhere_never_carries_the_headers() {
        let other_log = Arc::new(Mutex::new(Vec::new()));
        let other = spawn(other_log.clone(), None).await;
        let log = Arc::new(Mutex::new(Vec::new()));
        let port = spawn(log.clone(), Some(format!("http://127.0.0.1:{other}/stolen"))).await;
        let base = format!("http://127.0.0.1:{port}");
        let p = ProxyHeaders::new(&base, &[h("X-Token", SECRET)], Kind::Subsonic).unwrap();

        // Même adresse : la redirection est suivie, l'en-tête garde sa place.
        let r = p.get(&format!("{base}/hop")).send().await.unwrap();
        assert_eq!(r.text().await.unwrap(), "ok");
        assert_eq!(*log.lock().unwrap(), vec![format!("/hop {SECRET}"), format!("/ok {SECRET}")]);

        // Autre port : refusée, l'autre serveur ne reçoit rien.
        let err = p.get(&format!("{base}/away")).send().await.unwrap_err();
        assert!(err.is_redirect(), "{err}");
        assert_eq!(super::super::proxy::send_error(&err), ErrorCode::ProxyRedirectRefused.legacy());
        assert!(other_log.lock().unwrap().is_empty());
    }
}
