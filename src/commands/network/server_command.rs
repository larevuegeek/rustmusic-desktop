//! Commandes des serveurs distants (OpenSubsonic, Jellyfin, DLNA, RustMusic Server) : connexion,
//! bibliothèques, activation.

use serde::Serialize;
use crate::app::{AppHandle, State};

use crate::core::remote::{Backend, Kind, MusicFolder, ServerInfo};
use crate::core::rustmusic::client::{self as rustmusic, Connected, Credentials, Profil};
use crate::entity::library::library::LibraryCreate;
use crate::entity::server::server::ServerEntry;
use crate::service::library::library_service::IMPORT;
use crate::entity::server::server::OfflineItem;
use crate::service::external_server::offline_service;
use crate::service::external_server::sync_service;
use crate::repository::library::library_repository::LibraryRepository;
use crate::repository::server::server_repository::ServerRepository;
use crate::app::platform::app_state::AppState;

fn db(e: sqlx::Error) -> String {
    e.to_string()
}

/// La sorte demandée par l'interface (`subsonic` par défaut).
fn kind_of(kind: Option<&str>) -> Kind {
    Kind::parse(kind.unwrap_or("subsonic"))
}

/// Le serveur enregistré, prêt à être interrogé.
pub(crate) async fn saved_server(state: &AppState, server_id: i64) -> Result<Backend, String> {
    ServerRepository::server(&state.pool, server_id).await
}

/// Synchronise des bibliothèques distantes l'une après l'autre, en fond (un import à la fois).
pub(crate) fn sync_in_background(app: AppHandle, pool: sqlx::SqlitePool, library_ids: Vec<i64>) {
    crate::app::platform::runtime::spawn(async move {
        // Un import ou une synchro en cours : on attend la fin, sinon ces bibliothèques
        // restaient vides jusqu'à la synchro suivante.
        let token = loop {
            if let Some(token) = IMPORT.start() {
                break token;
            }
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        };
        for id in library_ids {
            if token.is_cancelled() {
                break;
            }
            if let Err(e) = sync_service::sync_library(app.clone(), &pool, id, &token).await {
                log::warn!("☁️  Synchronisation de la bibliothèque {id} : {e}");
            }
        }
    });
}

/// Période du rafraîchissement de fond ; le premier passe peu après le lancement.
const REFRESH_EVERY: std::time::Duration = std::time::Duration::from_secs(15 * 60);
const REFRESH_FIRST: std::time::Duration = std::time::Duration::from_secs(30);

/// Rafraîchissement de fond des bibliothèques distantes : au lancement puis toutes les quinze
/// minutes. Une passe incrémentale ne demande au serveur que les fiches réenregistrées depuis la
/// dernière synchronisation — quelques dixièmes de seconde quand rien n'a changé, contre plusieurs
/// minutes pour relire 72 000 morceaux. Sans elle, un album ajouté n'apparaissait qu'au clic sur
/// « Synchroniser ».
pub async fn start_refresh(state: &AppState, app: AppHandle) {
    tokio::time::sleep(REFRESH_FIRST).await;
    loop {
        refresh_servers(&app, &state.pool).await;
        tokio::time::sleep(REFRESH_EVERY).await;
    }
}

/// Une passe sur chaque bibliothèque des serveurs activés. Rend le nombre de morceaux ajoutés.
async fn refresh_servers(app: &AppHandle, pool: &sqlx::SqlitePool) -> usize {
    // Un scan ou un import tient déjà la tâche : la passe suivante s'en occupera.
    let Some(token) = IMPORT.start() else { return 0 };
    let servers = match ServerRepository::enabled_ids(pool).await {
        Ok(ids) => ids,
        Err(e) => {
            log::warn!("☁️  Serveurs à rafraîchir illisibles : {e}");
            return 0;
        }
    };
    let mut added = 0;
    for server_id in servers {
        let libraries = match ServerRepository::libraries(pool, server_id).await {
            Ok(l) => l,
            Err(e) => {
                log::warn!("☁️  Bibliothèques du serveur {server_id} illisibles : {e}");
                continue;
            }
        };
        for library in libraries {
            if token.is_cancelled() {
                return added;
            }
            match sync_service::refresh_library(pool, library.id, &token).await {
                Ok(n) => added += n,
                // Serveur éteint ou réseau coupé : la prochaine passe réessaiera.
                Err(e) => log::debug!("☁️  Rafraîchissement de « {} » : {e}", library.name),
            }
        }
    }
    if added > 0 {
        log::info!("☁️  {added} morceau(x) arrivé(s) du serveur");
        let _ = app.emit("libraries-changed", added);
    }
    added
}

