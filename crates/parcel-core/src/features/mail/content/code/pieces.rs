//! Cuts a sentence into pieces: words that mean something, numbers, marks and everything else.

use super::lexicon::{LEXICON, is_dense, is_hangul, is_joining, normal};
use super::shape::{self, Candidate, Shape, Token, digit};
use super::terms::{ACCENTED, AFTER_MA, Word};
use crate::features::mail::content::text::is_padding;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Colon,
    Dash,
    Comma,
    Stop,
    /// `[` and `]`, in which trackers put the number of a ticket.
    Square,
    /// Other brackets, quotes and everything else.
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Figure {
    Little,
    /// `12:30`
    Clock,
    Other,
}

/// How an unknown word is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Small,
    Capital,
    /// Up to five capital letters, as in "CA 94107".
    Short,
    /// Only capital letters.
    Loud,
    /// Certainly a name: `kite.example`, or a Latin word in a Korean sentence.
    Name,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    Known(Word),
    Unknown(Look),
    Candidate,
    Figure(Figure),
    Mark(Mark),
}

#[derive(Debug, Clone, Copy)]
pub struct Placed {
    pub piece: Piece,
    /// Where it is in the text, in bytes.
    pub start: usize,
    pub end: usize,
}

/// A sentence in pieces.
#[derive(Debug, Default)]
pub struct Pieces {
    pub all: Vec<Placed>,
    /// With the number of their piece.
    pub candidates: Vec<(usize, Candidate)>,
}

impl Pieces {
    fn add(&mut self, piece: Piece, start: usize, end: usize) {
        let piece = if piece == Piece::Known(Word::Skip) { Piece::Unknown(Look::Small) } else { piece };
        self.all.push(Placed { piece, start, end });
    }
}

/// Brings text into one form: single spaces, digits and signs of ASCII, nothing invisible.
pub fn clean(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for c in text.chars() {
        let c = match c {
            c if c.is_whitespace() || c.is_control() => {
                gap = true;
                continue;
            }
            // The wide ones have their space inside: "是482913，10分钟内".
            '，' | '：' | '；' => {
                out.push(if c == '：' { ':' } else { ',' });
                gap = true;
                continue;
            }
            // "n° 482913"
            '°' | 'º' if !gap && out.ends_with(['n', 'N']) => {
                out.push('o');
                gap = true;
                continue;
            }
            c if is_padding(c) => continue,
            '‐' | '‑' | '‒' | '–' | '−' => '-',
            '’' | 'ʼ' | '`' | '´' => '\'',
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(u32::from(c) - 0xfee0).unwrap_or(c),
            c => digit(c).unwrap_or(c),
        };
        if gap && !out.is_empty() {
            out.push(' ');
        }
        gap = false;
        out.push(c);
    }
    out
}

fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || is_joining(c) || matches!(c, '\u{300}'..='\u{36f}')
}

/// `kite.co.example`. "End.Then" only lacks a space.
fn is_host(chunk: &str) -> bool {
    let is_label = |label: &str| label.len() >= 2 && label.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    let ends_well = |end: &str| end.len() <= 7 && end.bytes().all(|byte| byte.is_ascii_lowercase());
    chunk.rsplit_once('.').is_some_and(|(start, end)| {
        ends_well(end) && start.contains(|c: char| c.is_ascii_alphabetic()) && chunk.split('.').all(is_label)
    })
}

/// A word of the text, and where it stands in the folded text.
struct Raw {
    placed: Placed,
    plain: (usize, usize),
}

pub struct Reader<'t> {
    text: &'t str,
    /// Written in letters that are not Latin.
    is_foreign: bool,
    /// The folded text, with a space for every hyphen inside a word, so that terms of several words can be found.
    plain: String,
    raw: Vec<Raw>,
    out: Pieces,
}

impl<'t> Reader<'t> {
    pub fn new(text: &'t str) -> Self {
        let is_foreign = !text.is_ascii() && text.chars().any(|c| is_joining(c) || matches!(c, '\u{370}'..='\u{52f}'));
        Self { text, is_foreign, plain: String::with_capacity(text.len()), raw: vec![], out: Pieces::default() }
    }

    pub fn read(mut self) -> Pieces {
        let mut candidates = vec![];
        let mut at = 0;
        while let Some(c) = self.text[at..].chars().next() {
            if c == ' ' {
                self.plain.push(' ');
                at += 1;
                continue;
            }
            let is_chunk = c.is_ascii() && !self.text[..at].ends_with(|c: char| c.is_ascii() && c != ' ');
            let end = if let Some(end) = is_chunk.then(|| self.web_address(at)).flatten() {
                self.push(Piece::Unknown(Look::Name), at, end);
                end
            } else if c.is_ascii_alphanumeric()
                && let Some((token, end)) = shape::read(self.text, at)
            {
                if !self.is_word(&token, at, end) {
                    self.token(token, at, end, &mut candidates);
                    at = end;
                    continue;
                }
                self.next_word(at)
            } else if is_letter(c) {
                self.next_word(at)
            } else {
                self.mark(c, at)
            };
            at = end;
        }
        self.classify();
        let place = |start: usize| self.out.all.binary_search_by_key(&start, |placed| placed.start).ok();
        self.out.candidates = candidates.into_iter().filter_map(|(start, candidate)| Some((place(start)?, candidate))).collect();
        self.out
    }

