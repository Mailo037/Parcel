//! Reads one sentence: which words name which number, and what else it says.

use std::ops::BitOr;

use super::lexicon::LEXICON;
use super::pieces::{Figure, Look, Mark, Piece, Pieces, Placed, Reader, clean};
use super::shape::{Candidate, Shape};
use super::terms::Word;
use super::{BESIDE, FAR, FAR_FETCHED, LOOSE, NEAR, REACH};

/// A set of words.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Words(u64);

impl Words {
    fn add(&mut self, word: Word) {
        self.0 |= 1 << word as u32;
    }

    fn remove(&mut self, words: &[Word]) {
        for word in words {
            self.0 &= !(1 << *word as u32);
        }
    }

    pub fn has(self, any: &[Word]) -> bool {
        any.iter().any(|word| self.0 & (1 << *word as u32) != 0)
    }

    /// Without what a button like "Sign in to see your order" says.
    pub fn without_sign(mut self) -> Self {
        self.remove(&[Word::Sign]);
        self
    }
}

impl BitOr for Words {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// What a name says about the number that belongs to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sense {
    /// An order number, a voucher.
    Bad,
    /// A phone number. "The code for your phone number: 482913" is still a code.
    Phone,
    /// Just a "password". Some lockers open with one.
    Password,
    /// A "code" of a kind that Parcel does not know: "loyalty code".
    Vague,
    /// "Kite code: 482913" at the start of a sentence. Kite may be a shop, or a kind of code.
    Unsure,
    /// Just a "code".
    Weak,
    /// A "confirmation code". Hotels and receipts have them too.
    Confirming,
    Pin,
    /// An "access code".
    Likely,
    /// A "door code". It can be nothing else, also when the mail is about a booking.
    Door,
    /// A "one-time code". Vouchers have them too.
    Once,
    /// A "verification code".
    Sure,
}

impl Sense {
    pub fn is_good(self) -> bool {
        self >= Sense::Password
    }
}

/// Whether the words that name a number say that it is a code, and how sure that is.
#[derive(Debug, Clone, Copy)]
pub struct Named {
    pub sense: Sense,
    pub place: u32,
    /// "Is" or a colon stands between.
    pub is_introduced: bool,
    /// The sentence with the name.
    pub words: Words,
}

/// The words that name a number, from the first to the last piece.
#[derive(Debug, Clone, Copy)]
pub struct Label {
    first: usize,
    /// "Code" in "verification code for the login".
    head: usize,
    last: usize,
    sense: Sense,
    /// "Code for the login": what follows can be the number of the login.
    is_stretched: bool,
}

/// What stands directly in front of a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Introduction {
    /// "is 482913"
    Said,
    /// ": 482913"
    Marked,
    /// "enter 482913"
    Asked,
}

#[derive(Debug, Default)]
pub struct Reading {
    pieces: Vec<Placed>,
    /// With the number of their piece.
    candidates: Vec<(usize, Candidate)>,
    labels: Vec<Label>,
    /// The pieces of codes that do not work any more.
    gone: Vec<usize>,
    /// Those of them that only stand behind an "if".
    doubted: Vec<usize>,
    pub words: Words,
    /// Written in capital letters from start to end.
    is_loud: bool,
}

impl Reading {
    pub fn of(text: &str) -> Self {
        let clean = clean(text);
        let Pieces { all: pieces, candidates } = Reader::new(&clean).read();
        let mut words = Words::default();
        for placed in &pieces {
            if let Piece::Known(word) = placed.piece {
                words.add(word);
            }
        }
        let is_loud = !clean.contains(char::is_lowercase);
        let is_gone = |piece: &usize| LEXICON.is_gone(&clean[pieces[*piece].end..]);
        let gone: Vec<usize> = candidates.iter().map(|(piece, _)| *piece).filter(is_gone).collect();
        let is_doubted = |piece: &usize| LEXICON.is_condition(&clean[..pieces[*piece].start]);
        let doubted = gone.iter().copied().filter(is_doubted).collect();
        let mut reading = Self { pieces, candidates, labels: vec![], gone, doubted, words, is_loud };
        reading.name();
        reading.conclude();
        reading
    }

    /// The candidates with the number of their piece.
    pub fn candidates(&self) -> impl Iterator<Item = (usize, &Candidate)> {
        self.candidates.iter().map(|(piece, candidate)| (*piece, candidate))
    }

    pub fn candidate(&self, piece: usize) -> Option<&Candidate> {
        self.candidates.iter().find(|(there, _)| *there == piece).map(|(_, candidate)| candidate)
    }

