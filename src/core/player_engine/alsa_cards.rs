//! Cartes son ALSA, lues dans `/proc/asound/cards` : un nom de sortie enregistré par la 0.5
//! y retrouve sa carte `hw:`, même quand PipeWire ne la montre plus.

pub struct AlsaCard {
    pub index: u32,
    /// Nom lisible (« Fosi Audio K7 »).
    pub name: String,
}

impl AlsaCard {
    /// Sortie principale : périphérique 0 chez la plupart des DAC.
    pub fn hw_id(&self) -> String {
        format!("hw:{},0", self.index)
    }
}

/// Les cartes du système ; vide sans ALSA.
#[cfg(target_os = "linux")]
pub fn list() -> Vec<AlsaCard> {
    parse(&std::fs::read_to_string("/proc/asound/cards").unwrap_or_default())
}

/// « ` 2 [K7             ]: USB-Audio - Fosi Audio K7` », puis une ligne de détail.
fn parse(text: &str) -> Vec<AlsaCard> {
    text.lines()
        .filter_map(|line| {
            let (head, rest) = line.split_once("]: ")?;
            let index = head.split('[').next()?.trim().parse().ok()?;
            let (_, name) = rest.split_once(" - ")?;
            Some(AlsaCard { index, name: name.trim().to_string() })
        })
        .collect()
}

/// La carte dont le nom contient `selected`, ou l'inverse, sans tenir compte de la casse.
pub fn find<'a>(cards: &'a [AlsaCard], selected: &str) -> Option<&'a AlsaCard> {
    let selected = selected.to_lowercase();
    cards.iter().find(|card| {
        let name = card.name.to_lowercase();
        !name.is_empty() && (selected.contains(&name) || name.contains(&selected))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARDS: &str = " 0 [PCH            ]: HDA-Intel - HDA Intel PCH
                      HDA Intel PCH at 0xf7f10000 irq 31
 2 [K7             ]: USB-Audio - Fosi Audio K7
                      Fosi Audio Fosi Audio K7 at usb-0000:00:14.0-2, high speed
";

    #[test]
    fn cards_are_read_with_their_index() {
        let cards = parse(CARDS);
        let seen: Vec<_> = cards.iter().map(|c| (c.index, c.name.as_str(), c.hw_id())).collect();
        assert_eq!(seen, [(0, "HDA Intel PCH", "hw:0,0".to_string()), (2, "Fosi Audio K7", "hw:2,0".to_string())]);
        assert!(parse("--- no soundcards ---\n").is_empty());
    }

    #[test]
    fn a_saved_name_finds_its_card() {
        let cards = parse(CARDS);
        let index = |name: &str| find(&cards, name).map(|c| c.index);
        assert_eq!(index("fosi audio k7 (Fosi Audio)"), Some(2));
        assert_eq!(index("HDA Intel"), Some(0));
        assert_eq!(index("Fiio E10"), None);
    }
}
