// Parse un fichier LRC en lignes timecodées (standard & Enhanced LRC <mm:ss.cs>).
// Format supporté : [mm:ss.cs]Texte de la ligne
// Format enrichi : [mm:ss.cs]<mm:ss.cs>Mot <mm:ss.cs>mot
// Plusieurs timestamps sur la même ligne (paroles répétées) → une entrée par timestamp.
//
// Tags de métadonnées supportés (ignorés mais pas en erreur) :
// [ti:Titre], [ar:Artiste], [al:Album], [length:mm:ss], [offset:+/-N]
// [offset:N] est appliqué globalement (en ms).

export type LrcWord = {
    /** Timestamp de début du mot en millisecondes */
    timeMs: number;
    /** Explicit closing timestamp if present in Enhanced LRC */
    endMs?: number;
    /** Texte du mot */
    text: string;
};

export type LrcLine = {
    /** Timestamp en millisecondes depuis le début */
    timeMs: number;
    /** Texte de la ligne (sans timestamps ni balises mot) */
    text: string;
    /** Horodatages Enhanced LRC par mot, si présents */
    words?: LrcWord[];
};

const TIMESTAMP_RE = /\[(\d+):(\d+)(?:[.:](\d+))?\]/g;
const WORD_TAG_RE = /<(\d+):(\d+)(?:[.:](\d+))?>/g;
const META_RE = /^\[(ti|ar|al|au|length|by|re|ve):/i;
const OFFSET_RE = /^\[offset:\s*([+-]?\d+)\s*\]/i;

function toMs(minutesStr: string, secondsStr: string, fractionStr?: string): number {
    const minutes = parseInt(minutesStr, 10);
    const seconds = parseInt(secondsStr, 10);
    const fraction = fractionStr ?? '0';
    // [mm:ss.cs] (centisecondes) ou [mm:ss.SSS] (millisecondes)
    const fractionMs = fraction.length === 3
        ? parseInt(fraction, 10)
        : parseInt(fraction.padEnd(2, '0').slice(0, 2), 10) * 10;
    return minutes * 60_000 + seconds * 1000 + fractionMs;
}

function parseEnhancedWords(rawText: string, offsetMs: number): { cleanText: string; words?: LrcWord[] } {
    const tagMatches = [...rawText.matchAll(WORD_TAG_RE)];
    if (tagMatches.length === 0) {
        return { cleanText: rawText.trim() };
    }

    const words: LrcWord[] = [];
    for (let i = 0; i < tagMatches.length; i++) {
        const m = tagMatches[i];
        const start = (m.index ?? 0) + m[0].length;
        const end = i + 1 < tagMatches.length ? (tagMatches[i + 1].index ?? rawText.length) : rawText.length;
        const segment = rawText.slice(start, end).trim();
        // If a tag precedes empty whitespace/EOL, treat it as an explicit closing endMs for the previous word
        const tagMs = Math.max(0, toMs(m[1], m[2], m[3]) - offsetMs);
        if (!segment) {
            const prev = words[words.length - 1];
            if (prev && prev.endMs === undefined && tagMs > prev.timeMs) {
                prev.endMs = tagMs;
            }
            continue;
        }

        const nextTagMs =
            i + 1 < tagMatches.length
                ? Math.max(0, toMs(tagMatches[i + 1][1], tagMatches[i + 1][2], tagMatches[i + 1][3]) - offsetMs)
                : undefined;

        // If a single timestamp covers multiple space-separated words, keep timing natural
        const parts = segment.split(/\s+/).filter(Boolean);
        for (let p = 0; p < parts.length; p++) {
            const wordStart = timeForPart(tagMs, p, parts.length, nextTagMs);
            const wordEnd =
                p + 1 < parts.length
                    ? timeForPart(tagMs, p + 1, parts.length, nextTagMs)
                    : nextTagMs !== undefined && nextTagMs > wordStart
                        ? nextTagMs
                        : undefined;
            words.push({
                timeMs: wordStart,
                ...(wordEnd !== undefined ? { endMs: wordEnd } : {}),
                text: parts[p],
            });
        }
    }

    const cleanText = rawText.replace(WORD_TAG_RE, '').replace(/\s+/g, ' ').trim();
    return { cleanText, words: words.length > 0 ? words : undefined };
}

function timeForPart(groupStartMs: number, partIdx: number, count: number, groupEndMs?: number): number {
    if (partIdx === 0) return groupStartMs;
    if (groupEndMs !== undefined && groupEndMs > groupStartMs) {
        return Math.round(groupStartMs + ((groupEndMs - groupStartMs) * partIdx) / count);
    }
    return groupStartMs + partIdx * 180;
}

/**
 * Parse un texte LRC complet en lignes triées par timestamp ascendant.
 * Les lignes vides ou purement métadonnées sont ignorées.
 */
export function parseLrc(content: string): LrcLine[] {
    if (!content) return [];

    let offsetMs = 0;
    const lines: LrcLine[] = [];

    for (const rawLine of content.split(/\r?\n/)) {
        const line = rawLine.trim();
        if (!line) continue;

        // Métadonnée [offset:N] → on capture
        const offsetMatch = line.match(OFFSET_RE);
        if (offsetMatch) {
            offsetMs = parseInt(offsetMatch[1], 10) || 0;
            continue;
        }

        // Autres métadonnées [ti:…] etc. → ignorées
        if (META_RE.test(line)) continue;

        // Extraire tous les timestamps de la ligne
        const matches = [...line.matchAll(TIMESTAMP_RE)];
        if (matches.length === 0) continue;

        // Texte = ce qui suit le dernier timestamp
        const lastMatch = matches[matches.length - 1];
        const lastIdx = (lastMatch.index ?? 0) + lastMatch[0].length;
        const rawText = line.slice(lastIdx).trim();
        const { cleanText, words } = parseEnhancedWords(rawText, offsetMs);

        for (const m of matches) {
            // Standard LRC spec: positive [offset:+500] shifts lyrics EARLIER (-500ms);
            // negative [offset:-500] shifts lyrics LATER (+500ms).
            const timeMs = Math.max(0, toMs(m[1], m[2], m[3]) - offsetMs);
            lines.push({
                timeMs,
                text: cleanText,
                ...(words ? { words } : {}),
            });
        }
    }

    // Trier par timestamp (au cas où le LRC est mal ordonné)
    lines.sort((a, b) => a.timeMs - b.timeMs);

    return lines;
}

/**
 * Retourne les mots horodatés d'une ligne : utilise Enhanced LRC si présent,
 * sinon répartit la durée de la ligne proportionnellement à la longueur des mots.
 */
export function computeLineWords(
    line: LrcLine,
    nextLineTimeMs: number | null,
    fallbackDurationMs = 3200,
): LrcWord[] {
    if (line.words && line.words.length > 0) return line.words;

    const parts = line.text.trim().split(/\s+/).filter(Boolean);
    if (parts.length === 0) return [];

    const rawWindow =
        nextLineTimeMs !== null && nextLineTimeMs > line.timeMs
            ? nextLineTimeMs - line.timeMs
            : fallbackDurationMs;
    const windowMs = Math.max(600, Math.min(rawWindow, 12_000));

    // Tiny baseline weight keeps short words readable while favoring longer words
    const weights = parts.map((w) => Math.max(1, [...w].length) + 1.2);
    const totalWeight = weights.reduce((acc, w) => acc + w, 0);

    let cursor = line.timeMs;
    return parts.map((text, idx) => {
        const word = { timeMs: cursor, text };
        cursor += (weights[idx] / totalWeight) * windowMs;
        return word;
    });
}

/**
 * Computes strict [0, 1] linear progress for a real Enhanced LRC word token.
 * Returns 0 before startMs and 1 at/after endMs (zero anticipation).
 */
export function computeEnhancedWordProgress(
    words: LrcWord[],
    wordIndex: number,
    effectiveMs: number,
    nextLineTimeMs: number | null,
): number {
    const word = words[wordIndex];
    if (!word) return 0;
    const startMs = word.timeMs;
    if (effectiveMs < startMs) return 0;
    const endMs =
        word.endMs !== undefined && word.endMs > startMs
            ? word.endMs
            : wordIndex + 1 < words.length
                ? words[wordIndex + 1].timeMs
                : nextLineTimeMs !== null && nextLineTimeMs > startMs
                    ? nextLineTimeMs
                    : startMs + 500;
    if (endMs <= startMs) return 1;
    if (effectiveMs >= endMs) return 1;
    return Math.max(0, Math.min(1, (effectiveMs - startMs) / (endMs - startMs)));
}

/**
 * Retourne l'index du mot actif dans une ligne horodatée.
 */
export function findActiveWordIndex(words: LrcWord[], currentMs: number): number {
    if (words.length === 0) return -1;
    let active = -1;
    for (let i = 0; i < words.length; i++) {
        if (words[i].timeMs <= currentMs) active = i;
        else break;
    }
    return active;
}

/**
 * Retourne l'index de la ligne active pour un timestamp donné.
 * -1 si aucune ligne n'a encore commencé.
 */
export function findActiveLineIndex(lines: LrcLine[], currentMs: number): number {
    if (lines.length === 0) return -1;

    // Recherche binaire : on cherche la dernière ligne dont timeMs <= currentMs
    let lo = 0;
    let hi = lines.length - 1;
    let result = -1;

    while (lo <= hi) {
        const mid = (lo + hi) >>> 1;
        if (lines[mid].timeMs <= currentMs) {
            result = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }

    return result;
}