    fn push(&mut self, piece: Piece, start: usize, end: usize) {
        let from = self.plain.len();
        if matches!(piece, Piece::Candidate | Piece::Figure(_)) {
            self.plain.push_str(&self.text[start..end]);
        } else {
            // Nothing is found across it.
            self.plain.push('|');
        }
        self.raw.push(Raw { placed: Placed { piece, start, end }, plain: (from, self.plain.len()) });
    }

    /// The end of a web or mail address, or of the name of a file.
    fn web_address(&self, at: usize) -> Option<usize> {
        let rest = &self.text[at..];
        let end = rest.find(|c: char| c == ' ' || !c.is_ascii()).unwrap_or(rest.len());
        let chunk = rest[..end].trim_end_matches(['.', ',', ')', '>', ']', '"', ':', ';', '!', '\'']);
        let has_path = || {
            chunk.split_once('/').is_some_and(|(host, _)| host.contains('.') && host.contains(|c: char| c.is_ascii_alphabetic()))
        };
        // "&code=482913" can be the second line of a long address.
        let has_query = || chunk.contains('=') && chunk.contains(['&', '?']);
        let is_web = chunk.contains("://") || chunk.contains("www.") || chunk.contains('@') || has_path() || has_query();
        (is_web || is_host(chunk)).then_some(at + chunk.len())
    }

    /// "LOG-OUT" has the looks of a code and is none.
    fn is_word(&self, token: &Token, at: usize, end: usize) -> bool {
        // "SMS-TAN" is the usual German name of a code. A lone "tan" is a colour, so the lexicon does not have it.
        let is_part = |part: &str| matches!(part, "TAN" | "SMS" | "APP" | "PDF") || LEXICON.word(&normal(part)).0.is_some();
        let is_known = || self.text[at..end].split('-').any(is_part);
        matches!(token, Token::Candidate(candidate) if candidate.shape == Shape::Letters) && is_known()
    }

    fn token(&mut self, token: Token, start: usize, end: usize, candidates: &mut Vec<(usize, Candidate)>) {
        let piece = match token {
            Token::Candidate(candidate) => {
                candidates.push((start, candidate));
                Piece::Candidate
            }
            Token::Little => Piece::Figure(Figure::Little),
            Token::Clock => Piece::Figure(Figure::Clock),
            Token::Other => Piece::Figure(Figure::Other),
            Token::Money => Piece::Known(Word::Money),
            Token::Percent => Piece::Known(Word::Sale),
            Token::Minutes => Piece::Known(Word::Minutes),
        };
        self.push(piece, start, end);
    }

    fn mark(&mut self, c: char, at: usize) -> usize {
        let end = at + c.len_utf8();
        let is_inside = self.text[..at].ends_with(is_letter) && self.text[end..].starts_with(is_letter);
        // "error_code"
        if matches!(c, '-' | '\'' | '_') && is_inside {
            self.plain.push(' ');
            return end;
        }
        let mark = match c {
            ':' | '=' => Mark::Colon,
            '-' | '—' | '|' | '•' | '·' | '»' | '>' | '→' | '›' | '/' => Mark::Dash,
            ',' | '،' | '、' | ';' => Mark::Comma,
            '.' | '!' | '?' | '…' | '。' | '؟' | '۔' | '।' => Mark::Stop,
            '[' | ']' => Mark::Square,
            _ => Mark::Other,
        };
        self.push(Piece::Mark(mark), at, end);
        end
    }

    fn next_word(&mut self, at: usize) -> usize {
        let rest = &self.text[at..];
        let joining = rest.starts_with(is_joining);
        let end = at
            + rest
                .find(|c| !is_letter(c) || is_joining(c) != joining && !matches!(c, '\u{300}'..='\u{36f}'))
                .unwrap_or(rest.len());
        let word = &self.text[at..end];
        let is_loud = word.chars().nth(1).is_some() && word.chars().all(char::is_uppercase);
        let look = match word.starts_with(char::is_uppercase) {
            false => Look::Small,
            _ if is_loud && word.chars().nth(5).is_none() => Look::Short,
            _ if is_loud => Look::Loud,
            _ if self.is_foreign && word.is_ascii() => Look::Name,
            _ => Look::Capital,
        };
        let from = self.plain.len();
        self.plain.push_str(&normal(word));
        let piece = Piece::Unknown(look);
        self.raw.push(Raw { placed: Placed { piece, start: at, end }, plain: (from, self.plain.len()) });
        end
    }

