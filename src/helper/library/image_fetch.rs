//! Récupération des pochettes et portraits sur Deezer : une seule tâche de chaque
//! sorte à la fois, annulable, et qui distingue « rien trouvé » d'une panne passagère.

use image::imageops::FilterType;

use crate::helper::task::Task;

pub static COVER_FETCH: Task = Task::new();
pub static PORTRAIT_FETCH: Task = Task::new();

/// Image « par défaut » de Deezer (pas de vraie photo) : `/artist//…` ou le md5 vide.
pub fn is_default_image(url: &str) -> bool {
    url.contains("/artist//") || url.contains("/artist/d41d8cd98f00b204e9800998ecf8427e/")
}

/// Premier résultat d'une recherche Deezer. `Ok(None)` : rien trouvé, c'est définitif ;
/// `Err` : réseau, quota ou réponse illisible — on réessaiera plus tard.
pub async fn search_first(client: &reqwest::Client, url: &str, fields: &[&str]) -> Result<Option<String>, String> {
    let response = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("HTTP {}", response.status()));
    }
    let json: serde_json::Value = response.json().await.map_err(|e| e.to_string())?;
    if let Some(error) = json.get("error") {
        return Err(format!("Deezer : {error}"));
    }
    let first = &json["data"][0];
    Ok(fields
        .iter()
        .find_map(|f| first[*f].as_str())
        .filter(|u| !is_default_image(u))
        .map(str::to_string))
}

/// Octets d'une image distante ; `None` si le téléchargement échoue.
pub async fn download(client: &reqwest::Client, url: &str) -> Option<Vec<u8>> {
    let response = client.get(url).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    response.bytes().await.ok().map(|b| b.to_vec())
}

/// Place laissée à ce qui précède une image : une description de pochette tient dedans.
const MAX_JUNK: usize = 4096;

/// Image débarrassée des octets parasites qui précèdent sa signature. Certains éditeurs de
/// tags terminent la description d'une pochette ID3 par deux octets nuls au lieu d'un : le
/// second reste collé devant le JPEG (`00 FF D8…`), que plus aucun décodeur ne reconnaît ;
/// d'autres y laissent toute la description (#137). Sans signature trouvée dans les
/// [`MAX_JUNK`] premiers octets, l'image est rendue telle quelle.
pub fn strip_leading_junk(bytes: &[u8]) -> &[u8] {
    if is_image(bytes) {
        return bytes;
    }
    (1..bytes.len().min(MAX_JUNK))
        .find(|&start| {
            let rest = &bytes[start..];
            rest.starts_with(b"\xFF\xD8\xFF")
                || rest.starts_with(b"\x89PNG\r\n\x1A\n")
                || (rest.starts_with(b"RIFF") && rest.get(8..12) == Some(b"WEBP".as_slice()))
        })
        .map_or(bytes, |start| &bytes[start..])
}

/// Les octets commencent par la signature d'un format d'image.
fn is_image(bytes: &[u8]) -> bool {
    image::guess_format(bytes).is_ok()
}

/// Image d'une balise, sans ce qui la précède ; `None` si ce n'en est pas une.
pub fn readable_image(bytes: &[u8]) -> Option<&[u8]> {
    Some(strip_leading_junk(bytes)).filter(|image| is_image(image))
}

/// Côté le plus long gardé pour une image en pleine taille.
const MAX_SIDE: u32 = 1500;
const MAX_PIXELS: u64 = 40_000_000;
static DECODE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Réduit et réencode une image lourde (pochette embarquée de plusieurs Mo) ;
/// `None` si elle est déjà raisonnable ou si le gain est nul.
pub fn shrink_image(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 600_000 {
        return None;
    }
    // Dimensions lues dans l'en-tête : un scan géant reste tel quel au lieu d'occuper des centaines de Mo.
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    // Une image décodée à la fois : le scan en analyse huit en parallèle.
    let _guard = DECODE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let image = image::load_from_memory(bytes).ok()?;
    let image = if image.width().max(image.height()) > MAX_SIDE {
        image.resize(MAX_SIDE, MAX_SIDE, FilterType::Lanczos3)
    } else {
        image
    };
    let mut output = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut output, 88)
        .encode_image(&image.to_rgb8())
        .ok()?;
    (output.len() < bytes.len()).then_some(output)
}

#[cfg(test)]
mod tests {
    use super::{readable_image, strip_leading_junk};

    #[test]
    fn junk_before_the_signature_is_removed() {
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2];
        assert_eq!(strip_leading_junk(&jpeg), &jpeg);
        let padded = [0x00, 0xFF, 0xD8, 0xFF, 0xE0, 1, 2];
        assert_eq!(strip_leading_junk(&padded), &jpeg);
        let png = b"\0\0\x89PNG\r\n\x1A\nrest";
        assert_eq!(strip_leading_junk(png), &png[2..]);
        let unknown = [0x00, 0x01, 0x02];
        assert_eq!(strip_leading_junk(&unknown), &unknown);
    }

    #[test]
    fn a_long_description_before_the_image_is_removed() {
        let text = "Right cover, ".repeat(100);
        let jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2];
        let webp = b"RIFF\x10\0\0\0WEBPVP8 ";
        assert_eq!(readable_image(&[text.as_bytes(), &jpeg].concat()), Some(jpeg.as_slice()));
        assert_eq!(readable_image(&[text.as_bytes(), webp].concat()), Some(webp.as_slice()));
        assert_eq!(readable_image(webp), Some(webp.as_slice()));
    }

    #[test]
    fn data_without_an_image_is_refused() {
        assert_eq!(readable_image(b"Rip by someone, no picture here"), None);
        assert_eq!(readable_image(b""), None);
    }
}
