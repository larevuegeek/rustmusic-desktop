//! Des tags lus dans un chemin : nom du fichier, dossier de l'album, dossier parent.
//!
//! Rien n'est écrit ici : chaque champ reçoit des propositions, la meilleure d'abord,
//! avec le morceau de chemin dont elle vient. Le dossier de la bibliothèque n'est jamais lu.

/// D'où vient une proposition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    File,
    Folder,
    Parent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hint {
    pub value: String,
    pub origin: Origin,
    /// Le nom (fichier ou dossier) d'où vient la valeur.
    pub from: String,
}

/// Les propositions de chaque champ, la meilleure d'abord.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hints {
    pub title: Vec<Hint>,
    pub artist: Vec<Hint>,
    pub album: Vec<Hint>,
    pub year: Vec<Hint>,
    pub track: Vec<Hint>,
    pub disc: Vec<Hint>,
}

impl Hints {
    /// Les propositions d'un champ de l'atelier (`FIELDS`).
    pub fn field(&self, key: &str) -> &[Hint] {
        match key {
            "title" => &self.title,
            "artist" | "album_artist" => &self.artist,
            "album" => &self.album,
            "year" => &self.year,
            "track_number" => &self.track,
            "disc_number" => &self.disc,
            _ => &[],
        }
    }

    pub fn best(&self, key: &str) -> Option<&Hint> {
        self.field(key).first()
    }
}

/// Dossiers de compilations : leur nom n'est pas un artiste.
const VARIOUS: [&str; 12] = ["bo", "ost", "va", "v.a.", "v.a", "various", "various artists", "compilation", "compilations", "soundtrack", "soundtracks", "divers"];

/// Mots de fin de nom de dossier qui disent le format, pas l'album.
const NOISE: [&str; 14] = ["flac", "mp3", "aac", "alac", "wav", "dsd", "dsf", "web", "cd", "vinyl", "lossless", "hi-res", "24bit", "16bit"];

fn is_various(s: &str) -> bool {
    VARIOUS.contains(&s.trim().to_lowercase().as_str())
}

fn is_year(s: &str) -> bool {
    let s = s.trim();
    s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit()) && (1900..2100).contains(&s.parse::<i32>().unwrap_or(0))
}

