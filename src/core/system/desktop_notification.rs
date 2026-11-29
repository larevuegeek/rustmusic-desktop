//! Notification de bureau au changement de morceau : centre de notifications de Windows,
//! `org.freedesktop.Notifications` sous Linux, `osascript` sous macOS. Une seule à la fois :
//! la suivante remplace la précédente.

/// Une notification : titre, texte, image locale facultative.
pub struct Notice {
    pub title: String,
    pub body: String,
    pub image: Option<String>,
}

/// Envoie la notification ; un échec n'est que journalisé.
pub async fn show(notice: Notice) {
    if let Err(e) = platform::show(notice).await {
        log::warn!("🔔 Notification non affichée : {e}");
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::Notice;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::Win32::System::Registry::{RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ};

    /// Identifiant sous lequel Windows range les notifications de l'application.
    const AUMID: &str = "com.larevuegeek.rustmusic";

    fn escape(s: &str) -> String {
        s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
    }

    /// Une application non empaquetée doit déclarer son identifiant (nom et icône affichés)
    /// sous HKCU avant de pouvoir notifier ; réécrit à chaque lancement, sans effet sinon.
    fn register() -> Result<(), String> {
        let icon = crate::app::platform::paths::app_data_dir().join("notification-icon.png");
        if !icon.exists() {
            std::fs::write(&icon, include_bytes!("../../../icons/128x128.png")).map_err(|e| e.to_string())?;
        }
        let key_path = HSTRING::from(format!("Software\\Classes\\AppUserModelId\\{AUMID}"));
        let mut key = HKEY::default();
        unsafe {
            RegCreateKeyExW(HKEY_CURRENT_USER, PCWSTR(key_path.as_ptr()), None, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None)
                .ok()
                .map_err(|e| e.to_string())?;
            for (name, value) in [("DisplayName", "RustMusic".to_string()), ("IconUri", icon.to_string_lossy().into_owned())] {
                let wide: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
                let _ = RegSetValueExW(key, PCWSTR(HSTRING::from(name).as_ptr()), None, REG_SZ, Some(bytes));
            }
            let _ = RegCloseKey(key);
        }
        Ok(())
    }

    pub async fn show(notice: Notice) -> Result<(), String> {
        tokio::task::spawn_blocking(move || {
            static REGISTERED: std::sync::Once = std::sync::Once::new();
            REGISTERED.call_once(|| {
                if let Err(e) = register() {
                    log::warn!("🔔 Identifiant de notification non déclaré : {e}");
                }
            });
            let image = notice
                .image
                .map(|p| format!(r#"<image placement="appLogoOverride" src="{}"/>"#, escape(&format!("file:///{}", p.replace('\\', "/")))))
                .unwrap_or_default();
            let xml = format!(
                r#"<toast><visual><binding template="ToastGeneric">{image}<text>{}</text><text>{}</text></binding></visual><audio silent="true"/></toast>"#,
                escape(&notice.title),
                escape(&notice.body)
            );
            let doc = XmlDocument::new().map_err(|e| e.to_string())?;
            doc.LoadXml(&HSTRING::from(xml)).map_err(|e| e.to_string())?;
            let toast = ToastNotification::CreateToastNotification(&doc).map_err(|e| e.to_string())?;
            // Même étiquette : la nouvelle remplace l'ancienne dans le centre de notifications.
            toast.SetTag(&HSTRING::from("now-playing")).map_err(|e| e.to_string())?;
            let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(AUMID)).map_err(|e| e.to_string())?;
            notifier.Show(&toast).map_err(|e| e.to_string())
        })
        .await
        .map_err(|e| e.to_string())?
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::Notice;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Numéro de la dernière notification : la suivante la remplace.
    static LAST: AtomicU32 = AtomicU32::new(0);

    pub async fn show(notice: Notice) -> Result<(), String> {
        tokio::task::spawn_blocking(move || {
            let conn = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
            let hints: HashMap<&str, zbus::zvariant::Value> = HashMap::new();
            let icon = notice.image.unwrap_or_else(|| "rustmusic".into());
            let reply = conn
                .call_method(
                    Some("org.freedesktop.Notifications"),
                    "/org/freedesktop/Notifications",
                    Some("org.freedesktop.Notifications"),
                    "Notify",
                    &("RustMusic", LAST.load(Ordering::Relaxed), icon.as_str(), notice.title.as_str(), notice.body.as_str(), Vec::<&str>::new(), hints, 5000i32),
                )
                .map_err(|e| e.to_string())?;
            let id: u32 = reply.body().deserialize().map_err(|e| e.to_string())?;
            LAST.store(id, Ordering::Relaxed);
            Ok(())
        })
        .await
        .map_err(|e| e.to_string())?
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::Notice;

    fn quote(s: &str) -> String {
        format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
    }

    pub async fn show(notice: Notice) -> Result<(), String> {
        let script = format!("display notification {} with title {}", quote(&notice.body), quote(&notice.title));
        tokio::process::Command::new("osascript").arg("-e").arg(script).status().await.map(|_| ()).map_err(|e| e.to_string())
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
mod platform {
    pub async fn show(_: super::Notice) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    /// Affiche une vraie notification : à lancer à la main (`--ignored`).
    #[tokio::test]
    #[ignore]
    async fn shows_a_notification() {
        super::platform::show(super::Notice { title: "Test RustMusic".into(), body: "Notification de bureau".into(), image: None }).await.unwrap();
    }
}