    fn piece(&self, at: usize) -> Option<Piece> {
        self.pieces.get(at).map(|placed| placed.piece)
    }

    fn known(&self, at: usize) -> Option<Word> {
        match self.piece(at) {
            Some(Piece::Known(word)) => Some(word),
            _ => None,
        }
    }

    fn look(&self, at: usize) -> Option<Look> {
        match self.piece(at) {
            // Everything is loud here.
            Some(Piece::Unknown(Look::Short | Look::Loud)) if self.is_loud => Some(Look::Capital),
            Some(Piece::Unknown(look)) => Some(look),
            _ => None,
        }
    }

    /// Joins the words that belong to one name: "verification code", "código de verificación", "order number".
    fn name(&mut self) {
        use Word::*;
        let mut free = 0;
        let mut at = 0;
        while let Some(piece) = self.piece(at) {
            let Piece::Known(mut head @ (Code | Password | Number | Otp | Pin)) = piece else {
                at += 1;
                continue;
            };
            let mut first = at;
            let mut front = Words::default();
            while first > free
                && let Some(word) = self.known(first - 1).filter(|word| word.is_quality())
            {
                first -= 1;
                front.add(word);
            }
            let mut last = at;
            // "OTP code", "PIN number"
            while let Some(next @ (Code | Password | Number | Otp | Pin)) = self.known(last + 1) {
                last += 1;
                head = [Otp, Pin, Code].into_iter().find(|word| [head, next].contains(word)).unwrap_or(head);
            }
            let (behind, end, is_stretched) = self.behind(last);
            let sense = self.sense_of(head, front | behind).or_else(|| (head == Code).then(|| self.kind(first, last)));
            at = end + 1;
            // "PIN changed" names nothing.
            if let Some(sense) = sense.filter(|_| self.known(at) != Some(Done)) {
                self.labels.push(Label { first, head: last, last: end, sense, is_stretched });
                free = at;
            }
        }
    }

    /// What the words around the head of a name make of it. None when they say nothing.
    fn sense_of(&self, head: Word, all: Words) -> Option<Sense> {
        use Word::*;
        let is_thing = all.has(&[Trade, Pay, Parcel, Other, Hotline, Meeting, Paper]);
        let is_mine = all.has(&[Account, Phone]);
        match head {
            Otp => Some(Sense::Sure),
            _ if head != Number && all.has(&[Sale, Error]) => Some(Sense::Bad),
            Pin if all.has(&[Once, Sign, Access, Confirm, Pick, Door]) => Some(Sense::Sure),
            Pin => Some(Sense::Pin),
            Code if all.has(&[Sign, Pick]) => Some(Sense::Sure),
            Code if all.has(&[Once]) => Some(Sense::Once),
            Code if is_thing => Some(Sense::Bad),
            Code if all.has(&[Door]) => Some(Sense::Door),
            Code if all.has(&[Access]) => Some(Sense::Likely),
            Code if all.has(&[Confirm]) => Some(Sense::Confirming),
            Code if is_mine => Some(Sense::Bad),
            Code => None,
            Password if all.has(&[Once]) => Some(Sense::Sure),
            Password if all.has(&[Pay]) => Some(Sense::Once),
            Password => all.has(&[Sign, Parcel, Pick]).then_some(Sense::Likely),
            _ if all.has(&[Phone]) => Some(Sense::Phone),
            _ => Some(Sense::Bad),
        }
    }

    /// Whether an unknown word says what kind of code this is: "loyalty code", "código de la encuesta: 48291".
    fn kind(&self, first: usize, last: usize) -> Sense {
        let before = match first.checked_sub(1).and_then(|at| self.look(at)) {
            None | Some(Look::Name) => Sense::Weak,
            Some(Look::Small) => Sense::Vague,
            Some(look) => {
                // "your Kite Store code"
                let is_name = |at: &usize| !matches!(self.look(*at), None | Some(Look::Small));
                let start = (0..first).rev().take_while(is_name).last().unwrap_or(first);
                let is_mine = start.checked_sub(1).is_some_and(|at| self.known(at) == Some(Word::Link));
                match look {
                    // "your SIC code"
                    Look::Short if is_mine => Sense::Unsure,
                    _ if is_mine => Sense::Weak,
                    Look::Capital => Sense::Unsure,
                    _ => Sense::Vague,
                }
            }
        };
        let mut at = last + 1;
        let has_of = self.known(at) == Some(Word::Of);
        while matches!(self.known(at), Some(Word::Of | Word::Link | Word::Mail)) {
            at += 1;
        }
        let is_kind = match self.look(at) {
            // "Enter the code we sent: 482913"
            Some(Look::Small) => has_of || !self.words.has(&[Word::Enter, Word::Use]),
            // "Code APE: 6201Z"
            Some(Look::Short | Look::Loud) => at == last + 1,
            _ => false,
        };
        let end = if matches!(self.piece(at + 1), Some(Piece::Unknown(_))) { at + 2 } else { at + 1 };
        let is_end = matches!(
            self.piece(end),
            Some(Piece::Candidate | Piece::Mark(Mark::Colon) | Piece::Known(Word::Is | Word::To | Word::Last))
        );
        if is_kind && is_end { Sense::Vague } else { before }
    }

