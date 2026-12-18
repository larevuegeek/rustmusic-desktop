//! Placement d'un tag ID3v2 dans un fichier MP3.
//!
//! # Ce que le conteneur MP3 impose
//! Rien, ou presque : le tag ID3v2 se pose **avant** le flux audio, sans que
//! rien ailleurs ne référence sa taille ni sa position. Remplacer le tag revient
//! donc à recomposer le fichier « nouveau tag + audio inchangé ». C'est le
//! conteneur le plus simple des trois — le DSF, lui, inscrit la position et la
//! taille de son chunk ID3 dans son en-tête.
//!
//! # Les tags de fin de fichier
//! Un ID3v1 ou un bloc APE peut suivre l'audio, et beaucoup de lecteurs le lisent. On ne le
//! supprime pas, on l'accorde au nouvel ID3v2 : voir `tail_tags`.

use std::fs;
use std::path::Path;

use crate::core::audio_metadata::injector::atomic_write;
use crate::core::audio_metadata::injector::edit::TagEdit;
use crate::core::audio_metadata::injector::id3v2_writer;
use crate::core::audio_metadata::injector::injector::InjectError;
use crate::core::audio_metadata::injector::tail_tags::TailTags;
use crate::core::audio_metadata::tag_format::id3v2;
use crate::entity::audio::audio_tags::AudioTags;

/// Applique `edit` au fichier MP3 `path`.
pub fn apply(path: &Path, edit: &TagEdit) -> Result<(), InjectError> {
    let data = fs::read(path)?;

    let tag_len = id3v2_writer::tag_len(&data);
    let existing = (tag_len > 0).then(|| &data[..tag_len]);

    let tail = TailTags::read(&data[tag_len..]);
    let tail_start = data.len() - tail.len();
    let head = existing.map_or_else(AudioTags::new, values_of);
    let full_edit = tail.complete(edit, &head);

    // Chemin rapide : si le nouveau tag tient dans la place déjà réservée, on
    // l'écrit par-dessus l'ancien et l'audio n'est jamais recopié. Mesuré à
    // vingt-trois fois plus rapide sur un fichier de 34 Mo via un partage
    // réseau — voir `atomic_write::write_in_place`.
    let sized = if tag_len > 0 { id3v2_writer::rewrite_sized(existing, &full_edit, tag_len)? } else { None };
    let in_place = sized.is_some();
    let new_tag = match sized {
        Some(tag) => tag,
        None => id3v2_writer::rewrite(existing, &full_edit)?,
    };
    let new_tail = tail.rewritten(edit, &values_of(&new_tag));

    if in_place && new_tail.len() == data.len() - tail_start {
        atomic_write::write_in_place(path, 0, &new_tag)?;
        if !new_tail.is_empty() {
            atomic_write::write_in_place(path, tail_start as u64, &new_tail)?;
        }
        log::info!("🏷  Tags MP3 réécrits sur place : {}", path.display());
        return Ok(());
    }

    let out = [new_tag.as_slice(), &data[tag_len..tail_start], &new_tail].concat();
    atomic_write::replace_file(path, &out)?;

    log::info!(
        "🏷  Tags MP3 réécrits : {} (tag {} → {} octets)",
        path.display(),
        tag_len,
        new_tag.len()
    );
    Ok(())
}

