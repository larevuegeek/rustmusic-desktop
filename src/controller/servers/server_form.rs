//! Le formulaire d'un serveur : chargement des données et réponse aux messages.

use crate::models::servers::*;
use crate::models::servers::DlnaPick;
use crate::app::music_app::MusicApp;
use karbon_ui::intl::t;
use crate::models::layout::Popin;
use crate::models::layout::PopinBody;
use crate::models::layout::PopinSize;
use crate::models::layout::ToastKind;
use crate::commands::network::server_command;
use crate::commands::network::server_command::RustMusicStep;
use crate::core::rustmusic::client::Credentials;
use crate::core::remote::proxy::{self, HeaderEntry};
use crate::helper::error::app_error::AppError;

/// Les sortes de serveur, dans l'ordre des tuiles (RustMusic Server en tête).
pub const KINDS: [&str; 5] = ["rustmusic", "subsonic", "jellyfin", "dlna", "emby"];

/// Formulaire vide : type de départ, fenêtre RustMusic dédiée ou non.
pub(crate) fn new_form(kind: usize, dedicated: bool) -> AddServer {
    AddServer {
        kind,
        dedicated,
        manual: false,
        url: String::new(),
        username: String::new(),
        password: String::new(),
        api_key: String::new(),
        with_key: false,
        reveal: false,
        probe: None,
        name: String::new(),
        chosen: Vec::new(),
        dlna: None,
        found: Vec::new(),
        searching: false,
        busy: false,
        error: None,
        pairing: true,
        code: String::new(),
        challenge: None,
        totp: String::new(),
        rm_found: Vec::new(),
        profils: Vec::new(),
        profil: None,
        proxy_open: false,
        headers: Vec::new(),
        bad_header: None,
        headers_reveal: false,
    }
}

/// Lignes ajoutées par un bouton de la section.
fn preset_rows(preset: HeaderPreset) -> Vec<HeaderDraft> {
    let named = |n: &str| HeaderDraft { name: n.into(), ..Default::default() };
    match preset {
        HeaderPreset::Custom => vec![HeaderDraft::default()],
        HeaderPreset::Basic => vec![HeaderDraft { basic: true, ..Default::default() }],
        HeaderPreset::Cloudflare => vec![named("CF-Access-Client-Id"), named("CF-Access-Client-Secret")],
    }
}

/// Code d'appairage tapé : dix caractères au plus, en majuscules, sans tiret. Le tiret
/// n'est que dessiné (les cases) : inséré dans le champ, il laissait le curseur avant la
/// sixième lettre, et la suite du code s'écrivait dans le désordre.
/// En-têtes vérifiés avant tout envoi ; refusés, la ligne fautive est signalée et la section ouverte.
fn checked_headers(f: &mut AddServer) -> Option<Vec<HeaderEntry>> {
    match f.header_check() {
        Ok(h) => Some(h),
        Err((row, code)) => {
            f.bad_header = Some(row);
            f.proxy_open = true;
            f.error = Some(AppError::from(code).full());
            None
        }
    }
}

pub(crate) fn pairing_code(input: &str) -> String {
    input.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).take(10).collect()
}

pub(crate) fn type_label(kind: usize, info: &crate::core::subsonic::client::ServerInfo) -> String {
    let mut parts = Vec::new();
    if let Some(k) = info.kind.as_ref().filter(|k| !k.is_empty()) {
        parts.push(k[..1].to_uppercase() + &k[1..]);
    }
    if let Some(v) = info.version.as_ref().and_then(|v| v.split(' ').next()).filter(|v| !v.is_empty()) {
        parts.push(v.to_string());
    }
    if KINDS.get(kind) == Some(&"subsonic") {
        parts.push(if info.open_subsonic { "OpenSubsonic".into() } else { "Subsonic".into() });
    }
    parts.join(" · ")
}

impl MusicApp {
    pub(crate) fn add_server(&mut self) -> Option<&mut AddServer> {
        match self.views.popin.as_mut().map(|p| &mut p.body) {
            Some(PopinBody::AddServer(f)) => Some(f),
            _ => None,
        }
    }

