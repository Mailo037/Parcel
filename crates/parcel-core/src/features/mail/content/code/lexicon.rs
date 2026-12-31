//! Looks up the words of `terms`: exact ones, stems, compounds, and terms of several words.

use std::collections::HashMap;
use std::sync::LazyLock;

use super::terms::{HEADS, TERMS, Word};
use crate::features::mail::words::fold;

/// Every term is shorter, in bytes.
const MAX_WORD: usize = 64;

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
    /// "Anmeldefehlercode" has one of these in the middle.
    errors: Vec<String>,
}

pub static LEXICON: LazyLock<Lexicon> = LazyLock::new(|| {
    let mut lexicon = Lexicon {
        words: HashMap::new(),
        starts: HashMap::new(),
        phrases: HashMap::new(),
        joined: HashMap::new(),
        heads: list(HEADS).collect(),
        errors: vec![],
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
            match self.start_of(front) {
                Some(quality) if quality.is_quality() => return (Some(quality), Some(*kind)),
                _ if *kind == Word::Number => return (Some(Word::Number), None),
                _ => {}
            }
        }
        (known, None)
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
            ("mukodik", (None, None)),
            ("unicode", (None, None)),
        ] {
            assert_eq!(LEXICON.word(word), parts, "{word}");
        }
    }
}