    /// What is said about a name after it, where that ends, and whether that is what the code is for.
    fn behind(&self, head: usize) -> (Words, usize, bool) {
        use Word::*;
        let mut found = Words::default();
        let mut end = head;
        let mut others = 0;
        let mut is_apart = false;
        let mut is_said = false;
        let mut is_stretched = false;
        for (at, placed) in self.pieces.iter().enumerate().skip(head + 1).take(7) {
            match placed.piece {
                Piece::Known(word) if word.has_numbers() && !is_apart && others == 0 => {
                    found.add(word);
                    return (found, at, false);
                }
                // "code to verify", "code de vérification", "code de confirmation de commande"
                Piece::Known(word @ (Once | Sign | Confirm | Access | Pick | Door | Sale)) if end == head => {
                    // "Show this code at the door" is no door code.
                    found.add(if word == Door && others > 0 { Access } else { word });
                    if word != Confirm {
                        return (found, at, is_apart);
                    }
                    is_stretched = is_apart;
                    end = at;
                }
                Piece::Known(Of | Link | Mail | Use) => {}
                Piece::Known(word @ (For | Is | To)) => {
                    is_apart = true;
                    is_said |= word == Is;
                }
                Piece::Known(Code | Password | Number | Otp | Pin | Codes) => break,
                // "Der Code ist aus Sicherheitsgründen nur 10 Minuten gültig" does not make it a security code.
                Piece::Unknown(_) if is_said => break,
                Piece::Known(_) | Piece::Unknown(_) => others += 1,
                _ => break,
            }
            if others > 3 {
                break;
            }
        }
        (found, end, is_stretched)
    }

    /// Adds what only several words together say.
    fn conclude(&mut self) {
        use Word::*;
        let words = self.words;
        if words.has(&[Share]) && words.has(&[Not]) || words.has(&[Keep]) {
            // "Never enter it for anybody."
            self.words.remove(&[Enter]);
            self.words.add(Keep);
        }
        if words.has(&[Valid]) {
            let is_clock = |placed: &Placed| placed.piece == Piece::Figure(Figure::Clock);
            let is_day = |placed: &Placed| matches!(placed.piece, Piece::Figure(Figure::Little | Figure::Other));
            if words.has(&[Minutes]) || self.pieces.iter().any(is_clock) && !self.pieces.iter().any(is_day) {
                self.words.add(Brief);
            } else if words.has(&[Hours]) {
                self.words.add(Asked);
            }
        }
        // "Copy this code" is meant for a person, "Copy code" is a button.
        let is_copied = |at: usize| {
            let next = (at + 1..self.pieces.len()).find(|at| self.known(*at) != Some(Link));
            next.is_some_and(|next| next > at + 1 && matches!(self.known(next), Some(Code | Otp | Pin)))
        };
        if (0..self.pieces.len()).any(|at| self.known(at) == Some(Copy) && is_copied(at)) {
            self.words.add(Enter);
        }
        if self.has_proof() {
            self.words.add(Proof);
        }
        // "Password for the locker: 4829"
        if self.labels.is_empty()
            && let Some(first) = self.pieces.iter().position(|placed| placed.piece == Piece::Known(Password))
        {
            let last = (first..self.pieces.len()).take_while(|at| self.known(*at).is_some()).last().unwrap_or(first);
            self.labels.push(Label { first, head: first, last, sense: Sense::Password, is_stretched: false });
        }
    }