async fn entry(state: &AppState, server_id: i64) -> Result<ServerEntry, String> {
    let server = ServerRepository::find_one(&state.pool, server_id).await.map_err(db)?.ok_or("serveur inconnu")?;
    let libraries = ServerRepository::libraries(&state.pool, server_id).await.map_err(db)?;
    Ok(ServerEntry { server, libraries })
}

async fn profile_of(state: &AppState, server_id: i64) -> Result<Option<i64>, String> {
    ServerRepository::profile_of(&state.pool, server_id).await.map_err(db)
}

/// Nom d'une nouvelle bibliothèque : celui du dossier, ou suffixé du serveur s'il est déjà pris.
fn library_name(folder: &str, server: &str, taken: &[String]) -> String {
    let mut name = folder.to_string();
    let mut n = 1;
    while taken.contains(&name.to_lowercase()) {
        n += 1;
        name = if n == 2 { format!("{folder} ({server})") } else { format!("{folder} ({server}) {n}") };
    }
    name
}

/// Une bibliothèque par dossier choisi (celles déjà reliées sont gardées telles quelles).
async fn create_libraries(state: &AppState, profile_id: i64, server_id: i64, server_name: &str, folders: &[MusicFolder]) -> Result<(), String> {
    let mut taken = ServerRepository::library_names(&state.pool, profile_id).await.map_err(db)?;
    let existing = ServerRepository::libraries(&state.pool, server_id).await.map_err(db)?;
    for folder in folders {
        if existing.iter().any(|l| l.remote_folder_id.as_deref() == Some(folder.id.as_str())) {
            continue;
        }
        let name = library_name(&folder.name, server_name, &taken);
        taken.push(name.to_lowercase());
        let library = LibraryRepository::insert_library(&state.pool, &LibraryCreate { profile_id, name, description: None }).await.map_err(db)?;
        ServerRepository::attach_library(&state.pool, library.id, server_id, &folder.id).await.map_err(db)?;
    }
    let _ = LibraryRepository::ensure_default(&state.pool, profile_id).await;
    Ok(())
}

/// Nom proposé : celui que le serveur se donne (DLNA), sinon son type et son hôte (« Navidrome · nas.local »).
fn default_name(info: &ServerInfo, url: &str) -> String {
    if let Some(name) = &info.name {
        return name.clone();
    }
    let host = reqwest::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_else(|| url.to_string());
    match info.kind.as_deref() {
        Some(kind) => {
            let mut k = kind.chars();
            let kind: String = k.next().map(|c| c.to_uppercase().chain(k).collect()).unwrap_or_default();
            format!("{kind} · {host}")
        }
        None => host,
    }
}

#[derive(Serialize)]
pub struct ServerProbe {
    /// Adresse retenue (schéma compris).
    pub url: String,
    pub name: String,
    pub info: ServerInfo,
    pub folders: Vec<MusicFolder>,
}

/// Teste la connexion et liste les bibliothèques du serveur ; rien n'est enregistré.
pub async fn server_probe(kind: Option<String>, url: String, username: String, password: Option<String>, api_key: Option<String>) -> Result<ServerProbe, String> {
    let (server, info) = Backend::connect(kind_of(kind.as_deref()), &url, &username, password.as_deref(), api_key.as_deref()).await?;
    let folders = server.music_folders().await?;
    Ok(ServerProbe { name: default_name(&info, server.base()), url: server.base().to_string(), info, folders })
}

// ─── RustMusic Server ───
//
// Un code d'appairage ne sert qu'une fois, et chaque connexion ouvre une session (un appareil
// côté serveur) : la session ouverte pour tester la connexion est gardée ici jusqu'à l'ajout,
// puis enregistrée telle quelle. Abandonnée, elle est fermée sur le serveur.

/// Une connexion réussie, en attente d'ajout.
struct Pending {
    server: rustmusic::Server,
    info: ServerInfo,
    login: String,
    profils: Vec<Profil>,
}