    /// Finds out what the words mean.
    fn classify(&mut self) {
        let mut until = 0;
        for index in 0..self.raw.len() {
            let Raw { placed, plain: (from, to) } = self.raw[index];
            // Part of a term of several words.
            if from < until {
                continue;
            }
            let word = &self.plain[from..to];
            let is_word = matches!(placed.piece, Piece::Unknown(_)) && word != "|";
            if is_word && word.starts_with(is_joining) {
                until = self.classify_joined(placed, from, to);
                continue;
            }
            if (is_word || placed.piece == Piece::Figure(Figure::Little))
                && let Some(term) = LEXICON.phrase(word, &self.plain[from..])
            {
                until = from + term.text.len();
                self.out.add(Piece::Known(term.word), placed.start, placed.end);
                continue;
            }
            if !is_word {
                // "2FA"
                let is_short = placed.piece == Piece::Figure(Figure::Little);
                let known = is_short.then(|| LEXICON.word(&normal(word)).0).flatten();
                self.out.add(known.map_or(placed.piece, Piece::Known), placed.start, placed.end);
                continue;
            }
            let (first, second) = match self.special(index) {
                Some(special) => (special, None),
                None => LEXICON.word(word),
            };
            // "Türcode" is for a door. "Tur" is a trip in the Nordic languages and in Turkish, also in "turkod".
            let is_trip = || word.starts_with("tur") && !self.text[placed.start..placed.end].contains(['ü', 'Ü', '\u{308}']);
            let first = first.filter(|word| *word != Word::Door || !is_trip());
            self.out.add(first.map_or(placed.piece, Piece::Known), placed.start, placed.end);
            if let Some(second) = second {
                self.out.add(Piece::Known(second), placed.end, placed.end);
            }
        }
    }

    /// Words whose meaning depends on how they are written or on what stands beside them.
    fn special(&self, index: usize) -> Option<Option<Word>> {
        let Raw { placed, plain: (from, to) } = self.raw[index];
        let exact = &self.text[placed.start..placed.end];
        let next = self.raw.get(index + 1).map(|raw| raw.placed);
        let before = self.out.all.last().map(|placed| placed.piece);
        let is_loud = |piece| matches!(piece, Piece::Unknown(Look::Short | Look::Loud));
        let meaning = match &self.plain[from..to] {
            // "Tan" is a colour, and "TAN WEI MING" a person.
            "tan" if exact == "TAN" => (!next.is_some_and(|next| is_loud(next.piece))).then_some(Word::Otp),
            // "Order no. 4829" and "no code".
            "no" => match next.map(|next| next.piece) {
                Some(Piece::Candidate | Piece::Figure(_) | Piece::Mark(_)) => Some(Word::Number),
                _ => Some(Word::Not),
            },
            // "Type 482913" and "Room type: double".
            "type" => {
                let is_noun = next.is_none_or(|next| matches!(next.piece, Piece::Mark(_)))
                    || match before {
                        Some(Piece::Unknown(look)) => look != Look::Small,
                        Some(Piece::Known(word)) => word.is_quality(),
                        _ => false,
                    };
                (!is_noun).then_some(Word::Enter)
            }
            "to" => {
                let is_sent = self.out.all.iter().any(|placed| placed.piece == Piece::Known(Word::Send));
                (!is_sent).then_some(Word::To)
            }
            // "Geef deze code door" is Dutch and means to pass it on.
            "door" if matches!(before, Some(Piece::Known(word)) if word.is_head()) => {
                self.plain[to..].trim_start().starts_with("code").then_some(Word::Door)
            }
            word if matches!(word, "ma" | "so" | "la") || word.starts_with("mod") || word.starts_with("mot") => {
                let small = exact.to_lowercase();
                let accented = ACCENTED.iter().find(|(_, term)| *term == small).map(|(word, _)| *word);
                let after = self.plain[to..].trim_start();
                let is_plain = || small == "ma" && AFTER_MA.iter().any(|term| after.starts_with(term));
                return accented.or_else(|| is_plain().then_some(Word::Code)).map(Some);
            }
            _ => return None,
        };
        Some(meaning)
    }

    /// Looks for terms inside a word, or inside a whole sentence without spaces. Answers how far the last one goes.
    fn classify_joined(&mut self, placed: Placed, from: usize, to: usize) -> usize {
        let mut at = from;
        let mut found = false;
        let mut unknown = 0;
        // One or two letters between are an ending or a particle. A Chinese character is a word.
        const PARTICLE: usize = 2;
        while at < to {
            let rest = &self.plain[at..];
            let Some(c) = rest.chars().next() else { break };
            if let Some(term) = LEXICON.joined(rest, at == from) {
                if unknown > PARTICLE {
                    self.out.add(Piece::Unknown(Look::Small), placed.start, placed.end);
                }
                // Arabic and Hebrew write "the" and "with" in front of the word.
                if at > from && !found && matches!(c, '\u{590}'..='\u{6ff}') {
                    self.out.add(Piece::Known(Word::Link), placed.start, placed.start);
                }
                unknown = 0;
                found = true;
                self.out.add(Piece::Known(term.word), placed.start, placed.end);
                at += term.text.len();
            } else {
                unknown += match c {
                    '\u{3400}'..='\u{9fff}' => PARTICLE,
                    c => usize::from(is_dense(c) && !is_hangul(c)),
                };
                at += c.len_utf8();
            }
        }
        if !found || unknown > PARTICLE {
            self.out.add(Piece::Unknown(Look::Small), placed.start, placed.end);
        }
        at
    }
}