    /// "To confirm your address", "um die Zahlung freizugeben", "to choose a new password", "Confirm it with the code".
    fn has_proof(&self) -> bool {
        use Word::*;
        // "Confirmation code", but not "code to confirm".
        let is_labelled = |at: usize| {
            self.labels.iter().any(|label| {
                let last = if label.is_stretched { label.head } else { label.last };
                (label.first..=last).contains(&at)
            })
        };
        let first_name = self.labels.iter().position(|label| label.sense.is_good()).map(|label| self.labels[label]);
        let mut start = 0;
        while start < self.pieces.len() {
            let end = (start..self.pieces.len()).find(|at| self.is_mark(*at)).unwrap_or(self.pieces.len());
            let mut seen = Words::default();
            let mut words = (start..end).filter(|at| !self.is_glue(*at) && !matches!(self.known(*at), Some(Of | Use))).peekable();
            let is_first = words.peek().and_then(|at| self.known(*at)) == Some(Confirm);
            for at in start..end {
                while words.next_if(|next| *next <= at).is_some() {}
                match self.known(at) {
                    Some(Confirm | Access | Sign) if !is_labelled(at) => seen.add(Confirm),
                    Some(Password) if !is_labelled(at) && !self.words.has(&[Share, Keep]) => seen.add(Password),
                    Some(word @ (Mail | Account | Phone | Pay)) => seen.add(word),
                    Some(For | To) => seen.add(For),
                    // "To confirm your order" is something else, "to confirm your address and get 10% off" is not.
                    Some(Sale | Trade | Other | Meeting) => break,
                    _ => {}
                }
                let next = words.peek().copied();
                let is_named = next.zip(first_name).is_some_and(|(next, name)| next == name.first);
                // "Confirm with the code 482913", "Confirm your address with the code 482913"
                if is_first && seen.has(&[Confirm]) && is_named && next > Some(at + 1) {
                    return true;
                }
                // The subject "Confirm your address"
                if is_first && next.is_none() && seen.has(&[Mail, Account, Phone]) && !self.words.has(&[Sale]) {
                    return self.labels.is_empty();
                }
                let is_act = seen.has(&[Password]) || seen.has(&[Confirm]) && seen.has(&[Mail, Account, Phone, Pay]);
                if !is_act {
                    continue;
                }
                // Vouchers come with such words as well. There the code has to be for it.
                let is_after = first_name.is_some_and(|name| name.first < at);
                if seen.has(&[For]) && (is_after || !self.words.has(&[Sale])) {
                    return true;
                }
            }
            start = end + 1;
        }
        false
    }

    /// Whether only a colon, "is", "your" and the like stand between two pieces.
    fn is_next_to(&self, from: usize, to: usize) -> bool {
        (from + 1..to).all(|at| self.is_glue(at))
    }

    fn is_glue(&self, at: usize) -> bool {
        matches!(
            self.piece(at),
            Some(
                Piece::Known(Word::Is | Word::To | Word::Last | Word::Link | Word::Mail)
                    | Piece::Mark(Mark::Colon | Mark::Dash | Mark::Stop | Mark::Square | Mark::Other)
            )
        )
    }

    /// The word in front of a number that is no glue.
    fn owner(&self, piece: usize) -> Option<usize> {
        (0..piece).rev().find(|at| !self.is_glue(*at))
    }

    fn introduction(&self, piece: usize) -> Option<Introduction> {
        let start = self.owner(piece).map_or(0, |owner| owner + 1);
        for at in (start..piece).rev() {
            match self.pieces[at].piece {
                Piece::Known(Word::Is | Word::To | Word::Last) => return Some(Introduction::Said),
                Piece::Mark(Mark::Colon | Mark::Dash) => return Some(Introduction::Marked),
                _ => {}
            }
        }
        match self.known(piece + 1) {
            // "کد شما 482913 است"
            Some(Word::Last) => Some(Introduction::Said),
            _ if start > 0 && matches!(self.known(start - 1), Some(Word::Enter | Word::Use)) => Some(Introduction::Asked),
            _ => None,
        }
    }

    /// Whether this name belongs to the number right behind it.
    fn is_taken(&self, label: &Label) -> bool {
        let next = (label.last + 1..self.pieces.len()).find(|at| !self.is_glue(*at));
        next.is_some_and(|at| {
            matches!(self.pieces[at].piece, Piece::Candidate | Piece::Figure(Figure::Other))
                && !self.has_unit(at)
                && !(label.is_stretched && self.introduction(at).is_none())
        })
    }