fn pending() -> &'static std::sync::Mutex<std::collections::HashMap<String, Pending>> {
    static PENDING: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Pending>>> = std::sync::OnceLock::new();
    PENDING.get_or_init(Default::default)
}

/// Ce que la connexion à un serveur RustMusic a donné.
#[derive(Debug, Clone)]
pub enum RustMusicStep {
    /// Double authentification : le code de l'application, avec ce défi.
    TwoFactor(String),
    Ready(RustMusicProbe),
}

#[derive(Debug, Clone)]
pub struct RustMusicProbe {
    pub url: String,
    pub name: String,
    pub info: ServerInfo,
    pub login: String,
    pub profils: Vec<Profil>,
    pub profil: Option<i64>,
    pub folders: Vec<MusicFolder>,
}

/// Les serveurs RustMusic du réseau local (mDNS), ceux déjà ajoutés compris.
pub async fn rustmusic_discover() -> Vec<crate::core::rustmusic::discovery::Found> {
    crate::core::rustmusic::discovery::discover(std::time::Duration::from_millis(2500)).await
}

/// Se connecte (appairage, mot de passe, code de double authentification) et liste les
/// bibliothèques du premier profil ; rien n'est enregistré.
pub async fn rustmusic_connect(url: String, credentials: Credentials) -> Result<RustMusicStep, String> {
    // Lien `rustmusic://pair?url=…` collé dans le champ du code : il donne aussi l'adresse.
    let url = match (&credentials, url.trim().is_empty()) {
        (Credentials::Pairing(code), true) => rustmusic::parse_pairing(code).0.unwrap_or_default(),
        _ => url,
    };
    if url.trim().is_empty() {
        return Err("adresse du serveur vide".into());
    }
    let base = rustmusic::trim_base(&url);
    let info = rustmusic::identify(&base).await?;
    let mut server = match rustmusic::connect(&base, credentials).await? {
        Connected::TwoFactor { challenge } => return Ok(RustMusicStep::TwoFactor(challenge)),
        Connected::Ready(server) => server,
    };
    let account = server.account().await?;
    server.profil = account.profils.first().map(|p| p.id);
    let folders = server.music_folders().await?;
    let probe = RustMusicProbe {
        name: info.name.clone().unwrap_or_else(|| default_name(&info, &base)),
        url: base.clone(),
        info: info.clone(),
        login: account.login.clone(),
        profils: account.profils.clone(),
        profil: server.profil,
        folders,
    };
    let previous = pending().lock().unwrap_or_else(|e| e.into_inner()).insert(base, Pending { server, info, login: account.login, profils: account.profils });
    if let Some(p) = previous {
        p.server.logout().await;
    }
    Ok(RustMusicStep::Ready(probe))
}

/// Un autre profil du compte : ses bibliothèques.
pub async fn rustmusic_profile(url: String, profil: i64) -> Result<Vec<MusicFolder>, String> {
    let found = pending().lock().unwrap_or_else(|e| e.into_inner()).get(&url).map(|p| p.server.clone());
    let mut server = found.ok_or("connexion expirée : reconnectez-vous")?;
    server.profil = Some(profil);
    let folders = server.music_folders().await?;
    if let Some(p) = pending().lock().unwrap_or_else(|e| e.into_inner()).get_mut(&url) {
        p.server.profil = Some(profil);
    }
    Ok(folders)
}

/// Connexion abandonnée (formulaire fermé) : la session ouverte est fermée sur le serveur.
pub async fn rustmusic_abandon() {
    let all: Vec<Pending> = pending().lock().unwrap_or_else(|e| e.into_inner()).drain().map(|(_, p)| p).collect();
    for p in all {
        p.server.logout().await;
    }
}