/// « (2006) », « [2006] ».
fn bracketed_year(s: &str) -> Option<String> {
    let s = s.trim();
    let inner = s.strip_prefix('(').and_then(|x| x.strip_suffix(')')).or_else(|| s.strip_prefix('[').and_then(|x| x.strip_suffix(']')))?;
    is_year(inner).then(|| inner.trim().to_string())
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Retire de la fin « - FLAC », « [FLAC] », « (320 kbps) »…
fn strip_noise(s: &str) -> String {
    let mut s = s.trim().to_string();
    loop {
        let before = s.clone();
        for (open, close) in [("(", ")"), ("[", "]")] {
            if s.ends_with(close) {
                if let Some(i) = s.rfind(open) {
                    let inner = s[i + 1..s.len() - 1].to_lowercase();
                    if NOISE.iter().any(|n| inner.contains(n)) || inner.contains("kbps") || inner.contains("kbit") {
                        s = s[..i].trim().to_string();
                    }
                }
            }
        }
        if let Some(i) = s.rfind(" - ") {
            let tail = s[i + 3..].trim().to_lowercase();
            if NOISE.contains(&tail.as_str()) {
                s = s[..i].trim().to_string();
            }
        }
        if s == before || s.is_empty() {
            return if s.is_empty() { before } else { s };
        }
    }
}

/// « CD 2 », « CD2 », « Disc 1 », « Disque 3 » : le numéro du disque.
fn disc_folder(s: &str) -> Option<String> {
    let l = s.trim().to_lowercase();
    let rest = ["cd", "disc", "disk", "disque"].iter().find_map(|p| l.strip_prefix(p))?;
    let n = rest.trim().trim_start_matches(['-', '_', '.']).trim();
    (!n.is_empty() && n.len() <= 2 && n.bytes().all(|b| b.is_ascii_digit())).then(|| n.trim_start_matches('0').to_string()).filter(|n| !n.is_empty())
}

/// Le dossier de l'album : artiste, année, album, s'il les donne.
struct AlbumDir {
    artist: Option<String>,
    year: Option<String>,
    album: String,
    /// « Artiste - Album » sans année : lecture possible, moins sûre.
    loose: Option<(String, String)>,
}

fn read_album_dir(name: &str) -> AlbumDir {
    let name = strip_noise(name);
    let parts: Vec<&str> = name.split(" - ").map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.len() >= 3 && is_year(parts[1]) {
        return AlbumDir { artist: Some(parts[0].into()), year: Some(parts[1].into()), album: strip_noise(&parts[2..].join(" - ")), loose: None };
    }
    if parts.len() >= 2 && is_year(parts[0]) {
        return AlbumDir { artist: None, year: Some(parts[0].into()), album: parts[1..].join(" - "), loose: None };
    }
    // « Album (2006) » ou « [2006] Album ».
    if let Some(i) = name.rfind(['(', '[']) {
        if let Some(y) = bracketed_year(&name[i..]) {
            let album = name[..i].trim();
            if !album.is_empty() {
                return AlbumDir { artist: None, year: Some(y), album: album.into(), loose: None };
            }
        }
    }
    if let Some(end) = name.find([')', ']']) {
        if let Some(y) = bracketed_year(&name[..=end]) {
            let album = name[end + 1..].trim().trim_start_matches(['-', ' ']).trim();
            if !album.is_empty() {
                return AlbumDir { artist: None, year: Some(y), album: album.into(), loose: None };
            }
        }
    }
    let loose = (parts.len() == 2).then(|| (parts[0].to_string(), parts[1].to_string()));
    AlbumDir { artist: None, year: None, album: name.clone(), loose }
}

/// Le nom du fichier : numéro (et disque), puis « Artiste - Titre » ou « Titre ».
struct FileName {
    track: Option<String>,
    disc: Option<String>,
    /// Le nom sans son numéro.
    rest: String,
}

fn read_file_name(stem: &str) -> FileName {
    let mut s = stem.trim().to_string();
    if !s.contains(' ') && s.contains('_') {
        s = s.replace('_', " ");
    }
    let b = s.as_bytes();
    let digits = |from: usize| b[from..].iter().take_while(|c| c.is_ascii_digit()).count();
    // « 1-02 Titre » : disque et numéro.
    let d = digits(0);
    if d == 1 && b.get(1) == Some(&b'-') {
        let t = digits(2);
        if (2..=3).contains(&t) && b.get(2 + t).is_some_and(|c| *c == b' ' || *c == b'.') {
            let rest = s[2 + t..].trim_start_matches(['.', ' ', '-', '_']).trim().to_string();
            if !rest.is_empty() {
                return FileName { disc: Some(s[..1].into()), track: Some(s[2..2 + t].trim_start_matches('0').to_string()).filter(|x| !x.is_empty()), rest };
            }
        }
    }
    // Face de vinyle « A3. » : le numéro est retiré, pas gardé.
    let side = b.first().is_some_and(|c| matches!(c.to_ascii_uppercase(), b'A'..=b'D')) && digits(1) > 0 && digits(1) <= 2 && b.get(1 + digits(1)).is_some_and(|c| *c == b'.' || *c == b' ' || *c == b'-');
    let (start, n) = if side { (1, digits(1)) } else { (0, d) };
    if n > 0 && n <= 3 {
        let after = &s[start + n..];
        let sep = after.starts_with(['.', ' ', '-', '_', ')']);
        let rest = after.trim_start_matches(['.', ' ', '-', '_', ')']).trim().to_string();
        if sep && !rest.is_empty() {
            let num = s[start..start + n].trim_start_matches('0').to_string();
            return FileName { track: (!side && !num.is_empty()).then_some(num), disc: None, rest };
        }
    }
    FileName { track: None, disc: None, rest: s.trim().to_string() }
}

fn push(list: &mut Vec<Hint>, value: &str, origin: Origin, from: &str) {
    let value = value.trim();
    if value.is_empty() || list.iter().any(|h| same(&h.value, value)) {
        return;
    }
    list.push(Hint { value: value.to_string(), origin, from: from.to_string() });
}

/// Les segments du chemin sous le dossier de la bibliothèque (le fichier en dernier).
fn segments<'a>(path: &'a str, roots: &[&str]) -> Vec<&'a str> {
    let norm = |s: &str| s.replace('\\', "/").trim_end_matches('/').to_lowercase();
    let p = norm(path);
    let skip = roots
        .iter()
        .map(|r| norm(r))
        .filter(|r| !r.is_empty() && p.starts_with(&format!("{r}/")))
        .map(|r| r.split('/').filter(|s| !s.is_empty()).count())
        .max();
    let all: Vec<&str> = path.split(['\\', '/']).filter(|s| !s.is_empty()).collect();
    match skip {
        Some(n) => all.into_iter().skip(n).collect(),
        // Sans dossier connu : le fichier et trois dossiers au plus, jamais la racine du disque.
        None => {
            let from = all.len().saturating_sub(4);
            all[from..].iter().copied().filter(|s| !s.ends_with(':')).collect()
        }
    }
}