    /// The name in front of a candidate.
    pub fn before(&self, piece: usize) -> Option<Named> {
        let own = self.candidate(piece)?;
        let start = self.pieces[piece].start;
        let introduction = self.introduction(piece);
        let mut is_beside = true;
        // The next name belongs to another number.
        let mut is_taken = false;
        let mut at = piece;
        while at > 0 {
            at -= 1;
            if start - self.pieces[at].end > REACH {
                break;
            }
            if let Some(label) = self.labels.iter().find(|label| label.last == at) {
                at = label.first;
                let is_skipped = match label.sense {
                    // "The code for your phone number: 482913", "the code for your Kite ID is 482913"
                    Sense::Phone => own.text.len() <= 6,
                    Sense::Bad => introduction == Some(Introduction::Said) && self.is_purpose(label),
                    _ => false,
                };
                if std::mem::take(&mut is_taken) && self.is_taken(label) || is_skipped {
                    is_beside = false;
                    continue;
                }
                let place = match is_beside {
                    // "Your code for the login 7731904 is 482913"
                    true if label.is_stretched && introduction.is_none() => FAR_FETCHED,
                    true => BESIDE,
                    false => FAR,
                };
                let is_introduced = matches!(introduction, Some(Introduction::Said | Introduction::Marked));
                let named = Named { sense: label.sense, place, is_introduced, words: self.words };
                return (is_beside || self.reaches(label, piece, introduction?)).then_some(named);
            }
            match self.pieces[at].piece {
                Piece::Candidate if self.has_unit(at) => is_beside = false,
                Piece::Candidate | Piece::Figure(Figure::Other) => {
                    is_taken = true;
                    is_beside = false;
                }
                Piece::Mark(Mark::Comma) => is_beside = false,
                _ if self.is_glue(at) => {}
                _ => {
                    is_beside = false;
                    is_taken = false;
                }
            }
        }
        None
    }

    /// Whether another name with a "for" stands in front of this one, and nothing but words between.
    fn is_purpose(&self, label: &Label) -> bool {
        let between = (0..label.first).rev().take_while(|at| !self.is_mark(*at));
        let mut is_for = false;
        for at in between {
            if self.labels.iter().any(|other| other.last == at) {
                return is_for;
            }
            is_for |= matches!(self.known(at), Some(Word::For | Word::To));
        }
        false
    }

    /// Whether a name still counts for a number that does not stand right behind it.
    fn reaches(&self, label: &Label, piece: usize, introduction: Introduction) -> bool {
        use Word::*;
        let between = |words: &[Word]| {
            (label.last + 1..piece).filter(|at| self.known(*at).is_some_and(|word| words.contains(&word))).count()
        };
        if introduction == Introduction::Asked {
            return true;
        }
        let owner = self.owner(piece).and_then(|at| self.known(at));
        let mut commas = (label.last + 1..piece).filter(|at| self.piece(*at) == Some(Piece::Mark(Mark::Comma)));
        if let (Some(comma), None) = (commas.next(), commas.next()) {
            let goes_on = match self.known(comma + 1) {
                // "Gib diesen Code ein, um dich anzumelden: 482913"
                Some(For | To) => true,
                // "Hier ist der Code, den du brauchst: 482913", but not "Use the code to sign in, your account: 48291377"
                Some(Link) => !owner.is_some_and(Word::has_numbers),
                // "Here is the code you requested, Ana: 482913"
                _ => (label.last + 1..comma).any(|at| self.known(at) == Some(Asked)) && !owner.is_some_and(Word::has_numbers),
            };
            // "Never share your code, service: 95588"
            if !goes_on || self.words.has(&[Keep, Not]) {
                return false;
            }
        }
        match owner {
            // "Our code always comes from: 48291"
            Some(Hotline | Of | Send) => return false,
            Some(word) if word.has_numbers() && !label.is_stretched && between(&[For, To, Of, Link, Enter, Use, Pay]) == 0 => {
                return false;
            }
            _ => {}
        }
        introduction == Introduction::Said
            || between(&[Share, Not, Keep, Done]) == 0
                && self.candidate(piece).is_some_and(|candidate| candidate.shape != Shape::Time)
    }

    /// The first number of a sentence that goes on with "is": "482913 is your code".
    pub fn is_introducing(&self, piece: usize) -> bool {
        self.is_first(piece) && self.after(piece).is_some()
    }