fn values_of(tag: &[u8]) -> AudioTags {
    id3v2::parse(tag).map_or_else(|_| AudioTags::new(), |parsed| id3v2::to_audio_tags(&parsed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::audio_metadata::injector::edit::FieldEdit;
    use crate::core::audio_metadata::tag_format::id3v2;

    /// Une trame MP3 plausible : de quoi vérifier que l'audio n'est pas touché.
    /// Le contenu importe peu, seule son intégrité compte.
    const FAKE_AUDIO: &[u8] = &[
        0xFF, 0xFB, 0x90, 0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88,
    ];

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("rustmusic-mp3-{tag}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn set_title(value: &str) -> TagEdit {
        TagEdit {
            title: FieldEdit::Set(value.to_string()),
            ..Default::default()
        }
    }

    fn read_title(path: &Path) -> Option<String> {
        let data = fs::read(path).unwrap();
        let len = id3v2_writer::tag_len(&data);
        let tag = id3v2::parse(&data[..len]).unwrap();
        id3v2::to_audio_tags(&tag).title
    }

    #[test]
    fn adds_a_tag_to_a_file_that_had_none() {
        let dir = temp_dir("untagged");
        let file = dir.join("piste.mp3");
        fs::write(&file, FAKE_AUDIO).unwrap();

        apply(&file, &set_title("Starman")).unwrap();

        assert_eq!(read_title(&file).as_deref(), Some("Starman"));
        // L'audio doit se retrouver intact juste après le tag.
        let data = fs::read(&file).unwrap();
        let len = id3v2_writer::tag_len(&data);
        assert_eq!(&data[len..], FAKE_AUDIO);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn replaces_an_existing_tag_without_stacking() {
        let dir = temp_dir("existing");
        let file = dir.join("piste.mp3");
        fs::write(&file, FAKE_AUDIO).unwrap();

        apply(&file, &set_title("Version 1")).unwrap();
        let after_first = fs::read(&file).unwrap().len();
        apply(&file, &set_title("Version 2")).unwrap();
        let after_second = fs::read(&file).unwrap().len();

        assert_eq!(read_title(&file).as_deref(), Some("Version 2"));
        // Un tag empilé ferait grossir le fichier à chaque édition.
        assert_eq!(after_first, after_second, "le tag s'est empilé");

        let data = fs::read(&file).unwrap();
        let len = id3v2_writer::tag_len(&data);
        assert_eq!(&data[len..], FAKE_AUDIO, "l'audio a bougé");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_a_trailing_id3v1_block_in_sync() {
        // Régression : un ID3v1 laissé tel quel continue d'être remonté par
        // certains lecteurs et masque la modification — l'édition semble alors
        // « ne pas s'enregistrer ».
        let dir = temp_dir("id3v1");
        let file = dir.join("piste.mp3");
        let mut content = FAKE_AUDIO.to_vec();
        let mut v1 = vec![0u8; 128];
        v1[0..3].copy_from_slice(b"TAG");
        v1[3..8].copy_from_slice(b"Vieux"); // ancien titre
        v1[97..104].copy_from_slice(b"HQRap.R"); // ancien commentaire
        content.extend_from_slice(&v1);
        fs::write(&file, &content).unwrap();

        apply(
            &file,
            &TagEdit {
                title: FieldEdit::Set("Ashes to Ashes".into()),
                comment: FieldEdit::Set("test".into()),
                ..Default::default()
            },
        )
        .unwrap();

        let data = fs::read(&file).unwrap();
        let v1 = &data[data.len() - 128..];
        assert_eq!(&v1[..3], b"TAG", "le bloc ID3v1 a disparu");

        let title: String = v1[3..33].iter().take_while(|&&b| b != 0).map(|&b| b as char).collect();
        let comment: String = v1[97..127].iter().take_while(|&&b| b != 0).map(|&b| b as char).collect();
        assert_eq!(title, "Ashes to Ashes");
        assert_eq!(comment, "test", "l'ancien commentaire ID3v1 a survécu");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_second_edit_is_written_in_place() {
        // Même garantie qu'en FLAC : la seconde écriture tient dans le
        // remplissage posé par la première, donc l'audio ne bouge pas.
        let dir = temp_dir("in-place");
        let file = dir.join("piste.mp3");
        fs::write(&file, FAKE_AUDIO).unwrap();

        apply(&file, &set_title("Premier")).unwrap();
        let after_first = fs::metadata(&file).unwrap().len();

        apply(&file, &set_title("Second titre nettement plus long")).unwrap();

        assert_eq!(
            fs::metadata(&file).unwrap().len(),
            after_first,
            "la taille a changé : l'audio a été décalé"
        );
        let data = fs::read(&file).unwrap();
        let len = id3v2_writer::tag_len(&data);
        assert_eq!(&data[len..], FAKE_AUDIO, "l'audio a bougé");
        assert_eq!(read_title(&file).as_deref(), Some("Second titre nettement plus long"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_edit_leaves_the_file_byte_for_byte_identical() {
        let dir = temp_dir("noop");
        let file = dir.join("piste.mp3");
        fs::write(&file, FAKE_AUDIO).unwrap();

        // Passe par le routeur, seul endroit qui court-circuite les éditions
        // vides — le conteneur, lui, réécrirait pour rien.
        crate::core::audio_metadata::injector::injector::apply(&file, &TagEdit::default())
            .unwrap();

        assert_eq!(fs::read(&file).unwrap(), FAKE_AUDIO);
        let _ = fs::remove_dir_all(&dir);
    }
}
