//! Looks up the words of `terms`: exact ones, stems, compounds, and terms of several words.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use super::terms::{CONDITIONS, FILLERS, GONE, GREETINGS, HEADS, JOINTS, TAILS, TERMS, Word};
use crate::features::mail::words::fold;

/// Every term is shorter, in bytes.
const MAX_WORD: usize = 64;
/// What says that a code is gone is shorter, together with the words between. So is the way from an "if" to the code.
const MAX_GONE: usize = 100;

/// Lower case without accents. Arabic letters that look alike and Hebrew letters at the end of a word become one.
pub fn normal(text: &str) -> String {
    let folded = fold(text);
    if folded.is_ascii() {
        return folded;
    }
    let letter = |c| match c {
        'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
        'ى' | 'ی' | 'ئ' => 'ي',
        'ة' | 'ۀ' => 'ه',
        'ک' => 'ك',
        'ؤ' => 'و',
        'ם' => 'מ',
        'ן' => 'נ',
        'ף' => 'פ',
        'ץ' => 'צ',
        'ך' => 'כ',
        other => other,
    };
    // Vowel signs and the stretching of Arabic and Hebrew are left out by most people.
    folded.chars().filter(|c| !matches!(c, '\u{64b}'..='\u{65f}' | '\u{640}' | '\u{5b0}'..='\u{5c7}')).map(letter).collect()
}

/// Scripts whose words are searched for inside longer ones.
pub fn is_joining(c: char) -> bool {
    matches!(c, '\u{590}'..='\u{6ff}' | '\u{900}'..='\u{97f}') || is_dense(c)
}

/// Those of them that need no spaces.
pub fn is_dense(c: char) -> bool {
    matches!(c, '\u{e00}'..='\u{e7f}' | '\u{3005}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}')
        || is_hangul(c)
}

pub fn is_hangul(c: char) -> bool {
    matches!(c, '\u{ac00}'..='\u{d7af}')
}

pub struct Term {
    pub text: String,
    pub word: Word,
    /// Longer words may start with it, or, in scripts that join their words, contain it.
    open: bool,
}

pub struct Lexicon {
    /// Single words that count as they are.
    words: HashMap<String, Word>,
    /// What longer words start with.
    starts: HashMap<String, Word>,
    /// Terms of several words, by the first one. The longest comes first.
    phrases: HashMap<String, Vec<Term>>,
    /// Terms of scripts that join their words, by the first letter. The longest comes first.
    joined: HashMap<char, Vec<Term>>,
    heads: Vec<(String, Word)>,
    tails: Vec<(String, Word)>,
    /// "Anmeldefehlercode" has one of these in the middle.
    errors: Vec<String>,
    gone: HashSet<String>,
    fillers: HashSet<String>,
    joints: HashSet<String>,
    conditions: HashSet<String>,
    greetings: HashSet<String>,
}

pub static LEXICON: LazyLock<Lexicon> = LazyLock::new(|| {
    let mut lexicon = Lexicon {
        words: HashMap::new(),
        starts: HashMap::new(),
        phrases: HashMap::new(),
        joined: HashMap::new(),
        heads: list(HEADS).collect(),
        tails: list(TAILS).collect(),
        errors: vec![],
        gone: GONE.iter().flat_map(|terms| set(terms)).collect(),
        fillers: set(FILLERS).collect(),
        joints: set(JOINTS).collect(),
        conditions: set(CONDITIONS).collect(),
        greetings: set(GREETINGS).collect(),
    };
    for (term, word) in list(TERMS) {
        let text = term.trim_matches(['-', '=']).to_owned();
        let Some(first) = text.chars().next() else { continue };
        if is_joining(first) {
            lexicon.joined.entry(first).or_default().push(Term { text, word, open: !term.starts_with('=') });
            continue;
        }
        let open = term.ends_with('-');
        match text.split_once(' ') {
            Some((first, _)) => {
                let first = first.to_owned();
                lexicon.phrases.entry(first).or_default().push(Term { text, word, open });
            }
            None => {
                if word == Word::Error && text.len() >= 4 {
                    lexicon.errors.push(text.clone());
                }
                let words = if open { &mut lexicon.starts } else { &mut lexicon.words };
                words.entry(text).or_insert(word);
            }
        }
    }
    for terms in lexicon.phrases.values_mut().chain(lexicon.joined.values_mut()) {
        terms.sort_by_key(|term| std::cmp::Reverse(term.text.len()));
    }
    lexicon.heads.sort_by_key(|(head, _)| std::cmp::Reverse(head.len()));
    lexicon
});