    /// The name behind a candidate: "482913 is your code".
    pub fn after(&self, piece: usize) -> Option<Named> {
        let shape = self.candidate(piece)?.shape;
        // "[482913] Login code does not arrive"
        if self.piece(piece + 1) == Some(Piece::Mark(Mark::Square)) && self.is_first(piece) {
            return None;
        }
        let mut is_said = false;
        let mut is_marked = false;
        let mut others = 0;
        for at in piece + 1..self.pieces.len() {
            if let Some(label) = self.labels.iter().find(|label| label.first == at) {
                let is_linked = is_said || is_marked;
                // "1234 is a bad PIN"
                let is_judged = label.sense == Sense::Pin && self.look(at - 1) == Some(Look::Small);
                let is_free = !self.is_taken(label)
                    && !is_judged
                    && (is_said || self.closes(label))
                    // "0930 Security code review"
                    && (is_linked || shape != Shape::Time);
                let place = if is_linked { LOOSE } else { NEAR };
                return is_free.then_some(Named { sense: label.sense, place, is_introduced: false, words: self.words });
            }
            match self.pieces[at].piece {
                Piece::Known(Word::Is | Word::To | Word::Link | Word::Mail) => is_said |= !is_marked,
                Piece::Mark(Mark::Colon | Mark::Dash | Mark::Comma | Mark::Other) if others == 0 => is_marked |= !is_said,
                Piece::Known(Word::Not) => break,
                Piece::Known(_) | Piece::Unknown(_) if (is_said || is_marked) && others < 4 => others += 1,
                _ => break,
            }
        }
        None
    }

    /// Whether the sentence says nothing more about a name: "Your login code", and not "Login code does not work".
    fn closes(&self, label: &Label) -> bool {
        // "482913 — ваш код Kite"
        let is_named = self.look(label.last + 1) == Some(Look::Name);
        !matches!(
            self.piece(label.last + 1 + usize::from(is_named)),
            Some(Piece::Unknown(_) | Piece::Known(Word::Not | Word::Done | Word::Error | Word::Sign | Word::Send))
        )
    }

    /// "The code 482913 has expired."
    pub fn is_gone(&self, piece: usize) -> bool {
        self.gone.contains(&piece)
    }

    /// "If the code 482913 has expired, request a new one."
    pub fn is_doubted(&self, piece: usize) -> bool {
        self.doubted.contains(&piece)
    }

    /// "1234, 0000 or 1111": nobody can say which one it is.
    pub fn is_listed(&self, piece: usize) -> bool {
        let is_joined = |pair: &[(usize, Candidate)]| {
            let [(first, one), (second, other)] = pair else { return false };
            let mut words = (first + 1..*second).filter(|at| !self.is_mark(*at));
            let is_short = words.next().is_none_or(|at| matches!(self.pieces[at].piece, Piece::Unknown(_)));
            is_short && words.next().is_none() && one.is_like(other) && one.text != other.text
        };
        let mut pairs = self.candidates.windows(2).filter(|pair| pair[0].0 == piece || pair[1].0 == piece);
        pairs.any(is_joined)
    }

    /// "Your login 7731904 has the code …", "7731904 is 482913": the next number is the one that is meant.
    pub fn is_passed(&self, piece: usize) -> bool {
        let next = (piece + 1..self.pieces.len()).find(|at| !self.is_glue(*at));
        let is_said =
            || (piece + 1..self.pieces.len()).take_while(|at| self.is_glue(*at)).any(|at| self.known(at) == Some(Word::Is));
        next.is_some_and(|at| self.pieces[at].piece == Piece::Candidate) && is_said()
    }

    /// "1500 EUR", "2500 words"
    fn has_unit(&self, at: usize) -> bool {
        use Word::*;
        matches!(self.known(at + 1), Some(Unit | Money | Minutes | Hours | Codes))
    }

    /// Whether a unit stands beside it: "1500 EUR", "2500 words", "CA 94107", "1012 AB".
    pub fn is_measure(&self, piece: usize) -> bool {
        use Word::*;
        let is_short = |at: usize| self.look(at) == Some(Look::Short);
        // "Your verification code is 482913 HAVE FUN"
        let is_named = || self.before(piece).is_some_and(|named| named.place == BESIDE && named.sense >= Sense::Likely);
        self.has_unit(piece)
            || is_short(piece + 1) && !is_named()
            || piece > 0 && (matches!(self.known(piece - 1), Some(Unit | Money)) || is_short(piece - 1))
    }

    /// Whether the word in front claims it: "order 482913", "ticket #482913".
    pub fn is_owned(&self, piece: usize) -> bool {
        use Word::*;
        let word = self.owner(piece).and_then(|at| self.known(at));
        word.is_some_and(|word| word.has_numbers() || matches!(word, Sale | Number | Codes | Pick | Door | Send))
    }