    pub(crate) fn server_folders(&mut self) -> Option<&mut ServerFolders> {
        match self.views.popin.as_mut().map(|p| &mut p.body) {
            Some(PopinBody::ServerFolders(f)) => Some(f),
            _ => None,
        }
    }

    pub(crate) fn server_form_update(&mut self, msg: ServerFormMsg) -> bool {
        match msg {
            ServerFormMsg::OpenAdd => {
                self.open_popin(Popin {
                    title: t("servers.add"),
                    icon: Some("material-symbols:cloud-outline-rounded"),
                    body: PopinBody::AddServer(Box::new(new_form(1, false))),
                    size: PopinSize::Xxl,
                    bare: true,
                    flush: true,
                });
                return true;
            }
            ServerFormMsg::OpenRustMusic(url) => {
                let mut form = new_form(0, true);
                // Les serveurs déjà trouvés par l'onglet : la liste s'affiche tout de suite.
                form.rm_found = self.views.settings.rm_found.clone();
                form.url = url.or_else(|| (form.rm_found.len() == 1).then(|| form.rm_found[0].url.clone())).unwrap_or_default();
                self.open_popin(Popin {
                    title: t("servers.rm_connect_title"),
                    icon: Some("ph:headphones-fill"),
                    body: PopinBody::AddServer(Box::new(form)),
                    size: PopinSize::Xxl,
                    bare: true,
                    flush: true,
                });
                return self.server_form_update(ServerFormMsg::Discover);
            }
            ServerFormMsg::OpenFolders(id) => return self.server_form_open_folders(id),
            ServerFormMsg::Submit if self.server_folders().is_some() => return self.server_form_folders_add(),
            ServerFormMsg::Back if self.server_folders().is_some_and(|f| !f.busy) => {
                self.views.popin = None;
                return true;
            }
            ServerFormMsg::Toggle(id) if self.server_folders().is_some() => {
                let Some(f) = self.server_folders() else { return false };
                if f.chosen.contains(&id) {
                    f.chosen.retain(|x| *x != id);
                } else if !f.existing.contains(&id) {
                    f.chosen.push(id);
                }
                return true;
            }
            _ => {}
        }
        let Some(f) = self.add_server() else { return false };
        match msg {
            ServerFormMsg::Kind(k) => {
                // Serveur déjà joint : « Retour » d'abord.
                if f.busy || f.probe.is_some() {
                    return false;
                }
                f.kind = k;
                f.error = None;
                let empty = if f.is_rustmusic() { f.rm_found.is_empty() } else { f.found.is_empty() };
                if (f.is_dlna() || f.is_rustmusic()) && !f.searching && empty {
                    return self.server_form_update(ServerFormMsg::Discover);
                }
            }
            ServerFormMsg::Url(v) => {
                f.url = v;
                f.error = None;
            }
            ServerFormMsg::User(v) => {
                f.username = v;
                f.error = None;
            }
            ServerFormMsg::Pass(v) => {
                f.password = v;
                f.error = None;
            }
            ServerFormMsg::Key(v) => {
                f.api_key = v;
                f.error = None;
            }
            ServerFormMsg::WithKey(on) => {
                f.with_key = on;
                f.error = None;
            }
            ServerFormMsg::ToggleReveal => f.reveal = !f.reveal,
            ServerFormMsg::KeyDown(karbon_ui::ui::runtime::Key::Enter) => {
                if f.busy {
                    return false;
                }
                return self.server_form_update(ServerFormMsg::Submit);
            }
            ServerFormMsg::KeyDown(karbon_ui::ui::runtime::Key::Escape) => return self.server_form_update(ServerFormMsg::Back),
            ServerFormMsg::KeyDown(_) => return false,
            ServerFormMsg::Discover if f.is_rustmusic() => {
                f.searching = true;
                self.backend.call(async move { Ok::<_, String>(server_command::rustmusic_discover().await) }, |me, r| {
                    let Some(f) = me.add_server() else { return false };
                    f.searching = false;
                    f.rm_found = r.unwrap_or_default();
                    let found = f.rm_found.clone();
                    // Un seul serveur sur le réseau, adresse encore vide : elle est remplie.
                    if f.url.trim().is_empty() && !f.manual && f.rm_found.len() == 1 {
                        f.url = f.rm_found[0].url.clone();
                    }
                    me.views.settings.rm_found = found;
                    true
                });
            }
            ServerFormMsg::Discover => {
                f.searching = true;
                let app = self.backend.app.clone();
                self.backend.call(async move { server_command::server_discover(app.state()).await }, |me, r| {
                    let Some(f) = me.add_server() else { return false };
                    f.searching = false;
                    f.found = r.unwrap_or_default();
                    true
                });
            }
            ServerFormMsg::Found(i) => {
                let Some(s) = f.found.get(i) else { return false };
                f.url = s.location.clone();
                return self.server_form_connect();
            }
            ServerFormMsg::RmFound(i) => {
                let Some(s) = f.rm_found.get(i) else { return false };
                f.url = s.url.clone();
                f.manual = false;
                f.error = None;
            }
            ServerFormMsg::OtherAddress => {
                f.manual = true;
                f.url.clear();
                f.error = None;
            }
            ServerFormMsg::Code(v) => {
                // Lien du QR code collé : il donne aussi l'adresse.
                let (url, code) = crate::core::rustmusic::client::parse_pairing(&v);
                if let Some(url) = url.filter(|u| !u.trim().is_empty()) {
                    f.url = url;
                }
                f.code = pairing_code(&code);
                f.error = None;
                // Dix caractères et une adresse : la connexion part d'elle-même.
                if f.code.len() == 10 && !f.url.trim().is_empty() && !f.busy {
                    return self.server_form_connect();
                }
            }
            ServerFormMsg::Totp(v) => {
                // Six chiffres : la connexion part dès le dernier tapé.
                f.totp = v.chars().filter(char::is_ascii_digit).take(8).collect();
                f.error = None;
                if f.totp.len() == 6 && !f.busy {
                    return self.server_form_connect();
                }
            }
            ServerFormMsg::TogglePairing => {
                f.pairing = !f.pairing;
                f.challenge = None;
                f.error = None;
            }
            ServerFormMsg::Profil(id) => return self.server_form_profil(id),
            ServerFormMsg::ProxyToggle => f.proxy_open = !f.proxy_open,
            ServerFormMsg::HeadersReveal => f.headers_reveal = !f.headers_reveal,
            ServerFormMsg::HeaderAdd(preset) => {
                let room = proxy::MAX_HEADERS.saturating_sub(f.headers.len());
                let rows = preset_rows(preset);
                if f.busy || rows.len() > room {
                    return false;
                }
                f.headers.extend(rows);
                f.proxy_open = true;
                f.bad_header = None;
                f.error = None;
            }
            ServerFormMsg::HeaderName(i, v) => return self.server_form_header(i, |h| h.name = v),
            ServerFormMsg::HeaderValue(i, v) => return self.server_form_header(i, |h| h.value = v),
            ServerFormMsg::HeaderUser(i, v) => return self.server_form_header(i, |h| h.user = v),
            ServerFormMsg::HeaderRemove(i) => {
                if f.busy || i >= f.headers.len() {
                    return false;
                }
                f.headers.remove(i);
                f.bad_header = None;
                f.error = None;
            }
            ServerFormMsg::Connect => return self.server_form_connect(),
            ServerFormMsg::Back if f.challenge.is_some() && f.probe.is_none() => {
                f.challenge = None;
                f.totp.clear();
                f.error = None;
            }
            ServerFormMsg::Back => {
                if f.busy {
                    return false;
                }
                if f.probe.is_some() && f.is_rustmusic() {
                    // Le code a servi : il en faudra un nouveau.
                    f.probe = None;
                    f.code.clear();
                    f.profils.clear();
                    f.profil = None;
                    f.error = None;
                    self.server_form_abandon();
                    return true;
                }
                if f.probe.is_some() {
                    f.probe = None;
                    f.dlna = None;
                    f.error = None;
                } else {
                    self.views.popin = None;
                }
            }
            ServerFormMsg::Name(v) => f.name = v,
            ServerFormMsg::Toggle(id) => {
                if f.chosen.contains(&id) {
                    f.chosen.retain(|x| *x != id);
                } else {
                    f.chosen.push(id);
                }
            }
            ServerFormMsg::Submit => {
                if f.probe.is_some() {
                    return self.server_form_add();
                }
                return self.server_form_connect();
            }
            ServerFormMsg::OpenAdd | ServerFormMsg::OpenRustMusic(_) | ServerFormMsg::OpenFolders(_) => {}
        }
        true
    }

