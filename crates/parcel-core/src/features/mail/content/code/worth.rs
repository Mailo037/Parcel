//! Weighs the name of a number against everything else that is said around it.

use super::reading::{Named, Sense, Words};
use super::shape::{Candidate, Shape};
use super::terms::Word;
use super::{BESIDE, LOOSE, NEAR};

pub struct Context {
    /// The sentence with the number.
    pub own: Words,
    /// The subject and the sentences beside it.
    pub near: Words,
    /// The same with a little more.
    pub wide: Words,
    /// The same without the sentences below that do not speak of the code.
    pub about: Words,
    pub subject: Words,
    /// The subject speaks of a code.
    pub is_announced: bool,
    /// The mail is short and has no other number.
    pub is_only: bool,
    /// It says hardly more than "482913 is your code".
    pub is_terse: bool,
    /// Nothing else is in the sentence.
    pub is_alone: bool,
    /// The sentence below asks to type the code in.
    pub is_asked_below: bool,
}

/// What speaks for a code besides its name.
struct Signs {
    /// It only works for minutes.
    brief: bool,
    /// Signing in or security.
    sign: bool,
    /// The same, but said together with the code or in the subject.
    near_sign: bool,
    /// Somebody has to type it in.
    typed: bool,
    /// Somebody has to type it in, said together with the code.
    asked: bool,
    /// Nobody else may see it.
    kept: bool,
    /// It confirms an address or a payment, or allows a new password.
    proof: bool,
    /// It opens a locker.
    pick: bool,
}

impl Context {
    /// How likely the number is the code that has this name. None when too much speaks against it.
    pub fn worth(&self, named: &Named, candidate: &Candidate) -> Option<u32> {
        use Word::*;
        let Self { near, wide, subject, .. } = *self;
        let said = self.own | named.words;
        let signs = Signs {
            brief: wide.has(&[Brief]),
            sign: wide.has(&[Sign, Once, Otp]),
            near_sign: (said | subject).has(&[Sign, Once, Otp]),
            typed: near.has(&[Enter, Digits]),
            asked: said.has(&[Enter]),
            kept: near.has(&[Keep]),
            proof: (said | subject).has(&[Proof]),
            pick: (said | subject).has(&[Pick]) && near.has(&[Parcel]),
        };
        if !self.fits(named, candidate, &signs) {
            return None;
        }
        let is_sure = signs.brief || signs.proof || signs.kept;
        // Anybody can check an invoice or a certificate with the code on it.
        if wide.has(&[Paper]) && !(is_sure || signs.typed) {
            return None;
        }
        // Who joins a team was invited, which sounds like a voucher.
        let is_joining = signs.asked && candidate.is_digits() && said.has(&[Sign, Access]) && !said.has(&[Sale]);
        let level = match named.sense {
            Sense::Bad | Sense::Phone => return None,
            Sense::Password => {
                (candidate.is_digits() && named.is_introduced && near.has(&[Parcel]) && !near.has(&[Sale])).then_some(40)?
            }
            Sense::Sure => 80,
            Sense::Once => (!near.has(&[Sale]) || is_sure).then_some(80)?,
            Sense::Likely | Sense::Door | Sense::Pin | Sense::Confirming => {
                let is_lifted = is_sure || signs.asked;
                let is_pin = named.sense == Sense::Pin;
                let voucher = near.has(&[Sale]) && !(signs.brief || signs.proof || is_joining);
                // Shops and stations hand things over for a PIN, with the order beside it.
                let is_for_payment = named.sense == Sense::Likely && said.has(&[For]) && said.has(&[Pay]);
                // Hotels and offices call their own number a confirmation code. Nobody has to type that in.
                let is_confirming = named.sense == Sense::Confirming;
                let is_typed = is_lifted || is_confirming && candidate.is_digits() && self.is_asked_below;
                let booking = wide.has(&[Trade]) && !is_typed && !is_for_payment && !(is_pin && near.has(&[Pick, Parcel]));
                // "Please confirm your address. / Your confirmation code: 482913" is about the address.
                let visit = is_confirming && wide.has(&[Visit]) && !is_typed && !near.has(&[Proof]);
                // A receipt has the authorization code of the bank. "Code 482913 for your payment" is another one.
                let receipt = wide.has(&[Money, Pay]) && !is_lifted && !said.has(&[For]);
                let meeting = wide.has(&[Meeting]) && !signs.brief;
                let is_backed = is_lifted || signs.sign || signs.typed;
                // Bookings have letters in their codes.
                let is_booking = is_confirming && !candidate.is_digits() && !is_backed;
                let is_postal = is_pin && !is_backed && self.is_postal(candidate);
                // Mails with a door code are about a booking or a meeting. "Den Türcode erhalten Sie am Anreisetag" does not
                // name the number below.
                let is_door = named.sense == Sense::Door && named.place == BESIDE;
                let is_other = (booking || receipt || meeting) && !is_door;
                if voucher || is_other || visit || is_booking || is_postal {
                    return None;
                }
                60
            }
            Sense::Weak | Sense::Unsure | Sense::Vague => {
                self.worth_of_a_plain_code(named, candidate, said, &signs, is_joining)?
            }
        };
        Some(level + named.place)
    }