    /// Whether nothing else is in the sentence, or only "Here it is".
    pub fn is_alone(&self, piece: usize) -> bool {
        use Word::*;
        let mut others = (0..self.pieces.len()).filter(|at| *at != piece && !self.is_mark(*at)).map(|at| self.known(at));
        if others.clone().all(|word| word == Some(Copy)) {
            return true;
        }
        let is_pointed_at = self.is_last(piece) && self.introduction(piece).is_some();
        let says = others.clone().filter(|word| matches!(word, Some(Is | Last | Enter | Use))).count();
        let links = others.clone().filter(|word| *word == Some(Link)).count();
        is_pointed_at && (says > 0 || links > 1) && others.all(|word| matches!(word, Some(Is | Last | Enter | Use | Link | Mail)))
    }

    /// "10115 Berlin", "Ring 5, 10115"
    pub fn is_address(&self, piece: usize) -> bool {
        matches!(self.look(piece + 1), Some(Look::Capital | Look::Loud)) && !self.is_loud
            || piece > 0 && self.piece(piece - 1) == Some(Piece::Mark(Mark::Comma))
    }

    fn is_mark(&self, at: usize) -> bool {
        matches!(self.piece(at), Some(Piece::Mark(_)))
    }

    pub fn is_first(&self, piece: usize) -> bool {
        (0..piece).all(|at| self.is_mark(at))
    }

    fn is_last(&self, piece: usize) -> bool {
        (piece + 1..self.pieces.len()).all(|at| self.is_mark(at))
    }

    /// "Enter 482913 to sign in", "482913 (valid for 10 minutes)"
    pub fn is_asked_for(&self, piece: usize) -> bool {
        use Word::*;
        // "Use 482913 to add your card ending in 7731"
        let is_only = self
            .candidates
            .iter()
            .all(|(there, _)| *there == piece || *there > piece && self.introduction(*there) != Some(Introduction::Asked));
        // "1015 Security" is in an agenda.
        let is_object = self.is_first(piece) && self.words.has(&[Enter, Use, Asked, Minutes])
            // "Enter these 6 digits: 482913"
            || matches!(self.introduction(piece), Some(Introduction::Marked)) && self.asks_for_digits()
            || self.introduction(piece) == Some(Introduction::Asked);
        is_only
            && is_object
            && !self.words.has(&[Sale, Trade, Other, Phone, Hotline, Meeting, Error])
            && self.labels.iter().all(|label| label.sense == Sense::Password)
    }

    /// "Type 482913 to sign in" needs no name.
    pub fn is_typed_to_sign_in(&self, piece: usize) -> bool {
        self.is_asked_for(piece) && self.words.has(&[Word::Enter, Word::Use]) && self.words.has(&[Word::Sign, Word::Proof])
    }

    /// "Enter these 6 digits" asks for a code without its name.
    pub fn asks_for_digits(&self) -> bool {
        self.words.has(&[Word::Digits]) && self.words.has(&[Word::Enter, Word::Use]) && self.labels.is_empty()
    }

    /// "Enter it in the app."
    pub fn asks_for_it(&self) -> bool {
        self.words.has(&[Word::Enter]) && self.labels.is_empty() && self.candidates.is_empty()
    }

    /// Whether the code of the sentence above has to be typed in, and not at the counter of a hotel or a shop.
    pub fn asks_to_type(&self) -> bool {
        use Word::*;
        self.words.has(&[Enter])
            && self.candidates.is_empty()
            && !self.words.has(&[Keep, Not, Sale, Other, Door, Parcel, Phone, Hotline])
            && (!self.words.has(&[Trade, Visit]) || self.words.has(&[Confirm]))
            && self.labels.iter().all(|label| label.sense >= Sense::Vague && label.sense != Sense::Pin)
    }

    /// "Order" or "Card ending in" above a number: a table that has its labels above its values.
    pub fn labels_something_else(&self) -> bool {
        use Word::*;
        let mut words = self.pieces.iter().filter(|placed| !matches!(placed.piece, Piece::Mark(_)));
        let is_thing = |placed: &Placed| match placed.piece {
            Piece::Known(word) => word.has_numbers() || matches!(word, Sale | Door | Money | Number | Codes),
            _ => false,
        };
        let is_sentence = self.pieces.last().is_some_and(|last| last.piece == Piece::Mark(Mark::Stop));
        words.clone().count() <= 4
            && !is_sentence
            && words.any(is_thing)
            && !self.words.has(&[Sign, Enter, Use, Minutes, Valid, Asked, Keep, Proof, Access])
            && self.best_name().is_none()
    }