    /// Saisie dans une ligne d'en-tête.
    fn server_form_header(&mut self, i: usize, set: impl FnOnce(&mut HeaderDraft)) -> bool {
        let Some(f) = self.add_server() else { return false };
        let Some(h) = f.headers.get_mut(i) else { return false };
        set(h);
        f.bad_header = None;
        f.error = None;
        true
    }

    /// Ferme sur le serveur la session ouverte pour une connexion pas ajoutée.
    pub(crate) fn server_form_abandon(&mut self) {
        self.backend.call(async move { Ok::<_, String>(server_command::rustmusic_abandon().await) }, |_, _| false);
    }

    /// RustMusic Server : appairage, mot de passe, puis code de double authentification.
    fn server_form_rm_connect(&mut self) -> bool {
        let Some(f) = self.add_server() else { return false };
        // Déjà en route (envoi automatique au dixième caractère) : un second envoi du même
        // code serait refusé, il est à usage unique.
        if f.busy {
            return false;
        }
        let pasted_link = f.pairing && f.code.trim().starts_with("rustmusic://");
        let credentials = if let Some(challenge) = &f.challenge {
            if f.totp.len() < 6 {
                f.error = Some(t("servers.fill_fields"));
                return true;
            }
            Credentials::TwoFactor { challenge: challenge.clone(), code: f.totp.clone() }
        } else if f.pairing {
            if f.code.trim().is_empty() || (f.url.trim().is_empty() && !pasted_link) {
                f.error = Some(t("servers.fill_fields"));
                return true;
            }
            Credentials::Pairing(f.code.replace('-', ""))
        } else {
            if f.url.trim().is_empty() || f.username.trim().is_empty() || f.password.is_empty() {
                f.error = Some(t("servers.fill_fields"));
                return true;
            }
            Credentials::Password { login: f.username.trim().to_string(), password: f.password.clone() }
        };
        let Some(headers) = checked_headers(f) else { return true };
        f.busy = true;
        let url = f.url.trim().to_string();
        let kind = f.kind;
        self.backend.call(async move { server_command::rustmusic_connect(url, credentials, headers).await }, move |me, r| {
            let Some(f) = me.add_server() else { return false };
            f.busy = false;
            match r {
                Ok(RustMusicStep::TwoFactor(challenge)) => {
                    f.challenge = Some(challenge);
                    f.totp.clear();
                }
                Ok(RustMusicStep::Ready(p)) => {
                    f.challenge = None;
                    f.totp.clear();
                    f.password.clear();
                    f.url = p.url.clone();
                    f.name = p.name.clone();
                    f.profils = p.profils.iter().map(|x| (x.id, x.name.clone())).collect();
                    f.profil = p.profil;
                    f.chosen = p.folders.iter().map(|x| x.id.clone()).collect();
                    let mut label = type_label(kind, &p.info);
                    if !p.login.is_empty() {
                        label = format!("{label} · {}", p.login);
                    }
                    f.probe = Some(Probe { url: p.url, name: p.name, kind_label: label, folders: p.folders.into_iter().map(|x| (x.id, x.name)).collect() });
                }
                Err(e) => {
                    // Un code refusé ne resservira pas : le champ est vidé.
                    if f.pairing && f.challenge.is_none() {
                        f.code.clear();
                    }
                    f.error = Some(e.full());
                }
            }
            true
        });
        true
    }

