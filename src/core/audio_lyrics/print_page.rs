//! Paroles hors de l'application : texte brut (.txt) et page HTML à imprimer.

use base64::Engine;
use std::path::Path;

/// Une ligne chantée et ses traductions.
pub type PrintLine = (String, Vec<String>);

/// Une page de paroles : en-tête facultatif, mise en forme choisie.
pub struct PrintPage<'a> {
    pub lang: &'a str,
    /// Titre de l'onglet du navigateur.
    pub doc_title: &'a str,
    pub title: Option<&'a str>,
    pub artist: Option<&'a str>,
    /// Album et année, déjà assemblés.
    pub album: Option<&'a str>,
    /// Source d'image utilisable telle quelle (`data:` ou `http`).
    pub cover: Option<&'a str>,
    pub lines: &'a [PrintLine],
    pub font_pt: u8,
    pub centered: bool,
    pub columns: u8,
    pub translations: bool,
}

/// Couplets : lignes regroupées entre deux lignes vides, sans couplet vide.
pub fn stanzas(lines: &[PrintLine]) -> Vec<Vec<&PrintLine>> {
    let mut out: Vec<Vec<&PrintLine>> = vec![Vec::new()];
    for line in lines {
        if line.0.trim().is_empty() && line.1.iter().all(|t| t.trim().is_empty()) {
            out.push(Vec::new());
        } else {
            if let Some(s) = out.last_mut() {
                s.push(line);
            }
        }
    }
    out.retain(|s| !s.is_empty());
    out
}

/// Le texte des paroles, couplets séparés d'une ligne vide.
pub fn plain_text(lines: &[PrintLine], translations: bool) -> String {
    let blocks: Vec<String> = stanzas(lines)
        .iter()
        .map(|s| {
            s.iter()
                .flat_map(|(text, tr)| std::iter::once(text.trim()).chain(tr.iter().map(|t| t.trim()).filter(move |_| translations)))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect();
    let mut text = blocks.join("\n\n");
    text.push('\n');
    text
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Pochette intégrable à la page : `data:` et `http` tels quels, un fichier lu en base64.
pub fn cover_src(cover: &str) -> Option<String> {
    if cover.starts_with("data:") || cover.starts_with("http://") || cover.starts_with("https://") {
        return Some(cover.to_string());
    }
    let bytes = std::fs::read(cover).ok()?;
    let ext = Path::new(cover).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => "image/jpeg",
    };
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

const STYLE: &str = r#"
@page { size: A4; margin: 16mm 18mm; }
* { box-sizing: border-box; }
html { -webkit-print-color-adjust: exact; print-color-adjust: exact; }
body { margin: 0; font-family: "Segoe UI", system-ui, -apple-system, "Helvetica Neue", Arial, sans-serif; color: #161616; background: #fff; }
.sheet { max-width: 210mm; margin: 0 auto; }
header { display: flex; align-items: center; gap: 7mm; padding-bottom: 6mm; margin-bottom: 7mm; border-bottom: 0.4mm solid #d8d8d8; }
header img { width: 32mm; height: 32mm; object-fit: cover; border-radius: 2mm; flex: none; }
h1 { margin: 0; font-size: 26pt; line-height: 1.1; font-weight: 800; letter-spacing: -0.01em; }
.artist { margin-top: 2mm; font-size: 15pt; font-weight: 600; color: #3a3a3a; }
.album { margin-top: 1.5mm; font-size: 11pt; color: #6b6b6b; }
.centered header { flex-direction: column; text-align: center; gap: 5mm; }
.centered .lyrics { text-align: center; }
.lyrics { line-height: 1.42; }
.cols { column-count: 2; column-gap: 12mm; }
.stanza { break-inside: avoid; margin: 0 0 0.85em; }
.line { font-weight: 500; }
.tr { font-size: 0.78em; font-style: italic; color: #6b6b6b; margin-bottom: 0.15em; }
@media screen {
  body { background: #e9e9e6; padding: 12mm 0; }
  .sheet { background: #fff; padding: 16mm 18mm; min-height: 297mm; box-shadow: 0 2mm 8mm rgba(0,0,0,.18); }
}
"#;

/// La page HTML complète ; elle ouvre la fenêtre d'impression une fois chargée.
pub fn html(page: &PrintPage) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "<!DOCTYPE html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n<title>{}</title>\n<style>{STYLE}</style>\n</head>\n",
        escape(page.lang),
        escape(page.doc_title)
    ));
    out.push_str(&format!("<body class=\"{}\">\n<div class=\"sheet\">\n", if page.centered { "centered" } else { "" }));
    let has_header = page.title.is_some() || page.artist.is_some() || page.album.is_some() || page.cover.is_some();
    if has_header {
        out.push_str("<header>\n");
        if let Some(src) = page.cover {
            out.push_str(&format!("<img src=\"{}\" alt=\"\">\n", escape(src)));
        }
        out.push_str("<div>\n");
        if let Some(t) = page.title {
            out.push_str(&format!("<h1>{}</h1>\n", escape(t)));
        }
        if let Some(a) = page.artist {
            out.push_str(&format!("<div class=\"artist\">{}</div>\n", escape(a)));
        }
        if let Some(a) = page.album {
            out.push_str(&format!("<div class=\"album\">{}</div>\n", escape(a)));
        }
        out.push_str("</div>\n</header>\n");
    }
    let cols = if page.columns > 1 { " cols" } else { "" };
    out.push_str(&format!("<main class=\"lyrics{cols}\" style=\"font-size: {}pt\">\n", page.font_pt));
    for stanza in stanzas(page.lines) {
        out.push_str("<div class=\"stanza\">\n");
        for (text, tr) in stanza {
            out.push_str(&format!("<div class=\"line\">{}</div>\n", escape(text.trim())));
            if page.translations {
                for t in tr.iter().filter(|t| !t.trim().is_empty()) {
                    out.push_str(&format!("<div class=\"tr\">{}</div>\n", escape(t.trim())));
                }
            }
        }
        out.push_str("</div>\n");
    }
    out.push_str("</main>\n</div>\n");
    out.push_str("<script>window.addEventListener('load', () => setTimeout(() => window.print(), 250));</script>\n</body>\n</html>\n");
    out
}

/// Écrit `content` dans `dir` sous `stem.ext`, ou `stem (2).ext`… si le nom est pris.
pub fn save_unique(dir: &Path, stem: &str, ext: &str, content: &str) -> std::io::Result<std::path::PathBuf> {
    std::fs::create_dir_all(dir)?;
    for i in 1.. {
        let name = if i == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({i}).{ext}") };
        let path = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                std::io::Write::write_all(&mut f, content.as_bytes())?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests;