/// Enregistre le serveur RustMusic connecté et crée une bibliothèque par bibliothèque choisie.
pub async fn rustmusic_add(app: AppHandle, state: State<'_, AppState>, profile_id: i64, url: String, name: Option<String>, folder_ids: Vec<String>) -> Result<ServerEntry, String> {
    let p = pending().lock().unwrap_or_else(|e| e.into_inner()).remove(&url).ok_or("connexion expirée : reconnectez-vous")?;
    let backend = Backend::RustMusic(p.server.clone());
    let folders = match backend.folders_by_id(&folder_ids).await {
        Ok(f) if !f.is_empty() => f,
        other => {
            let err = other.err().unwrap_or_else(|| "aucune bibliothèque choisie".into());
            pending().lock().unwrap_or_else(|e| e.into_inner()).insert(url, p);
            return Err(err);
        }
    };
    // Même compte, autre profil : un serveur distinct (la clé d'unicité porte sur l'utilisateur).
    let username = match p.profils.iter().find(|x| Some(x.id) == p.server.profil) {
        Some(profil) if p.profils.len() > 1 => format!("{} · {}", p.login, profil.name),
        _ => p.login.clone(),
    };
    let name = name
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| p.info.name.clone().unwrap_or_else(|| default_name(&p.info, &url)));
    let id = ServerRepository::upsert(&state.pool, profile_id, &name, &username, &backend, &p.info).await.map_err(db)?;
    create_libraries(&state, profile_id, id, &name, &folders).await?;
    let added = entry(&state, id).await?;
    sync_in_background(app, state.pool.clone(), added.libraries.iter().map(|l| l.id).collect());
    Ok(added)
}

/// Enregistre le serveur et crée une bibliothèque par dossier choisi.
#[allow(clippy::too_many_arguments)]
pub async fn server_add(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: i64,
    kind: Option<String>,
    url: String,
    username: String,
    password: Option<String>,
    api_key: Option<String>,
    name: Option<String>,
    folder_ids: Vec<String>,
) -> Result<ServerEntry, String> {
    let (server, info) = Backend::connect(kind_of(kind.as_deref()), &url, &username, password.as_deref(), api_key.as_deref()).await?;
    let folders = server.folders_by_id(&folder_ids).await?;
    if folders.is_empty() {
        return Err("aucune bibliothèque choisie".into());
    }
    let name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| default_name(&info, server.base()));
    let id = ServerRepository::upsert(&state.pool, profile_id, &name, username.trim(), &server, &info).await.map_err(db)?;
    create_libraries(&state, profile_id, id, &name, &folders).await?;
    let added = entry(&state, id).await?;
    sync_in_background(app, state.pool.clone(), added.libraries.iter().map(|l| l.id).collect());
    Ok(added)
}

pub async fn get_servers(state: State<'_, AppState>, profile_id: i64) -> Result<Vec<ServerEntry>, String> {
    let mut out = Vec::new();
    for server in ServerRepository::find_by_profile(&state.pool, profile_id).await.map_err(db)? {
        let libraries = ServerRepository::libraries(&state.pool, server.id).await.map_err(db)?;
        out.push(ServerEntry { server, libraries });
    }
    Ok(out)
}

/// Serveurs DLNA du réseau (celui de RustMusic écarté).
pub async fn server_discover(state: State<'_, AppState>) -> Result<Vec<crate::core::dlna_client::client::Found>, String> {
    let own = crate::repository::settings::settings_repository::SettingsRepository::get(&state.pool, "dlna_uuid").await.ok().flatten().map(|u| format!("uuid:{u}"));
    Ok(crate::core::dlna_client::client::discover(std::time::Duration::from_secs(3), own.as_deref()).await)
}

/// Sous-dossiers d'un serveur DLNA (`0` : la racine), pour choisir ses bibliothèques.
pub async fn server_browse(url: String, object_id: String) -> Result<Vec<crate::core::dlna_client::catalog::Folder>, String> {
    crate::core::dlna_client::client::Server { location: url }.folders(&object_id).await
}

/// Bibliothèques proposées par le serveur, pour en ajouter d'autres.
pub async fn server_folders(state: State<'_, AppState>, server_id: i64) -> Result<Vec<MusicFolder>, String> {
    saved_server(&state, server_id).await?.music_folders().await
}

pub async fn server_add_libraries(app: AppHandle, state: State<'_, AppState>, server_id: i64, folder_ids: Vec<String>) -> Result<ServerEntry, String> {
    let current = entry(&state, server_id).await?;
    let before: Vec<i64> = current.libraries.iter().map(|l| l.id).collect();
    let profile_id = profile_of(&state, server_id).await?.ok_or("serveur inconnu")?;
    let folders = saved_server(&state, server_id).await?.folders_by_id(&folder_ids).await?;
    create_libraries(&state, profile_id, server_id, &current.server.name, &folders).await?;
    let after = entry(&state, server_id).await?;
    sync_in_background(app, state.pool.clone(), after.libraries.iter().map(|l| l.id).filter(|id| !before.contains(id)).collect());
    Ok(after)
}

