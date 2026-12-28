//! Un faux lecteur UPnP sur la machine elle-même : il note les commandes reçues, va chercher les
//! morceaux comme un vrai, et refuse ou échoue à la demande. Rien ne part sur le réseau.

use std::future::Future;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;

use crate::core::network_player::discovery::Renderer;
use crate::helper::xml;

/// Un runtime pour tous les essais (le serveur de diffusion vit sur le sien), un essai à la fois
/// (la session est unique).
pub fn block_on<F: Future>(test: F) -> F::Output {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    RUNTIME.get_or_init(|| tokio::runtime::Runtime::new().unwrap()).block_on(test)
}

/// Comment il échoue sur un morceau accepté.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Failure {
    /// `SetAVTransportURI` refusé avec ce code UPnP.
    Refuses(u16),
    /// `Play` refusé avec ce code UPnP.
    RefusesPlay(u16),
    /// Accepté, jamais parti.
    NeverStarts,
    /// Accepté, jamais parti, et il le dit (`ERROR_OCCURRED`).
    ReportsError,
    /// Annonce la lecture, puis s'arrête sans avancer.
    StopsAtOnce,
    /// Annonce la lecture, puis passe seul à la suite sans avoir avancé.
    SkipsToNext,
}

#[derive(Default)]
pub struct Behaviour {
    /// Réponse à `GetProtocolInfo` ; `None` : le service n'existe pas.
    pub sinks: Option<&'static str>,
    /// Types MIME qui échouent, et comment.
    pub fails: Vec<(&'static str, Failure)>,
    /// Durée jouée avant la fin naturelle.
    pub plays: Duration,
}

/// Ce que le lecteur a reçu en allant chercher un morceau.
#[derive(Clone)]
pub struct Fetched {
    pub mime: String,
    pub status: u16,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

#[derive(Clone, Default)]
struct Track {
    uri: String,
    mime: String,
}

#[derive(Default)]
struct Inner {
    behaviour: Behaviour,
    /// « Action corps », dans l'ordre ; les questions répétées (état, position) n'y sont pas.
    calls: Vec<(String, String)>,
    current: Track,
    next: Track,
    started: Option<Instant>,
    paused: bool,
    fetched: Vec<Fetched>,
    /// Position rendue au-delà du temps écoulé, après un saut.
    offset: f64,
}

#[derive(Clone)]
pub struct FakeRenderer {
    inner: Arc<Mutex<Inner>>,
    port: u16,
}

impl FakeRenderer {
    pub async fn start(behaviour: Behaviour) -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let inner = Arc::new(Mutex::new(Inner { behaviour, ..Inner::default() }));
        let app = Router::new().route("/upnp", post(command)).with_state(inner.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self { inner, port }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap()
    }

    /// Sa fiche, comme si la recherche l'avait trouvé.
    pub fn renderer(&self) -> Renderer {
        let url = format!("http://127.0.0.1:{}/upnp", self.port);
        Renderer {
            id: format!("uuid:essai-{}", self.port),
            name: "Ampli d'essai".into(),
            manufacturer: "Essai".into(),
            model: "Essai".into(),
            icon_url: None,
            ip: Ipv4Addr::LOCALHOST,
            location: String::new(),
            av_transport: url.clone(),
            rendering_control: None,
            connection_manager: self.lock().behaviour.sinks.map(|_| url),
            group_topology: None,
        }
    }

    pub fn calls(&self) -> Vec<(String, String)> {
        self.lock().calls.clone()
    }

    /// Combien de fois cette action a été demandée.
    pub fn count(&self, action: &str) -> usize {
        self.lock().calls.iter().filter(|(a, _)| a == action).count()
    }

    /// Types MIME des morceaux chargés, dans l'ordre.
    pub fn loaded_mimes(&self) -> Vec<String> {
        self.lock().calls.iter().filter(|(a, _)| a == "SetAVTransportURI").map(|(_, body)| mime_of(body, "CurrentURIMetaData")).collect()
    }

