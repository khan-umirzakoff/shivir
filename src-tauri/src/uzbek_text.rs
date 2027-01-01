//! Uzbek output cleanup, the rules Kotib applies before every paste
//! (`references/kotib/src/text_format.swift:23-125`, MIT; our own code, with
//! Kotib's test vectors from `tests/test_text_format.swift:20-56`):
//! 1. collapse Whisper's phrase loops: a 1–6 word phrase repeated 4+ times in
//!    a row stays once ("oʻzbekiston respublikasi" ×15 → once);
//! 2. unify apostrophes: ʻ (U+02BB) after o/g, ʼ (U+02BC) elsewhere.

use crate::settings::UzbekAlphabet;

const PHRASE_MAX_WORDS: usize = 6;
const MIN_REPEATS: usize = 4;
/// The apostrophe forms Whisper mixes.
const APOSTROPHES: [char; 7] = [
    '\'', '\u{2018}', '\u{2019}', '`', '\u{00B4}', '\u{02BB}', '\u{02BC}',
];

/// Both rules, loops first (as Kotib's `matnniTayyorla`).
pub fn clean(text: &str) -> String {
    unify_apostrophes(&collapse_phrase_loops(text))
}

/// Writes Uzbek Latin text in the chosen alphabet, whichever one the model used:
/// the official `sh ch oʻ gʻ` or the new `ş ç ö ğ`.
/// shortcut: by letters alone, so the new alphabet also rewrites English words
/// ("Photoshop" -> "Photoşop") from models that write `sh`.
pub fn to_alphabet(text: &str, alphabet: UzbekAlphabet) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + text.len() / 8);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        i += 1;
        match alphabet {
            UzbekAlphabet::Official => {
                let (letter, second) = match c {
                    'ş' => ('s', 'h'),
                    'Ş' => ('S', 'h'),
                    'ç' => ('c', 'h'),
                    'Ç' => ('C', 'h'),
                    'ö' => ('o', '\u{02BB}'),
                    'Ö' => ('O', '\u{02BB}'),
                    'ğ' => ('g', '\u{02BB}'),
                    'Ğ' => ('G', '\u{02BB}'),
                    _ => {
                        out.push(c);
                        continue;
                    }
                };
                // "ŞAHAR" -> "SHAHAR", "Şahar" -> "Shahar", "TOŞ" -> "TOSH".
                let previous = i.checked_sub(2).map(|p| chars[p]);
                let in_capitals = c.is_uppercase()
                    && match next.filter(|n| n.is_alphabetic()) {
                        Some(next) => next.is_uppercase(),
                        None => previous.is_some_and(char::is_uppercase),
                    };
                out.push(letter);
                out.push(if in_capitals {
                    second.to_ascii_uppercase()
                } else {
                    second
                });
            }
            UzbekAlphabet::New => {
                let joined = match (c, next) {
                    ('s', Some('h')) => Some('ş'),
                    ('S', Some('h' | 'H')) => Some('Ş'),
                    ('c', Some('h')) => Some('ç'),
                    ('C', Some('h' | 'H')) => Some('Ç'),
                    ('o', Some(a)) if APOSTROPHES.contains(&a) => Some('ö'),
                    ('O', Some(a)) if APOSTROPHES.contains(&a) => Some('Ö'),
                    ('g', Some(a)) if APOSTROPHES.contains(&a) => Some('ğ'),
                    ('G', Some(a)) if APOSTROPHES.contains(&a) => Some('Ğ'),
                    _ => None,
                };
                i += usize::from(joined.is_some());
                out.push(joined.unwrap_or(c));
            }
        }
    }
    out
}