    /// "aB3dE9": it may be the code, in a form that is not known.
    pub fn is_strange(&self) -> bool {
        let mut others = self.pieces.iter().filter(|placed| !matches!(placed.piece, Piece::Mark(_)));
        others.next().is_some_and(|only| only.piece == Piece::Figure(Figure::Other)) && others.next().is_none()
    }

    /// "Sign in to see your order" says nothing about a code.
    pub fn is_button(&self) -> bool {
        use Word::*;
        let first = (0..self.pieces.len()).find(|at| !self.is_glue(*at)).and_then(|at| self.known(at));
        first == Some(Sign) && !self.words.has(&[Enter, Use, Code, Otp, Pin])
    }

    /// Whether the number may come some lines later: "Here is your login code", "Login code for Kite", "Enter this code to
    /// sign in". Other sentences only speak of codes: "Never share your PIN", "The code is valid for 10 minutes".
    pub fn introduces(&self) -> bool {
        use Word::*;
        let is_heading = || !self.words.has(&[Is, Valid]) && self.first_name().is_some();
        !self.words.has(&[Keep, Not])
            && (self.ends_open() || self.at_end().is_some() || self.words.has(&[Enter, Use]) || is_heading())
    }

    /// Whether the code that is spoken of can stand some lines below: "Your login code is ready", and not "Never share your
    /// login code".
    pub fn may_go_on(&self) -> bool {
        !self.words.has(&[Word::Keep, Word::Not]) && self.candidates.iter().all(|(piece, _)| self.is_owned(*piece))
    }

    /// The same when the code was asked for or works for a short time: "You requested a login code". `between` is what the
    /// sentences between it and the number say, such as "It expires in 10 minutes".
    pub fn tells_of_one(&self, between: Words) -> bool {
        self.may_go_on() && (self.words.has(&[Word::Asked, Word::Brief]) || between.has(&[Word::Valid, Word::Brief]))
    }

    /// What people say between the name of a code and the code: "It is valid for 10 minutes", "Never share it", "Here it is".
    pub fn goes_on_about_it(&self) -> bool {
        use Word::*;
        self.words.has(&[Valid, Asked, Enter, Use, Keep, Not]) || (0..self.pieces.len()).all(|at| self.is_glue(at))
    }

    /// Ends with a colon.
    pub fn ends_open(&self) -> bool {
        self.pieces.last().is_some_and(|last| last.piece == Piece::Mark(Mark::Colon))
    }

    fn named(&self, sense: Sense, place: u32) -> Named {
        Named { sense, place, is_introduced: self.ends_with_is(), words: self.words }
    }

    /// Ends with a colon or "is".
    fn ends_with_is(&self) -> bool {
        self.ends_open() || self.pieces.last().is_some_and(|last| matches!(last.piece, Piece::Known(Word::Is | Word::To)))
    }

    /// The name with which the sentence ends.
    pub fn at_end(&self) -> Option<Named> {
        let last = self.labels.last().filter(|label| self.is_next_to(label.last, self.pieces.len()))?;
        Some(self.named(last.sense, NEAR))
    }

    fn free_names(&self) -> impl Iterator<Item = &Label> {
        self.labels.iter().filter(|label| label.sense.is_good() && !self.is_taken(label))
    }

    pub fn has_name(&self) -> bool {
        self.labels.iter().any(|label| label.sense >= Sense::Unsure)
    }

    /// The name that says most, unless its number is there too.
    pub fn best_name(&self) -> Option<Named> {
        self.free_names().map(|label| label.sense).max().map(|sense| self.named(sense, BESIDE))
    }

    /// The name of the number above: "Your login code", "This is your code for Kite".
    pub fn first_name(&self) -> Option<Named> {
        let is_start = |label: &&Label| {
            (0..label.first).all(|at| self.is_glue(at) || matches!(self.known(at), Some(Word::Enter | Word::Use)))
        };
        self.free_names().next().filter(is_start).filter(|label| self.closes(label)).map(|label| self.named(label.sense, NEAR))
    }

    /// How many numbers are in it that could be something else.
    pub fn figures(&self) -> usize {
        self.pieces.iter().filter(|placed| matches!(placed.piece, Piece::Candidate | Piece::Figure(Figure::Other))).count()
    }
}