    /// Le dernier morceau que le lecteur est allé chercher, une fois arrivé.
    pub async fn last_fetched(&self, count: usize) -> Fetched {
        for _ in 0..1200 {
            if let Some(f) = Some(self.lock()).filter(|s| s.fetched.len() >= count).and_then(|s| s.fetched.last().cloned()) {
                return f;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("le lecteur n'a pas reçu {count} morceau(x)");
    }
}

/// Le type annoncé dans les métadonnées DIDL d'une commande.
fn mime_of(body: &str, field: &str) -> String {
    let didl = xml::text(body, field).unwrap_or_default();
    didl.split("protocolInfo=\"").nth(1).and_then(|p| p.split(':').nth(2)).unwrap_or_default().to_string()
}

fn reply(action: &str, content: &str) -> Response {
    format!("<s:Envelope><s:Body><u:{action}Response>{content}</u:{action}Response></s:Body></s:Envelope>").into_response()
}

fn fault(code: u16) -> Response {
    let body = format!("<s:Fault><detail><UPnPError><errorCode>{code}</errorCode><errorDescription>essai</errorDescription></UPnPError></detail></s:Fault>");
    (StatusCode::INTERNAL_SERVER_ERROR, body).into_response()
}

async fn command(State(inner): State<Arc<Mutex<Inner>>>, headers: HeaderMap, body: String) -> Response {
    let action = headers["soapaction"].to_str().unwrap().trim_matches('"').split('#').nth(1).unwrap().to_string();
    let mut fetch = None;
    let response = {
        let mut s = inner.lock().unwrap();
        if !matches!(action.as_str(), "GetTransportInfo" | "GetPositionInfo") {
            s.calls.push((action.clone(), body.clone()));
        }
        let failure = |s: &Inner, mime: &str| s.behaviour.fails.iter().find(|(m, _)| *m == mime).map(|(_, f)| *f);
        match action.as_str() {
            "GetProtocolInfo" => reply(&action, &format!("<Source></Source><Sink>{}</Sink>", s.behaviour.sinks.unwrap_or(""))),
            "SetAVTransportURI" => {
                let track = Track { uri: xml::text(&body, "CurrentURI").unwrap_or_default(), mime: mime_of(&body, "CurrentURIMetaData") };
                match failure(&s, &track.mime) {
                    Some(Failure::Refuses(code)) => fault(code),
                    _ => {
                        (s.current, s.next, s.started, s.offset) = (track, Track::default(), None, 0.0);
                        reply(&action, "")
                    }
                }
            }
            "SetNextAVTransportURI" => {
                s.next = Track { uri: xml::text(&body, "NextURI").unwrap_or_default(), mime: mime_of(&body, "NextURIMetaData") };
                reply(&action, "")
            }
            "Play" => match failure(&s, &s.current.mime) {
                Some(Failure::RefusesPlay(code)) => fault(code),
                _ => {
                    (s.started, s.paused) = (Some(Instant::now()), false);
                    fetch = Some(s.current.clone());
                    reply(&action, "")
                }
            },
            "Stop" => {
                s.started = None;
                reply(&action, "")
            }
            "Pause" => {
                s.paused = true;
                reply(&action, "")
            }
            "Seek" => {
                s.offset = xml::text(&body, "Target").and_then(|t| crate::core::network_player::control::parse_time(&t)).unwrap_or(0.0);
                reply(&action, "")
            }
            "GetTransportInfo" | "GetPositionInfo" => {
                let failing = failure(&s, &s.current.mime);
                let elapsed = s.started.map(|t| t.elapsed()).unwrap_or_default();
                // Fin du morceau, ou échec : la suite préparée part seule, si elle existe.
                let over = if failing == Some(Failure::SkipsToNext) { Duration::from_millis(1200) } else { s.behaviour.plays };
                if s.started.is_some() && elapsed >= over && !s.next.uri.is_empty() {
                    (s.current, s.next, s.started, s.offset) = (std::mem::take(&mut s.next), Track::default(), Some(Instant::now()), 0.0);
                    fetch = Some(s.current.clone());
                }
                let elapsed = s.started.map(|t| t.elapsed()).unwrap_or_default();
                let stopped = match failure(&s, &s.current.mime) {
                    _ if s.started.is_none() => true,
                    Some(Failure::NeverStarts | Failure::ReportsError) => true,
                    Some(Failure::StopsAtOnce) => elapsed > Duration::from_millis(1200),
                    _ => elapsed >= s.behaviour.plays,
                };
                if action == "GetTransportInfo" {
                    let state = if s.paused { "PAUSED_PLAYBACK" } else if stopped { "STOPPED" } else { "PLAYING" };
                    let status = if failing == Some(Failure::ReportsError) { "ERROR_OCCURRED" } else { "OK" };
                    reply(&action, &format!("<CurrentTransportState>{state}</CurrentTransportState><CurrentTransportStatus>{status}</CurrentTransportStatus>"))
                } else {
                    let advances = failing.is_none() && !stopped;
                    let at = if advances { elapsed.as_secs_f64() + s.offset } else { 0.0 };
                    let time = format!("0:{:02}:{:06.3}", at as u64 / 60, at % 60.0);
                    reply(&action, &format!("<Track>1</Track><TrackURI>{}</TrackURI><RelTime>{time}</RelTime>", xml::escape(&s.current.uri)))
                }
            }
            _ => reply(&action, ""),
        }
    };
    if let Some(track) = fetch {
        tokio::spawn(async move {
            let Ok(r) = reqwest::get(&track.uri).await else { return };
            let (status, headers) = (r.status().as_u16(), r.headers().clone());
            let body = r.bytes().await.map(|b| b.to_vec()).unwrap_or_default();
            inner.lock().unwrap().fetched.push(Fetched { mime: track.mime, status, headers, body });
        });
    }
    response
}