/// Les propositions de tags d'un fichier, d'après son chemin.
pub fn read(path: &str, roots: &[&str]) -> Hints {
    let mut h = Hints::default();
    let mut seg = segments(path, roots);
    let Some(file) = seg.pop() else { return h };
    let stem = file.rsplit_once('.').map(|(s, _)| s).filter(|s| !s.is_empty()).unwrap_or(file);

    // Dossier de disque : le numéro, puis l'album au-dessus.
    if let Some(d) = seg.last().and_then(|s| disc_folder(s)) {
        let from = seg.pop().unwrap_or_default();
        push(&mut h.disc, &d, Origin::Folder, from);
    }
    let album_dir = seg.pop();
    let parent = seg.pop().filter(|p| !is_various(p));
    let dir = album_dir.map(read_album_dir);
    let various = album_dir.is_some_and(|a| dir.as_ref().and_then(|d| d.artist.as_deref()).is_some_and(is_various) || is_various(a));

    // Artiste connu par les dossiers.
    if let (Some(d), Some(from)) = (&dir, album_dir) {
        if let Some(a) = d.artist.as_deref().filter(|a| !is_various(a)) {
            push(&mut h.artist, a, Origin::Folder, from);
        }
    }
    if let Some(p) = parent {
        push(&mut h.artist, p, Origin::Parent, p);
    }

    // Le nom du fichier.
    let name = read_file_name(stem);
    if let Some(t) = &name.track {
        push(&mut h.track, t, Origin::File, file);
    }
    if let Some(d) = &name.disc {
        push(&mut h.disc, d, Origin::File, file);
    }
    let parts: Vec<&str> = name.rest.split(" - ").map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.len() >= 2 {
        let first = parts[0];
        let tail = parts[1..].join(" - ");
        if h.artist.iter().any(|a| same(&a.value, first)) {
            push(&mut h.title, &tail, Origin::File, file);
        } else if h.artist.is_empty() || various {
            // Compilation ou dossier muet : « Artiste - Titre ».
            h.artist.insert(0, Hint { value: first.to_string(), origin: Origin::File, from: file.to_string() });
            push(&mut h.title, &tail, Origin::File, file);
        } else {
            push(&mut h.title, &name.rest, Origin::File, file);
            push(&mut h.title, &tail, Origin::File, file);
            push(&mut h.artist, first, Origin::File, file);
        }
    } else {
        push(&mut h.title, &name.rest, Origin::File, file);
    }
    if name.track.is_some() || name.disc.is_some() {
        push(&mut h.title, stem, Origin::File, file);
    }

    // L'album et l'année.
    if let (Some(d), Some(from)) = (&dir, album_dir) {
        if let Some(y) = &d.year {
            push(&mut h.year, y, Origin::Folder, from);
        }
        push(&mut h.album, &d.album, Origin::Folder, from);
        if let Some((a, b)) = &d.loose {
            push(&mut h.album, b, Origin::Folder, from);
            if !is_various(a) {
                push(&mut h.artist, a, Origin::Folder, from);
            }
        }
        push(&mut h.title, &d.album, Origin::Folder, from);
    }
    h
}