/// Words are split on ASCII spaces and compared exactly. Text without a loop
/// comes back unchanged (double spaces too); with one, it is rejoined with
/// single spaces.
fn collapse_phrase_loops(text: &str) -> String {
    let words: Vec<&str> = text.split(' ').filter(|w| !w.is_empty()).collect();
    let mut kept: Vec<&str> = Vec::with_capacity(words.len());
    let mut collapsed = false;
    let mut i = 0;
    while i < words.len() {
        let looped = (1..=PHRASE_MAX_WORDS)
            .take_while(|k| i + k * MIN_REPEATS <= words.len())
            .find_map(|k| {
                let mut times = 1;
                while i + (times + 1) * k <= words.len()
                    && words[i + times * k..i + (times + 1) * k] == words[i..i + k]
                {
                    times += 1;
                }
                (times >= MIN_REPEATS).then_some((k, times))
            });
        match looped {
            Some((k, times)) => {
                kept.extend_from_slice(&words[i..i + k]);
                i += times * k;
                collapsed = true;
            }
            None => {
                kept.push(words[i]);
                i += 1;
            }
        }
    }
    if collapsed {
        kept.join(" ")
    } else {
        text.to_string()
    }
}

fn unify_apostrophes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut previous = None;
    for c in text.chars() {
        if APOSTROPHES.contains(&c) {
            let after_o_or_g = matches!(previous, Some('o' | 'O' | 'g' | 'G'));
            out.push(if after_o_or_g { '\u{02BB}' } else { '\u{02BC}' });
        } else {
            out.push(c);
        }
        previous = Some(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_either_alphabet() {
        for (official, new) in [
            ("tushunarli, eshitib turibman", "tuşunarli, eşitib turibman"),
            ("Zoʻr yechim, gʻoya", "Zör yeçim, ğoya"),
            ("SHAHAR Shahar TOSH", "ŞAHAR Şahar TOŞ"),
            ("Oʻzbekiston CHOʻL", "Özbekiston ÇÖL"),
            ("maʼno, sahro, acc", "maʼno, sahro, acc"),
        ] {
            assert_eq!(to_alphabet(new, UzbekAlphabet::Official), official);
            assert_eq!(to_alphabet(official, UzbekAlphabet::New), new);
            // Text already in the chosen alphabet stays as it is.
            assert_eq!(to_alphabet(official, UzbekAlphabet::Official), official);
            assert_eq!(to_alphabet(new, UzbekAlphabet::New), new);
        }
        // Every apostrophe Whisper mixes.
        assert_eq!(to_alphabet("o'g`il", UzbekAlphabet::New), "öğil");
    }

    #[test]
    fn collapses_loops_like_kotib() {
        let cases = [
            (
                "bu oʻzbekiston respublikasi oʻzbekiston respublikasi oʻzbekiston respublikasi oʻzbekiston respublikasi oʻzbekiston respublikasi oʻzbekiston respublikasi",
                "bu oʻzbekiston respublikasi",
            ),
            (
                "qaynon shirin toʻla toʻla toʻla toʻla toʻla toʻla toʻla toʻla",
                "qaynon shirin toʻla",
            ),
            (
                "oʻn toʻrt yuz ellik ming toʻrt yuz ellik ming toʻrt yuz ellik ming toʻrt yuz ellik ming oʻn olti",
                "oʻn toʻrt yuz ellik ming oʻn olti",
            ),
            ("ha ha ha keldik", "ha ha ha keldik"),
            ("toʻla toʻla idish", "toʻla toʻla idish"),
            ("Salom,  dunyo!  Bugun", "Salom,  dunyo!  Bugun"),
            ("ha ha ha ha.", "ha ha ha ha."),
            ("", ""),
        ];
        for (input, expected) in cases {
            assert_eq!(collapse_phrase_loops(input), expected, "{input}");
        }
    }

    #[test]
    fn unifies_apostrophes_like_kotib() {
        let cases = [
            ("o'zbek", "oʻzbek"),
            ("g`alaba", "gʻalaba"),
            ("o´zbek", "oʻzbek"),
            ("ma'no", "maʼno"),
            ("o'zbek ma'nosi", "oʻzbek maʼnosi"),
            ("oʻzbek gʻalaba maʼno", "oʻzbek gʻalaba maʼno"),
            ("O\u{2019}zbekiston", "Oʻzbekiston"),
        ];
        for (input, expected) in cases {
            assert_eq!(unify_apostrophes(input), expected, "{input}");
        }
    }

    #[test]
    fn clean_collapses_before_unifying() {
        assert_eq!(clean("men o'zbek o'zbek o'zbek o'zbek"), "men oʻzbek");
    }
}
