//! Le formulaire d'un serveur : ce qu'affichent ses gabarits, bâti depuis l'état de la page,
//! et les pochettes à charger.

use crate::helper::plural;
use crate::models::servers::*;
use karbon_ui::intl::t;
use crate::models::layout::Popin;
use crate::models::layout::PopinBody;
use crate::core::dlna_client::client::Found;
use crate::controller::servers::server_form::KINDS;
use crate::core::remote::proxy::{self, HeaderEntry};
use crate::core::remote::Kind;
use crate::helper::error::app_error::ErrorCode;

/// Les types des autres serveurs (RustMusic Server a sa propre fenêtre) : indice dans
/// `KINDS`, titre, description, icône.
pub fn kinds() -> Vec<(usize, String, String, &'static str)> {
    vec![
        (1, t("servers.kind_subsonic"), t("servers.intro"), "material-symbols:graphic-eq-rounded"),
        (2, "Jellyfin".into(), t("servers.intro_jellyfin"), "material-symbols:stacks-outline-rounded"),
        (4, "Emby".into(), t("servers.intro_emby"), "material-symbols:movie-outline-rounded"),
        (3, "DLNA".into(), t("servers.intro_dlna"), "material-symbols:lan-outline-rounded"),
    ]
}

/// Une note en deux temps : sa première phrase (mise en avant), puis la suite.
fn split_note(note: &str) -> (String, String) {
    for sep in [" : ", ": ", "："] {
        if let Some((head, rest)) = note.split_once(sep) {
            let mut chars = rest.chars();
            let rest = chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default();
            return (format!("{head}{}", if sep == "：" { "。" } else { "." }), rest);
        }
    }
    match note.split_once(". ") {
        Some((head, rest)) => (format!("{head}."), rest.to_string()),
        None => (String::new(), note.to_string()),
    }
}