    /// RustMusic Server : un autre profil d'écoute, ses bibliothèques.
    fn server_form_profil(&mut self, id: i64) -> bool {
        let Some(f) = self.add_server() else { return false };
        if f.busy || f.profil == Some(id) {
            return false;
        }
        let Some(url) = f.probe.as_ref().map(|p| p.url.clone()) else { return false };
        f.profil = Some(id);
        f.busy = true;
        f.error = None;
        self.backend.call(async move { server_command::rustmusic_profile(url, id).await }, |me, r| {
            let Some(f) = me.add_server() else { return false };
            f.busy = false;
            match r {
                Ok(folders) => {
                    f.chosen = folders.iter().map(|x| x.id.clone()).collect();
                    if let Some(p) = f.probe.as_mut() {
                        p.folders = folders.into_iter().map(|x| (x.id, x.name)).collect();
                    }
                }
                Err(e) => f.error = Some(e.full()),
            }
            true
        });
        true
    }

    pub(crate) fn server_form_connect(&mut self) -> bool {
        let Some(f) = self.add_server() else { return false };
        f.error = None;
        if f.is_rustmusic() {
            return self.server_form_rm_connect();
        }
        let missing = if f.is_dlna() {
            false
        } else if f.with_key {
            f.api_key.trim().is_empty() || (f.jellyfin() && f.username.trim().is_empty())
        } else {
            f.username.trim().is_empty() || (!f.jellyfin() && f.password.is_empty())
        };
        if f.url.trim().is_empty() || missing {
            f.error = Some(t("servers.fill_fields"));
            return true;
        }
        let Some(headers) = checked_headers(f) else { return true };
        f.busy = true;
        let kind = f.kind;
        let (url, user) = (f.url.trim().to_string(), f.username.trim().to_string());
        let (pass, key) = if f.with_key { (None, Some(f.api_key.trim().to_string())) } else { (Some(f.password.clone()), None) };
        self.backend.call(
            async move {
                server_command::server_probe(Some(KINDS[kind].into()), url, user, pass, key, headers)
                    .await
                    .map(|p| Probe { url: p.url, name: p.name, kind_label: type_label(kind, &p.info), folders: p.folders.into_iter().map(|f| (f.id, f.name)).collect() })
            },
            |me, r| {
                let Some(f) = me.add_server() else { return false };
                f.busy = false;
                match r {
                    Ok(p) => {
                        f.name = p.name.clone();
                        f.chosen = if f.is_dlna() { Vec::new() } else { p.folders.iter().map(|x| x.0.clone()).collect() };
                        f.dlna = f.is_dlna().then(|| DlnaPick::new(p.url.clone()));
                        let dlna = f.dlna.is_some();
                        f.probe = Some(p);
                        if dlna {
                            me.dlna_load();
                        }
                    }
                    Err(e) => f.error = Some(e.full()),
                }
                true
            },
        );
        true
    }