    /// Whether something that looks like this can be the code with this name.
    fn fits(&self, named: &Named, candidate: &Candidate, signs: &Signs) -> bool {
        let Named { sense, place, is_introduced, .. } = *named;
        let is_named = sense >= Sense::Confirming;
        match candidate.shape {
            Shape::Digits | Shape::Time => true,
            // 1984 may be a PIN, but mostly it is a year.
            Shape::Year => place == BESIDE && is_introduced && is_named,
            Shape::Mixed => is_named || signs.brief || signs.sign || signs.proof,
            // SPRING25 is a voucher, whatever else is said.
            Shape::Wordy => place == BESIDE && sense == Sense::Sure,
            Shape::Key => place == BESIDE && (is_named || signs.brief || signs.sign),
            Shape::Letters => place >= LOOSE && (is_named || signs.sign),
            Shape::Spoken => place >= LOOSE && self.is_alone && sense >= Sense::Once,
            Shape::Small => place == BESIDE && is_named,
            Shape::Quiet => place >= LOOSE && sense >= Sense::Once,
        }
    }

    /// Just a "code" needs something that speaks for it.
    fn worth_of_a_plain_code(
        &self,
        named: &Named,
        candidate: &Candidate,
        said: Words,
        signs: &Signs,
        is_joining: bool,
    ) -> Option<u32> {
        use Word::*;
        let Self { near, wide, subject, .. } = *self;
        let Signs { brief, sign, near_sign, typed, asked, kept, proof, pick } = *signs;
        let is_digits = candidate.is_digits();
        if wide.has(&[Meeting]) && !brief {
            return None;
        }
        if proof && named.sense >= Sense::Unsure {
            return Some(80);
        }
        let voucher = near.has(&[Sale]) && !is_joining || wide.has(&[Sale]) && !(brief || near_sign || is_joining);
        // "Code 482913 to pay 48.29 EUR"
        let is_for_payment = [For, Pay, Money].iter().all(|word| self.own.has(&[*word])) && named.place == BESIDE && is_digits;
        let booking = wide.has(&[Trade, Money, Pay]) && !(brief || near_sign || asked || kept || pick || is_for_payment);
        // "Error 5032, code 77310"
        let something_else = said.has(&[Other]) && !(brief || asked || pick) || said.has(&[Error]) && !brief;
        if voucher || booking || something_else {
            return None;
        }
        let signs = [brief, near_sign, typed, kept].iter().filter(|sign| **sign).count();
        // Below the code are signatures and addresses: "Your Kite support", "14 Harbour Street".
        let is_free = || !wide.has(&[Trade, Pay, Account, Error]) && !self.about.has(&[Other, Hotline]);
        match named.sense {
            Sense::Vague => (signs > 1).then_some(40),
            // The whole mail is "482913 is your Kite code".
            Sense::Unsure | Sense::Weak if is_digits && self.is_terse && is_free() => Some(20),
            Sense::Unsure => (is_digits && (signs > 0 || pick)).then_some(40),
            _ if brief || sign || pick || is_for_payment => Some(40),
            _ if !is_digits => None,
            _ if typed || kept || near.has(&[Asked, Confirm, Access]) || (said | subject).has(&[Password]) => Some(40),
            _ if self.is_announced && is_free() && (named.place >= NEAR || self.is_only) => Some(20),
            _ => None,
        }
    }

    /// In India a "PIN code" is a postal code, and has six digits.
    fn is_postal(&self, candidate: &Candidate) -> bool {
        candidate.text.len() == 6
            && candidate.text.starts_with(|c: char| ('1'..='8').contains(&c))
            && !self.own.has(&[Word::Is, Word::Link])
            && !self.near.has(&[Word::Pick, Word::Parcel])
            && !self.is_announced
    }
}