/// Modèle et hôte d'un serveur trouvé.
pub fn found_detail(s: &Found) -> String {
    let host = s.location.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or_default();
    [s.model.as_str(), host].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// Adresse d'un serveur RustMusic trouvé (sans le schéma).
pub fn rm_found_detail(s: &crate::core::rustmusic::discovery::Found) -> String {
    s.url.split("://").nth(1).unwrap_or(&s.url).to_string()
}

/// Ligne laissée vide : ignorée.
fn blank(h: &HeaderDraft) -> bool {
    h.name.trim().is_empty() && h.value.trim().is_empty() && h.user.trim().is_empty()
}

impl AddServer {
    /// La sorte choisie (`subsonic`, `rustmusic`…).
    pub fn kind_name(&self) -> &'static str {
        KINDS.get(self.kind).copied().unwrap_or("subsonic")
    }

    /// Le nom du type choisi (pastille de la fenêtre).
    pub fn kind_title(&self) -> String {
        kinds().into_iter().find(|k| k.0 == self.kind).map(|k| k.1).unwrap_or_default()
    }

    /// Exemple d'adresse pour le type choisi.
    pub fn address_placeholder(&self) -> &'static str {
        match self.kind_name() {
            "dlna" => "http://192.168.1.20:8200",
            "jellyfin" => "http://nas.local:8096",
            "emby" => "http://nas.local:8096",
            _ => "https://music.example.com",
        }
    }

    /// La note sous les identifiants, en deux temps.
    pub fn note_parts(&self) -> (String, String) {
        split_note(&self.note())
    }

    pub fn is_dlna(&self) -> bool {
        self.kind_name() == "dlna"
    }

    pub fn is_rustmusic(&self) -> bool {
        self.kind_name() == "rustmusic"
    }

    /// Jellyfin ou Emby : même formulaire (utilisateur, mot de passe ou clé d'API).
    pub fn jellyfin(&self) -> bool {
        self.kind_name() == "jellyfin" || self.emby()
    }

    pub fn emby(&self) -> bool {
        self.kind_name() == "emby"
    }

    /// DLNA : réseau local sans proxy, pas d'en-têtes privés.
    pub fn proxy_allowed(&self) -> bool {
        !self.is_dlna()
    }

    /// Authorization est libre (Subsonic, Emby) : Jellyfin et RustMusic y mettent leur jeton.
    pub fn basic_allowed(&self) -> bool {
        matches!(self.kind_name(), "subsonic" | "emby")
    }

    /// Les lignes de la section ; `error` : celle refusée.
    pub fn proxy_rows(&self) -> Vec<ProxyRow> {
        self.headers
            .iter()
            .enumerate()
            .map(|(i, h)| ProxyRow { i, basic: h.basic, name: h.name.clone(), value: h.value.clone(), user: h.user.clone(), error: self.bad_header == Some(i) })
            .collect()
    }

    /// « 2 en-têtes », section fermée ; vide sans en-tête.
    pub fn proxy_summary(&self) -> String {
        match self.headers.iter().filter(|h| !blank(h)).count() {
            0 => String::new(),
            n => plural::count(n, "servers.proxy_count_one", "servers.proxy_count"),
        }
    }

    /// Les en-têtes à envoyer, vérifiés ; l'erreur désigne la ligne. Lignes vides ignorées.
    pub fn header_check(&self) -> Result<Vec<HeaderEntry>, (usize, ErrorCode)> {
        if !self.proxy_allowed() {
            return Ok(Vec::new());
        }
        let mut rows = Vec::new();
        let mut entries = Vec::new();
        for (i, h) in self.headers.iter().enumerate().filter(|(_, h)| !blank(h)) {
            if h.basic {
                if h.user.trim().is_empty() || h.user.contains(':') {
                    return Err((i, ErrorCode::ProxyHeaderValue));
                }
                entries.push(HeaderEntry::basic(&h.user, &h.value));
            } else {
                entries.push(HeaderEntry::new(&h.name, &h.value));
            }
            rows.push(i);
        }
        proxy::validate(&entries, Kind::parse(self.kind_name())).map_err(|(i, code)| (rows.get(i).copied().unwrap_or(i), code))?;
        Ok(entries)
    }

    /// RustMusic Server : le champ d'adresse (aucun serveur trouvé, autre adresse demandée, ou
    /// adresse qui n'est pas celle d'un serveur trouvé).
    pub fn shows_address(&self) -> bool {
        self.manual || (!self.searching && self.rm_found.is_empty()) || (!self.url.trim().is_empty() && !self.rm_found.iter().any(|s| s.url == self.url))
    }

    /// Code d'appairage, une moitié (`first` : les cinq premières cases) : indice, caractère
    /// (tapé, ou celui de l'exemple), vide, case à remplir.
    pub fn code_cells(&self, first: bool) -> Vec<(usize, String, bool, bool)> {
        const SAMPLE: &str = "ABCDEFGHJK";
        let typed: Vec<char> = self.code.chars().filter(|c| *c != '-').collect();
        let current = typed.len().min(SAMPLE.len() - 1);
        let range = if first { 0..5 } else { 5..10 };
        range.map(|i| match typed.get(i) {
            Some(c) => (i, c.to_string(), false, i == current),
            None => (i, SAMPLE[i..=i].to_string(), true, i == current),
        }).collect()
    }

    /// Les dix caractères du code sont là.
    pub fn code_complete(&self) -> bool {
        self.code.chars().filter(|c| *c != '-').count() == 10
    }

    /// Code de double authentification, six cases : indice, chiffre (ou `0` estompé), vide,
    /// case à remplir.
    pub fn totp_cells(&self) -> Vec<(usize, String, bool, bool)> {
        let typed: Vec<char> = self.totp.chars().collect();
        let current = typed.len().min(5);
        (0..6).map(|i| match typed.get(i) {
            Some(c) => (i, c.to_string(), false, i == current),
            None => (i, "0".to_string(), true, i == current),
        }).collect()
    }

    /// Étape de la fenêtre RustMusic (1 le serveur, 2 le code) : 0 à venir, 1 en cours, 2 faite.
    pub fn rm_step(&self, n: u8) -> u8 {
        let has_url = !self.url.trim().is_empty();
        let past = self.probe.is_some() || self.challenge.is_some();
        match n {
            1 if has_url || past => 2,
            1 => 1,
            _ if self.probe.is_some() => 2,
            _ if has_url || past => 1,
            _ => 0,
        }
    }

    /// Titre et sous-titre de la seconde étape : code, identifiants ou double authentification.
    pub fn rm_step2(&self) -> (String, String) {
        if self.challenge.is_some() {
            (t("servers.totp"), t("servers.rm_step_totp_sub"))
        } else if self.pairing {
            (t("servers.pairing_code"), t("servers.rm_step_code_sub"))
        } else {
            (t("servers.rm_step_login"), t("servers.rm_step_login_sub"))
        }
    }

    /// Recherche sur le réseau : état (0 en cours, 1 trouvé, 2 rien), titre, sous-titre.
    pub fn rm_scan(&self) -> (u8, String, String) {
        if self.searching && self.rm_found.is_empty() {
            return (0, t("servers.dlna_searching"), t("servers.rm_scan_busy_sub"));
        }
        match self.rm_found.as_slice() {
            [] => (2, t("servers.rm_none_page"), t("servers.rm_scan_none_sub")),
            [s] => (1, t("servers.rm_scan_found"), format!("{} · {}", s.name, rm_found_detail(s))),
            many => (1, plural::count(many.len(), "servers.rm_scan_found_n", "servers.rm_scan_found_n"), t("servers.rm_scan_found_n_sub")),
        }
    }

    /// RustMusic Server, plusieurs profils : le choix s'affiche.
    pub fn picks_profile(&self) -> bool {
        self.is_rustmusic() && self.profils.len() > 1
    }

    /// Nombre de bibliothèques qui seront ajoutées.
    pub fn count(&self) -> usize {
        if self.is_dlna() {
            self.dlna.as_ref().map_or(0, |d| d.selected.len())
        } else {
            self.chosen.len()
        }
    }

    /// La note sous les identifiants.
    pub fn note(&self) -> String {
        if self.is_rustmusic() {
            return t(if self.pairing { "servers.pairing_note" } else { "servers.password_note_rustmusic" });
        }
        let flavor = if self.emby() { "_emby" } else if self.jellyfin() { "_jellyfin" } else { "" };
        t(&format!("servers.{}{flavor}", if self.with_key { "api_key_note" } else { "password_note" }))
    }
}