    pub(crate) fn server_form_add(&mut self) -> bool {
        let profile = self.data.profile_id();
        let Some(f) = self.add_server() else { return false };
        let Some(probe_url) = f.probe.as_ref().map(|p| p.url.clone()) else { return false };
        let ids: Vec<String> = match &f.dlna {
            Some(d) => d.selected.iter().map(|s| s.0.clone()).collect(),
            None => f.chosen.clone(),
        };
        if ids.is_empty() {
            return false;
        }
        let Some(profile) = profile else { return false };
        f.error = None;
        let Some(headers) = checked_headers(f) else { return true };
        f.busy = true;
        let kind = KINDS[f.kind].to_string();
        let (url, user) = (probe_url, f.username.trim().to_string());
        let (pass, key) = if f.with_key { (None, Some(f.api_key.trim().to_string())) } else { (Some(f.password.clone()), None) };
        let name = Some(f.name.trim().to_string()).filter(|n| !n.is_empty());
        let rustmusic = f.is_rustmusic();
        let app = self.backend.app.clone();
        self.backend.call(
            async move {
                if rustmusic {
                    return server_command::rustmusic_add(app.clone(), app.state(), profile, url, name, ids).await;
                }
                server_command::server_add(app.clone(), app.state(), profile, Some(kind), url, user, pass, key, headers, name, ids).await
            },
            |me, r| {
                match r {
                    Ok(s) => {
                        me.views.popin = None;
                        me.toast(ToastKind::Success, t("servers.added").replace("{name}", &s.server.name), None);
                        me.reload_servers();
                        me.load_profile_data();
                    }
                    Err(e) => {
                        let Some(f) = me.add_server() else { return true };
                        f.busy = false;
                        f.error = Some(e.full());
                    }
                }
                true
            },
        );
        true
    }