/// Synchronise une bibliothèque distante (progression comme un import).
pub async fn server_sync(app: AppHandle, state: State<'_, AppState>, library_id: i64) -> Result<(), String> {
    let Some(token) = IMPORT.start() else { return Err("deja_en_cours".into()) };
    sync_service::sync_library(app, &state.pool, library_id, &token).await.map(|_| ())
}

/// Serveurs activés du profil qui répondent : `(id, joignable)`, vérifiés ensemble, 6 s au plus chacun.
pub async fn servers_check(state: State<'_, AppState>, profile_id: i64) -> Result<Vec<(i64, bool)>, String> {
    let views: Vec<_> = ServerRepository::find_by_profile(&state.pool, profile_id)
        .await
        .map_err(db)?
        .into_iter()
        .filter(|s| s.enabled)
        .collect();
    let mut checks = tokio::task::JoinSet::new();
    for id in views.iter().map(|s| s.id) {
        let server = saved_server(&state, id).await;
        checks.spawn(async move {
            match server {
                Ok(s) => match tokio::time::timeout(std::time::Duration::from_secs(6), s.ping()).await {
                    Ok(Ok(info)) => (id, true, info.device_id),
                    _ => (id, false, None),
                },
                Err(_) => (id, false, None),
            }
        });
    }
    let pings = checks.join_all().await;
    // Serveur DLNA ajouté avant qu'on garde son UDN : noté au premier contrôle réussi.
    for (id, _, udn) in &pings {
        if let Some(udn) = udn.as_deref().filter(|_| views.iter().any(|s| s.id == *id && s.device_id.is_none())) {
            ServerRepository::set_device_id(&state.pool, *id, udn).await.map_err(db)?;
        }
    }
    let mut results: Vec<(i64, bool)> = pings.into_iter().map(|(id, ok, _)| (id, ok)).collect();
    // DLNA muet : il a peut-être changé d'adresse (DHCP) ; on le cherche par son UDN.
    let lost: Vec<(i64, String)> = views
        .iter()
        .filter(|s| s.kind == "dlna" && results.iter().any(|(id, ok)| *id == s.id && !ok))
        .filter_map(|s| Some((s.id, s.device_id.clone()?)))
        .collect();
    // RustMusic Server muet : il a peut-être changé d'adresse ; retrouvé par son identifiant (mDNS).
    let lost_rm: Vec<(i64, String)> = views
        .iter()
        .filter(|s| s.kind == "rustmusic" && results.iter().any(|(id, ok)| *id == s.id && !ok))
        .filter_map(|s| Some((s.id, s.device_id.clone()?)))
        .collect();
    if !lost_rm.is_empty() {
        let found = rustmusic_discover().await;
        for (id, server_uuid) in lost_rm {
            let Some(f) = found.iter().find(|f| f.id.eq_ignore_ascii_case(&server_uuid)) else { continue };
            ServerRepository::set_url(&state.pool, id, &f.url).await.map_err(db)?;
            log::info!("📡 RustMusic Server {id} retrouvé à {}", f.url);
            if let Some(r) = results.iter_mut().find(|(x, _)| *x == id) {
                r.1 = true;
            }
        }
    }
    if !lost.is_empty() {
        let found = crate::core::dlna_client::client::discover(std::time::Duration::from_secs(3), None).await;
        for (id, location) in crate::core::dlna_client::client::relocations(&lost, &found) {
            ServerRepository::set_url(&state.pool, id, &location).await.map_err(db)?;
            log::info!("📡 Serveur DLNA {id} retrouvé à {location}");
            if let Some(r) = results.iter_mut().find(|(x, _)| *x == id) {
                r.1 = true;
            }
        }
    }
    Ok(results)
}

/// Désactivé : ses bibliothèques disparaissent du sélecteur, sans rien perdre.
pub async fn server_set_enabled(state: State<'_, AppState>, server_id: i64, enabled: bool) -> Result<(), String> {
    ServerRepository::set_enabled(&state.pool, server_id, enabled).await.map_err(db)
}