fn list(terms: &[(Word, &'static str)]) -> impl Iterator<Item = (String, Word)> {
    terms.iter().flat_map(|(word, terms)| terms.split(", ").map(|term| (normal(term), *word)))
}

fn set(terms: &'static str) -> impl Iterator<Item = String> {
    terms.split(", ").map(normal)
}

fn is_end_of_clause(c: char) -> bool {
    matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']')
}

impl Lexicon {
    /// What a single word means: itself, what it starts with, or both of its halves.
    pub fn word(&self, word: &str) -> (Option<Word>, Option<Word>) {
        let known = self.start_of(word);
        if known.is_some_and(|known| known.is_head() || known == Word::Skip)
            || self.words.get(word).is_some_and(|word| !word.is_quality())
        {
            return (known, None);
        }
        for (head, kind) in &self.heads {
            let Some(front) = word.strip_suffix(head.as_str()).filter(|front| !front.is_empty()) else { continue };
            if self.errors.iter().any(|error| front.ends_with(error.as_str())) {
                return (Some(Word::Error), Some(*kind));
            }
            match self.start_of(front).or_else(|| self.tail_of(front)) {
                Some(quality) if quality.is_quality() => return (Some(quality), Some(*kind)),
                _ if *kind == Word::Number => return (Some(Word::Number), None),
                _ => {}
            }
        }
        (known.or_else(|| self.tail_of(word)), None)
    }

    /// "Geburtstagsgutschein", also in "Geburtstagsgutscheins" and "Tischreservierungscode".
    fn tail_of(&self, word: &str) -> Option<Word> {
        let word = word.strip_suffix('s').unwrap_or(word);
        let is_tail = |tail: &str| word.strip_suffix(tail).is_some_and(|front| !front.is_empty());
        self.tails.iter().find(|(tail, _)| is_tail(tail)).map(|(_, kind)| *kind)
    }

    fn start_of(&self, word: &str) -> Option<Word> {
        if let Some(word) = self.words.get(word) {
            return Some(*word);
        }
        let mut end = word.floor_char_boundary(MAX_WORD);
        while end > 0 {
            if let Some(word) = self.starts.get(&word[..end]) {
                return Some(*word);
            }
            end = word[..end].char_indices().next_back()?.0;
        }
        None
    }

    /// Whether a code with this behind it does not work any more: "482913 ist leider abgelaufen."
    pub fn is_gone(&self, after: &str) -> bool {
        let after = after.trim_start_matches(|c: char| !c.is_alphanumeric() && (c == ')' || !is_end_of_clause(c)));
        let part = after[..after.floor_char_boundary(MAX_GONE)].split(is_end_of_clause).next().unwrap_or_default();
        // No such words have a digit, so what follows one is not worth reading.
        let part = normal(part.split_inclusive(char::is_numeric).next().unwrap_or_default());
        let words = part.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty());
        let words: Vec<&str> =
            words.take_while(|word| !self.joints.contains(*word)).filter(|word| !self.fillers.contains(*word)).collect();
        !words.is_empty() && self.gone.contains(&words.join(" "))
    }

    /// Whether what stands in front of a code makes a condition of it: "If the code 482913 has expired".
    pub fn is_condition(&self, before: &str) -> bool {
        let near = &before[before.ceil_char_boundary(before.len().saturating_sub(MAX_GONE))..];
        let part = normal(near.rsplit(is_end_of_clause).next().unwrap_or_default());
        part.split(|c: char| !c.is_alphanumeric()).any(|word| self.conditions.contains(word))
    }

    /// "Hi Ana,"
    pub fn is_greeting(&self, line: &str) -> bool {
        let first = line.split(|c: char| !c.is_alphanumeric()).find(|word| !word.is_empty());
        first.is_some_and(|first| first.len() <= MAX_WORD && self.greetings.contains(&normal(first)))
    }

    pub fn phrase(&self, first: &str, rest: &str) -> Option<&Term> {
        self.phrases.get(first)?.iter().find(|term| {
            rest.strip_prefix(term.text.as_str()).is_some_and(|after| term.open || !after.starts_with(char::is_alphanumeric))
        })
    }

    /// The longest term that starts here.
    pub fn joined(&self, rest: &str, is_start: bool) -> Option<&Term> {
        self.joined.get(&rest.chars().next()?)?.iter().find(|term| {
            rest.strip_prefix(term.text.as_str()).is_some_and(|after| term.open || is_start && !after.starts_with(is_joining))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_term_means_two_things() {
        let mut seen: HashMap<String, Word> = HashMap::new();
        let twice: Vec<String> = list(TERMS)
            .filter_map(|(term, word)| {
                let before = *seen.entry(term.clone()).or_insert(word);
                (before != word).then(|| format!("{term}: {before:?} and {word:?}"))
            })
            .collect();
        assert!(twice.is_empty(), "{}", twice.join("\n"));
    }

    #[test]
    fn long_words_are_taken_apart() {
        for (word, parts) in [
            ("bestatigungscode", (Some(Word::Confirm), Some(Word::Code))),
            ("rabattkod", (Some(Word::Sale), Some(Word::Code))),
            ("promokod", (Some(Word::Sale), Some(Word::Code))),
            ("bestellnummer", (Some(Word::Trade), Some(Word::Number))),
            ("engangslosenord", (Some(Word::Once), Some(Word::Password))),
            ("adgangskode", (Some(Word::Password), None)),
            ("kontonummer", (Some(Word::Account), Some(Word::Number))),
            ("zahlernummer", (Some(Word::Number), None)),
            ("anmeldefehlercode", (Some(Word::Error), Some(Word::Code))),
            ("anmeldecodes", (Some(Word::Sign), Some(Word::Codes))),
            // "Digit" and "digit-" are two terms.
            ("digit", (Some(Word::Digits), None)),
            ("digite", (Some(Word::Enter), None)),
            ("digitale", (Some(Word::Skip), None)),
            ("geburtstagsgutschein", (Some(Word::Sale), None)),
            ("willkommensrabattcode", (Some(Word::Sale), Some(Word::Code))),
            ("tischreservierung", (Some(Word::Trade), None)),
            ("impftermin", (Some(Word::Visit), None)),
            ("termin", (None, None)),
            // The end only counts when the start says nothing.
            ("transaktion", (Some(Word::Pay), None)),
            ("abbestellung", (Some(Word::Skip), None)),
            ("abbuchung", (Some(Word::Pay), None)),
            ("tischbuchung", (Some(Word::Trade), None)),
            ("teamoverleg", (Some(Word::Meeting), None)),
            ("overlege", (None, None)),
            ("redaktion", (None, None)),
            ("internetangebot", (None, None)),
            ("herstellercode", (Some(Word::Other), Some(Word::Code))),
            ("herstelcode", (Some(Word::Sign), Some(Word::Code))),
            ("mukodik", (None, None)),
            // These begin like the Danish and Swedish words for a meeting.
            ("mode", (None, None)),
            ("modern", (None, None)),
            ("moder", (None, None)),
            ("motel", (None, None)),
            ("telefonisch", (Some(Word::Phone), None)),
            ("unicode", (None, None)),
        ] {
            assert_eq!(LEXICON.word(word), parts, "{word}");
        }
    }
}