impl ServerFolders {
    /// `new_items` : les dossiers à ajouter.
    pub fn new_ids(&self) -> Vec<String> {
        match &self.dlna {
            Some(d) => d.selected.iter().map(|s| s.0.clone()).filter(|id| !self.existing.contains(id)).collect(),
            None => self.chosen.clone(),
        }
    }
}

impl Popin {
    /// Pied des fenêtres de serveur : annuler, libellé, icône, armé, occupé.
    pub fn server_form_footer(&self) -> Option<(String, String, &'static str, bool, bool)> {
        match &self.body {
            PopinBody::AddServer(f) => Some(match &f.probe {
                Some(_) => (t("servers.back"), t("servers.add_libraries").replace("{n}", &f.count().to_string()), "material-symbols:add-rounded", f.count() > 0, f.busy),
                None => (t("common.cancel"), t("servers.connect"), "material-symbols:link-rounded", true, f.busy),
            }),
            PopinBody::ServerFolders(f) => {
                let n = f.new_ids().len();
                Some((t("common.cancel"), t("servers.add_libraries").replace("{n}", &n.to_string()), "material-symbols:add-rounded", n > 0, f.busy))
            }
            _ => None,
        }
    }

    /// Connecter RustMusic Server : la fenêtre ordinaire.
    pub fn add_server(&self) -> Option<&AddServer> {
        match &self.body {
            PopinBody::AddServer(f) if f.dedicated => Some(f),
            _ => None,
        }
    }

    /// Les autres serveurs : la fenêtre en deux volets (types à gauche, formulaire à droite).
    pub fn add_server_split(&self) -> Option<&AddServer> {
        match &self.body {
            PopinBody::AddServer(f) if !f.dedicated => Some(f),
            _ => None,
        }
    }

    pub fn server_folders(&self) -> Option<&ServerFolders> {
        match &self.body {
            PopinBody::ServerFolders(f) => Some(f),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::split_note;
    use crate::controller::servers::server_form::new_form;
    use crate::helper::error::app_error::ErrorCode;
    use crate::models::servers::HeaderDraft;

    fn row(name: &str, value: &str) -> HeaderDraft {
        HeaderDraft { name: name.into(), value: value.into(), ..Default::default() }
    }

    #[test]
    fn private_headers_are_checked_row_by_row() {
        // Subsonic : lignes vides ignorées, Basic changé en Authorization.
        let mut f = new_form(1, false);
        f.headers = vec![row("", ""), row("X-Token", "abc"), HeaderDraft { basic: true, user: "david".into(), value: "pw".into(), ..Default::default() }];
        let sent = f.header_check().unwrap();
        assert_eq!(sent.iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["X-Token", "Authorization"]);
        assert_eq!(f.proxy_summary(), karbon_ui::intl::t("servers.proxy_count").replace("{n}", "2"));
        // La ligne fautive est celle du formulaire, vides comprises.
        f.headers.push(row("Host", "evil"));
        assert_eq!(f.header_check().unwrap_err(), (3, ErrorCode::ProxyHeaderReserved));
        f.headers = vec![row("", ""), HeaderDraft { basic: true, user: "a:b".into(), ..Default::default() }];
        assert_eq!(f.header_check().unwrap_err(), (1, ErrorCode::ProxyHeaderValue));
        // Jellyfin et RustMusic Server : Authorization porte déjà leur jeton.
        let mut j = new_form(2, false);
        j.headers = vec![HeaderDraft { basic: true, user: "u".into(), value: "p".into(), ..Default::default() }];
        assert!(!j.basic_allowed());
        assert_eq!(j.header_check().unwrap_err().1, ErrorCode::ProxyHeaderReserved);
        // DLNA : section absente, rien d'envoyé.
        let mut d = new_form(3, false);
        d.headers = vec![row("X-Token", "abc")];
        assert!(!d.proxy_allowed() && d.header_check().unwrap().is_empty());
    }

    #[test]
    fn a_note_puts_its_first_sentence_forward() {
        assert_eq!(split_note("Le mot de passe n'est pas enregistré : RustMusic garde une empreinte."), ("Le mot de passe n'est pas enregistré.".into(), "RustMusic garde une empreinte.".into()));
        assert_eq!(split_note("The password is not stored: RustMusic keeps a hash."), ("The password is not stored.".into(), "RustMusic keeps a hash.".into()));
        assert_eq!(split_note("La clé se crée sur le serveur. Elle évite le mot de passe."), ("La clé se crée sur le serveur.".into(), "Elle évite le mot de passe.".into()));
        assert_eq!(split_note("Sans phrase"), (String::new(), "Sans phrase".into()));
    }
}