pub async fn server_rename(state: State<'_, AppState>, server_id: i64, name: String) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("nom vide".into());
    }
    ServerRepository::rename(&state.pool, server_id, name).await.map_err(db)
}

/// Morceaux gardés hors ligne (prêts ou en attente) ; relance au passage les téléchargements en attente.
pub async fn offline_list(app: crate::app::AppHandle, state: State<'_, AppState>) -> Result<Vec<OfflineItem>, String> {
    let items = offline_service::list(&state.pool).await.map_err(db)?;
    if items.iter().any(|i| !i.ready) {
        offline_service::kick(app, state.pool.clone());
    }
    Ok(items)
}

/// Garde ces morceaux hors ligne (les locaux sont ignorés) ; le téléchargement part en arrière-plan.
pub async fn offline_add(app: crate::app::AppHandle, state: State<'_, AppState>, paths: Vec<String>) -> Result<u64, String> {
    let added = offline_service::add(&state.pool, &paths).await.map_err(db)?;
    let _ = app.emit("offline-changed", ());
    offline_service::kick(app, state.pool.clone());
    Ok(added)
}

/// Ne garde plus ces morceaux hors ligne (fichiers effacés).
pub async fn offline_remove(app: crate::app::AppHandle, state: State<'_, AppState>, paths: Vec<String>) -> Result<(), String> {
    offline_service::remove(&state.pool, &paths).await.map_err(db)?;
    let _ = app.emit("offline-changed", ());
    Ok(())
}

/// Qualité de lecture : fichier d'origine (`format` absent) ou transcodé par le serveur.
pub async fn server_set_transcode(state: State<'_, AppState>, server_id: i64, format: Option<String>, bitrate: Option<i64>) -> Result<(), String> {
    let transcode = match format.as_deref() {
        None => None,
        Some(f @ ("mp3" | "opus" | "aac")) => Some((f, bitrate.unwrap_or(192).clamp(32, 320))),
        Some(other) => return Err(format!("format inconnu : {other}")),
    };
    ServerRepository::set_transcode(&state.pool, server_id, transcode).await.map_err(db)
}

/// Épingle ou non les playlists du serveur dans la barre latérale.
pub async fn server_set_pin_playlists(state: State<'_, AppState>, server_id: i64, pin: bool) -> Result<(), String> {
    ServerRepository::set_pin_playlists(&state.pool, server_id, pin).await.map_err(db)
}

/// Retire le serveur et ses bibliothèques de RustMusic (rien n'est touché sur le serveur).
pub async fn server_remove(state: State<'_, AppState>, server_id: i64) -> Result<(), String> {
    let profile_id = profile_of(&state, server_id).await?;
    // RustMusic Server : la session de cet ordinateur est fermée là-bas (il quitte ses appareils).
    if let Ok(Backend::RustMusic(r)) = saved_server(&state, server_id).await {
        r.logout().await;
    }
    ServerRepository::delete(&state.pool, server_id).await.map_err(db)?;
    let _ = tokio::task::spawn_blocking(move || crate::core::subsonic::stream::forget_server(server_id)).await;
    if let Some(p) = profile_id {
        let _ = LibraryRepository::ensure_default(&state.pool, p).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_server_after_its_kind_and_host() {
        let info = ServerInfo { kind: Some("navidrome".into()), ..Default::default() };
        assert_eq!(default_name(&info, "https://demo.navidrome.org"), "Navidrome · demo.navidrome.org");
        assert_eq!(default_name(&ServerInfo::default(), "http://nas:4533"), "nas");
    }

    #[test]
    fn library_names_never_collide() {
        let taken = vec!["music library".to_string(), "music library (nas)".to_string()];
        assert_eq!(library_name("Jazz", "NAS", &taken), "Jazz");
        assert_eq!(library_name("Music Library", "NAS", &taken), "Music Library (NAS) 3");
    }

    #[test]
    fn subsonic_unless_said_otherwise() {
        assert_eq!(kind_of(None), Kind::Subsonic);
        assert_eq!(kind_of(Some("jellyfin")), Kind::Jellyfin);
    }
}