    pub(crate) fn server_form_open_folders(&mut self, id: i64) -> bool {
        self.server_folders_popin(id, None)
    }

    /// Les bibliothèques d'un serveur à cocher ; `listed` : la liste déjà lue, et les nouvelles.
    pub(crate) fn server_folders_popin(&mut self, id: i64, listed: Option<(Vec<(String, String)>, Vec<String>)>) -> bool {
        let Some(s) = self.data.servers.iter().find(|s| s.server.id == id) else { return false };
        let dlna = s.server.kind == "dlna";
        let preloaded = listed.is_some();
        let (folders, fresh) = listed.unwrap_or_default();
        let form = ServerFolders {
            server_id: id,
            existing: s.libraries.iter().filter_map(|l| l.remote_folder_id.clone()).collect(),
            folders,
            loading: !dlna && !preloaded,
            chosen: fresh.clone(),
            fresh,
            dlna: dlna.then(|| DlnaPick::new(s.server.url.clone())),
            busy: false,
            error: None,
        };
        let title = t("servers.folders_title").replace("{name}", &s.server.name);
        self.open_popin(Popin {
            title,
            icon: Some("material-symbols:create-new-folder-outline-rounded"),
            body: PopinBody::ServerFolders(Box::new(form)),
            size: PopinSize::Lg,
            bare: false,
            flush: false,
        });
        if dlna {
            self.dlna_load();
            return true;
        }
        if preloaded {
            return true;
        }
        let app = self.backend.app.clone();
        self.backend.call(async move { server_command::server_folders(app.state(), id).await }, |me, r| {
            let Some(f) = me.server_folders() else { return false };
            f.loading = false;
            match r {
                Ok(v) => f.folders = v.into_iter().map(|x| (x.id, x.name)).collect(),
                Err(e) => f.error = Some(e.full()),
            }
            true
        });
        true
    }

    pub(crate) fn server_form_folders_add(&mut self) -> bool {
        let Some(f) = self.server_folders() else { return false };
        let ids = f.new_ids();
        if ids.is_empty() {
            return false;
        }
        f.busy = true;
        f.error = None;
        let (id, n) = (f.server_id, ids.len());
        let app = self.backend.app.clone();
        self.backend.call(async move { server_command::server_add_libraries(app.clone(), app.state(), id, ids).await }, move |me, r| {
            match r {
                Ok(_) => {
                    me.views.popin = None;
                    me.toast(ToastKind::Success, t("servers.folders_added").replace("{n}", &n.to_string()), None);
                    me.reload_servers();
                    me.load_profile_data();
                }
                Err(e) => {
                    let Some(f) = me.server_folders() else { return true };
                    f.busy = false;
                    f.error = Some(e.full());
                }
            }
            true
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::pairing_code;

    #[test]
    fn the_pairing_code_is_shaped_as_it_is_typed() {
        assert_eq!(pairing_code("abc"), "ABC");
        assert_eq!(pairing_code("abcdef"), "ABCDEF");
        assert_eq!(pairing_code("ABCDE-FGHJK"), "ABCDEFGHJK");
        assert_eq!(pairing_code(" ab cd e fghjk xyz"), "ABCDEFGHJK");
        assert_eq!(pairing_code("ABCDE-"), "ABCDE");
    }
}
