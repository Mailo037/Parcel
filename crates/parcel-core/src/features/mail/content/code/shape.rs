//! What could be a code, judged by its looks alone.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Digits,
    /// Digits that are more likely a year or a date.
    Year,
    /// Digits that may be the time of day: `0930`.
    Time,
    /// Capital letters and digits.
    Mixed,
    /// The same with a word in it, as in vouchers: `SPRING25`.
    Wordy,
    /// Letters and a number, as in the keys of a tracker: `NORD-4821`.
    Key,
    /// Only capital letters, and no word: `KXD-RWP`.
    Letters,
    /// The same, but it could be words: `ABC-DEF`, `NOT-SET`.
    Spoken,
    /// Small letters and digits.
    Small,
    /// Small letters with hardly a digit, alone in their line.
    Quiet,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// Ready to be copied.
    pub text: String,
    pub shape: Shape,
}

impl Candidate {
    /// Whether both could stand in one list.
    pub fn is_like(&self, other: &Self) -> bool {
        let is_number = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
        self.text.len() == other.text.len() && is_number(&self.text) == is_number(&other.text)
    }

    /// Whether nothing in it can be read as a word.
    pub fn is_digits(&self) -> bool {
        matches!(self.shape, Shape::Digits | Shape::Time)
    }
}

/// Something with digits in it, or a candidate without any.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Candidate(Candidate),
    /// Too short for a code.
    Little,
    /// `12:30`
    Clock,
    /// Belongs to a phone number, a date, a name of a file and so on.
    Other,
    Money,
    Percent,
    Minutes,
}

const VOWELS: [char; 5] = ['A', 'E', 'I', 'O', 'U'];
const MONEY: &str = "$€£¥₹₽₴₺₩฿₫₪₸₦₱";
/// Chinese, Japanese and Korean put these behind the number they count.
const COUNTERS: &str = "年月日号號元円圓원년월일時时点點秒个個人名件枚回本台歳岁階층호명개번万萬億亿千";

/// The value of a digit in any of the scripts that people use in mail.
pub fn digit(c: char) -> Option<char> {
    const ZEROS: [char; 6] = ['0', '\u{660}', '\u{6f0}', '\u{966}', '\u{e50}', '\u{ff10}'];
    ZEROS.iter().find_map(|zero| char::from_digit(u32::from(c).checked_sub(u32::from(*zero)).filter(|value| *value < 10)?, 10))
}

/// A quick look, because most sentences have nothing to look at.
pub fn may_be_in(text: &str) -> bool {
    let mut capitals = 0;
    let has = text.bytes().any(|byte| {
        capitals = if byte.is_ascii_uppercase() || byte == b'-' { capitals + 1 } else { 0 };
        capitals == 5 || byte.is_ascii_digit()
    });
    has || quiet(text).is_some() || !text.is_ascii() && text.chars().any(|c| digit(c).is_some())
}

/// `dkfmz-gjsoe` and `k7xwpqdr`. They look like words, so they must be all there is.
fn quiet(line: &str) -> Option<Candidate> {
    let is_letters = |part: &str| part.len() == 5 && part.bytes().all(|byte| byte.is_ascii_lowercase());
    let is_pair = || line.split_once('-').is_some_and(|(one, two)| is_letters(one) && is_letters(two));
    let is_word = || {
        (6..=8).contains(&line.len())
            && line.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
            && line.bytes().filter(u8::is_ascii_digit).count() == 1
            // "mp4files" and "week2"
            && !line.contains(['a', 'e', 'i', 'o', 'u'])
    };
    (is_pair() || is_word()).then(|| Candidate { text: line.into(), shape: Shape::Quiet })
}

/// A line that only holds one sign of a code, or up to three digits of it, or the hyphen between them.
pub fn is_part(line: &str) -> bool {
    if line.len() > 9 {
        return false;
    }
    let mut chars = line.chars();
    match (chars.next(), chars.next()) {
        (Some(only), None) => digit(only).is_some() || only.is_ascii_uppercase() || matches!(only, '-' | '–'),
        _ => line.chars().count() <= 3 && line.chars().all(|c| digit(c).is_some()),
    }
}

/// Reads what starts at this place of a text that went through [`super::pieces::clean`], and where it ends.
/// None when it is a word.
pub fn read(text: &str, at: usize) -> Option<(Token, usize)> {
    if at == 0
        && let Some(candidate) = quiet(text)
    {
        return Some((Token::Candidate(candidate), text.len()));
    }
    let run = run(text, at);
    let is = |good: fn(&u8) -> bool| run.as_bytes().iter().all(good);
    if run.len() == 1
        && let Some(found) = singles(text, at)
    {
        return Some(found);
    }
    if is(u8::is_ascii_digit) {
        return Some(number(text, at));
    }
    let has_digit = run.bytes().any(|byte| byte.is_ascii_digit());
    if is(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit()) {
        return capitals(text, at, run, has_digit);
    }
    if !has_digit {
        return None;
    }
    let end = at + run.len();
    let digits = run.bytes().filter(u8::is_ascii_digit).count();
    let is_small = is(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    // "4829px"
    let has_unit = run.trim_start_matches(|c: char| c.is_ascii_digit()).len() + digits == run.len();
    // "a1b2c3d" is the short name of a commit.
    let is_hash = run.len() >= 7 && is(u8::is_ascii_hexdigit);
    if is_small && !has_unit && !is_hash && (6..=8).contains(&run.len()) && digits >= 2 && is_free(text, at, end) {
        return Some((Token::Candidate(Candidate { text: run.into(), shape: Shape::Small }), end));
    }
    Some((if run.len() < 4 { Token::Little } else { Token::Other }, end))
}

/// The letters and digits from here on, as far as they are ASCII.
fn run(text: &str, at: usize) -> &str {
    let rest = &text[at..];
    &rest[..rest.bytes().position(|byte| !byte.is_ascii_alphanumeric()).unwrap_or(rest.len())]
}

fn starts_digit(text: &str) -> bool {
    text.as_bytes().first().is_some_and(u8::is_ascii_digit)
}

/// A code with room between all of its signs: `4 8 2 - 9 1 3`.
fn singles(text: &str, at: usize) -> Option<(Token, usize)> {
    let mut code = String::new();
    let mut end = at;
    let mut next = at;
    loop {
        let sign = run(text, next);
        if sign.len() != 1 || !sign.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit()) {
            break;
        }
        if code.len() <= 8 {
            code.push_str(sign);
        }
        end = next + 1;
        next = end + if text[end..].starts_with(" - ") { 3 } else { 1 };
        if !text[end..].starts_with(' ') {
            break;
        }
    }
    let digits = code.bytes().filter(u8::is_ascii_digit).count();
    let shape = match (digits, code.len()) {
        (_, 9..) => return Some((Token::Other, end)),
        (4..=8, length) if digits == length => Shape::Digits,
        (1.., 5..=8) if digits < code.len() => Shape::Mixed,
        _ => return None,
    };
    is_free(text, at, end).then_some((Token::Candidate(Candidate { text: code, shape }), end))
}

/// What follows `116` in the numbers for help that are the same all over Europe. German banks put `116 116` into a box.
const HELP_LINES: [&str; 6] = ["000", "006", "111", "116", "117", "123"];

/// Digits, with everything that belongs to them.
fn number(text: &str, at: usize) -> (Token, usize) {
    let (first, end, is_plain) = piece(text, at);
    if !is_plain {
        if is_clock(&text[at..end]) {
            return (Token::Clock, end);
        }
        let halves: Vec<&str> = text[at..end].split('-').collect();
        let is_code = matches!(halves[..], [one, two] if one.len() == two.len() && matches!(one.len(), 3 | 4))
            && !halves.iter().all(|half| is_year(half))
            && !halves.iter().all(|half| is_time(half));
        return if is_code { finished(text, at, end, halves.concat()) } else { finished(text, at, end, String::new()) };
    }
    // The groups that follow with a space between.
    let mut groups = vec![(first, end)];
    let mut rest = end;
    while groups.len() < 10 {
        let gap = if first <= 3 && text[rest..].starts_with(" - ") { 3 } else { 1 };
        if !text[rest..].starts_with(' ') || !text.get(rest + gap..).is_some_and(starts_digit) {
            break;
        }
        let (length, end, is_plain) = piece(text, rest + gap);
        if !is_plain {
            break;
        }
        groups.push((length, end));
        rest = end;
    }
    let equal = groups.iter().take_while(|(length, _)| *length == first).count();
    let total: usize = groups.iter().map(|(length, _)| length).sum();
    let last = groups[groups.len() - 1].1;
    let is_area_code =
        || text[..at].ends_with('(') && text[last..].strip_prefix(')').is_some_and(|rest| starts_digit(rest.trim_start()));
    let is_phone = text[..at].ends_with('+')
        || is_area_code()
        || is_behind_area_code(text, at)
        || text[at..].starts_with('0') && first <= 5 && equal < groups.len() && total >= 7
        || groups.len() > 2 && total >= 9 && groups.iter().all(|(length, _)| *length <= 4);
    let wanted = match first {
        2 if groups.len() == equal && matches!(equal, 3 | 4) => equal,
        // "482 913 10 minutes" goes on with another number, "500 600 70 80" is a phone number.
        3 | 4 if equal == 2 && (groups.len() == 2 || groups.len() == 3 && groups[2].0 < 3) => 2,
        // "4829 137": half a code is worse than none.
        4 | 5 if equal == 1 && groups.len() > 1 => 0,
        4.. => 1,
        _ => 0,
    };
    let joined = |count: usize| text[at..groups[count - 1].1].replace([' ', '-'], "");
    let is_help_line = text[at..].strip_prefix("116 ").is_some_and(|rest| HELP_LINES.contains(&run(rest, 0)));
    let is_years = wanted == 2 && first == 4 && text[at..groups[1].1].split(' ').any(is_year);
    match wanted {
        3 | 4 if is_row(&text[at..last]) => (Token::Other, last),
        2 if is_help_line => (Token::Other, last),
        0 if first >= 4 || first == 3 && groups.len() == 2 => (Token::Other, last),
        _ if is_phone && wanted < 2 || equal > 2 && first > 2 => (Token::Other, last),
        0 => finished(text, at, end, String::new()),
        _ if is_years => finished(text, at, end, joined(1)),
        count => finished(text, at, groups[count - 1].1, joined(count)),
    }
}

/// `38 39 40` are sizes, and `30 12 26` is a day.
fn is_row(pairs: &str) -> bool {
    let pairs: Vec<u32> = pairs.split([' ', '-']).filter_map(|pair| pair.parse().ok()).collect();
    let is_day = |day: u32, month: u32| (1..=31).contains(&day) && (1..=12).contains(&month);
    match pairs[..] {
        [one, two, three] if (24..40).contains(&three) && (is_day(one, two) || is_day(two, one)) => true,
        [one, two, ..] => two > one && pairs.windows(2).all(|pair| pair[1].checked_sub(pair[0]) == Some(two - one)),
        _ => false,
    }
}

/// `9:30` or `09:30:15`
fn is_clock(text: &str) -> bool {
    let parts: Vec<&str> = text.split(':').collect();
    matches!(parts.len(), 2 | 3) && parts[0].len() <= 2 && parts[1..].iter().all(|part| part.len() == 2 && *part < "60")
}

/// One group of digits: its length, its end, and whether it is nothing but digits. `12.05.2026` is one group as well.
fn piece(text: &str, at: usize) -> (usize, usize, bool) {
    let mut end = at;
    let mut is_plain = true;
    loop {
        end += text.as_bytes()[end..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        let goes_on = text[end..].starts_with(['.', ',', ':', '/', '\'', '-']) && starts_digit(&text[end + 1..]);
        if !goes_on {
            return (end - at, end, is_plain);
        }
        is_plain = false;
        end += 1;
    }
}

/// `(030) 482913`
fn is_behind_area_code(text: &str, at: usize) -> bool {
    text[..at].trim_end().strip_suffix(')').is_some_and(|before| before.ends_with(|c: char| c.is_ascii_digit()))
}

/// The end of `,-` in "5000,- EUR" and of `.–` in "250.– CHF", which stand for no cents.
fn end_of_round_price(text: &str, end: usize) -> Option<usize> {
    let after = text[end..].strip_prefix([',', '.'])?;
    let rest = after.trim_start_matches(['-', '\u{2014}']);
    let is_price = rest.len() < after.len() && !rest.starts_with(char::is_alphanumeric);
    is_price.then(|| text.len() - rest.len())
}

/// Gives digits their meaning by the signs around them. Without a `code` they are something else.
fn finished(text: &str, at: usize, end: usize, code: String) -> (Token, usize) {
    let (before, after) = (&text[..at], &text[end..]);
    let has_money = before.strip_suffix(' ').unwrap_or(before).ends_with(|c| MONEY.contains(c));
    if has_money || after.strip_prefix(' ').unwrap_or(after).starts_with(|c| MONEY.contains(c)) {
        return (Token::Money, end);
    }
    if let Some(end) = end_of_round_price(text, end) {
        return (Token::Money, end);
    }
    if after.strip_prefix(' ').unwrap_or(after).starts_with(['%', '‰']) {
        return (Token::Percent, end);
    }
    if end - at < 4 && after.starts_with(['分', '분']) {
        return (Token::Minutes, end + '分'.len_utf8());
    }
    let shape = match () {
        () if is_year(&code) || is_date(&code) => Shape::Year,
        () if code.len() == 4 && code.as_str() < "2400" && &code[2..] < "60" => Shape::Time,
        () => Shape::Digits,
    };
    match code.len() {
        4..=8 if is_free(text, at, end) => (Token::Candidate(Candidate { text: code, shape }), end),
        _ if end - at < 4 && is_free(text, at, end) => (Token::Little, end),
        _ => (Token::Other, end),
    }
}

fn is_year(digits: &str) -> bool {
    digits.len() == 4 && (digits.starts_with("19") || digits.starts_with("20"))
}

/// `0600`, as in "open 0600-2200"
fn is_time(digits: &str) -> bool {
    digits.len() == 4 && &digits[..2] <= "24" && &digits[2..] < "60" && digits.ends_with(['0', '5'])
}

/// `20260512` or `12052026`
fn is_date(digits: &str) -> bool {
    let within = |from: usize, limit: u32| digits[from..from + 2].parse().is_ok_and(|value: u32| (1..=limit).contains(&value));
    digits.len() == 8
        && (is_year(&digits[..4]) && within(4, 12) && within(6, 31) || is_year(&digits[4..]) && within(0, 31) && within(2, 12))
}

/// Something in capital letters, perhaps with digits.
fn capitals(text: &str, at: usize, run: &str, has_digit: bool) -> Option<(Token, usize)> {
    let mut parts = vec![run];
    let mut end = at + run.len();
    // "2FA-Code"
    if has_digit
        && run.len() < 4
        && text[end..].strip_prefix('-').is_some_and(|rest| self::run(rest, 0).ends_with(|c: char| c.is_ascii_lowercase()))
    {
        return Some((Token::Little, end));
    }
    // No code has more, and something endless must not be read again from each of its parts.
    while parts.len() < 4 && text[end..].starts_with('-') {
        let next = self::run(text, end + 1);
        if next.is_empty() {
            break;
        }
        parts.push(next);
        end += 1 + next.len();
    }
    let has_digit = has_digit || parts.iter().any(|part| part.bytes().any(|byte| byte.is_ascii_digit()));
    let is_capital = parts.iter().all(|part| part.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit()));
    let something_else = has_digit.then_some((Token::Other, end));
    // "XX4821" and "XXXX-4821" hide the rest of a number.
    let is_hidden = || text[at..end].trim_start_matches('X').trim_start_matches('-').bytes().all(|byte| byte.is_ascii_digit());
    if !is_capital || !is_free(text, at, end) || text[at..end].contains("XXX") || run.starts_with("XX") && is_hidden() {
        return something_else;
    }
    let candidate = |text: String, shape, end| Some((Token::Candidate(Candidate { text, shape }), end));
    match parts[..] {
        // Google and Facebook.
        ["G" | "FB", digits] if (5..=8).contains(&digits.len()) && digits.bytes().all(|byte| byte.is_ascii_digit()) => {
            candidate(digits.into(), Shape::Digits, end)
        }
        [one, two] if one.len() == two.len() && matches!(one.len(), 3 | 4) => {
            let is_all = |part: &str, good: fn(&u8) -> bool| part.as_bytes().iter().all(good);
            let shape = match has_digit {
                true if is_all(one, u8::is_ascii_alphabetic) && is_all(two, u8::is_ascii_digit) => Shape::Key,
                true => Shape::Mixed,
                false if [one, two].iter().all(|part| part.contains(VOWELS)) => Shape::Spoken,
                false => Shape::Letters,
            };
            candidate(format!("{one}-{two}"), shape, end)
        }
        [one] if has_digit => {
            // "X7K 2PQ"
            let second = next_run(text, end);
            let is_mixed =
                |part: &str| part.bytes().any(|byte| byte.is_ascii_digit()) && part.bytes().any(|byte| byte.is_ascii_uppercase());
            let is_pair = matches!(one.len(), 3 | 4)
                && second.len() == one.len()
                && is_mixed(one)
                && is_mixed(second)
                && !second.contains(|c: char| c.is_ascii_lowercase());
            let mut last = if is_pair { end + 1 + second.len() } else { end };
            // "X7K2 PQ9M RT4W" and "X7K2 pq9m" are longer than what is known.
            if one.len() <= 5 && is_group(next_run(text, last), one.len()) {
                while is_group(next_run(text, last), one.len()) {
                    last += 1 + next_run(text, last).len();
                }
                return Some((Token::Other, last));
            }
            if !is_free(text, at, last) {
                return something_else;
            }
            if is_pair {
                return candidate(format!("{one}{second}"), Shape::Mixed, last);
            }
            match one.len() {
                4..=8 => candidate(one.into(), if has_word(one) { Shape::Wordy } else { Shape::Mixed }, end),
                ..4 => Some((Token::Little, end)),
                _ => something_else,
            }
        }
        // A word has a vowel.
        [one] if (5..=8).contains(&one.len()) && !one.contains(VOWELS) => candidate(one.into(), Shape::Letters, end),
        _ => something_else,
    }
}

/// The letters and digits behind a single space.
fn next_run(text: &str, end: usize) -> &str {
    if text[end..].starts_with(' ') { run(text, end + 1) } else { "" }
}

/// Whether this could be one more group of a code whose first one has this length.
fn is_group(next: &str, length: usize) -> bool {
    let has = |good: fn(&u8) -> bool| next.as_bytes().iter().any(good);
    (3..=5).contains(&next.len()) && has(u8::is_ascii_digit) && has(u8::is_ascii_alphabetic)
        || matches!(length, 3 | 4) && next.len() == length && !has(u8::is_ascii_lowercase)
}

/// `SPRING25`, `HEY10` or `BF2026`
fn has_word(text: &str) -> bool {
    let letters = text.trim_end_matches(|c: char| c.is_ascii_digit());
    let is_word = |part: &str| part.len() >= 4 && part.contains(VOWELS);
    let number = &text[letters.len()..];
    // Vouchers end with what they are worth.
    let is_worth = || {
        letters.len() >= 2
            && letters.bytes().all(|byte| byte.is_ascii_uppercase())
            && matches!(number, "5" | "10" | "15" | "20" | "25" | "30" | "40" | "50" | "100" | "2500")
    };
    text.split(|c: char| c.is_ascii_digit()).any(is_word) || is_year(number) || is_worth()
}

/// Whether nothing around says that this is a part of something longer, or stands for something else.
fn is_free(text: &str, at: usize, end: usize) -> bool {
    let (before, after) = (&text[..at], &text[end..]);
    let mut left = before.chars().rev();
    let mut right = after.chars();
    let (one_left, two_left) = (left.next(), left.next());
    let (one_right, two_right) = (right.next(), right.next());
    let is_alphanumeric = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let is_star = |c: &char| matches!(c, '*' | '•' | '·');
    // "•••• 4821" and "xxxx 4821"
    let hidden =
        before.strip_suffix(' ').map_or(0, |before| before.chars().rev().take_while(|c| is_star(c) || "xX".contains(*c)).count());
    let is_joined_left = match one_left {
        Some(' ') if hidden >= 2 => after.trim_start().chars().take_while(is_star).count() != hidden,
        // Hidden digits: "**4821". Around bold text there are as many on both sides.
        Some('*' | '•' | '·') => before.chars().rev().take_while(is_star).count() != after.chars().take_while(is_star).count(),
        Some('-') => is_alphanumeric(two_left),
        Some(c) => is_spaced(c) || "#№+_/\\~^°&@".contains(c) || MONEY.contains(c),
        None => false,
    };
    let is_joined_right = match one_right {
        Some('-' | '.' | ',' | ':') => is_alphanumeric(two_right),
        Some(c) => is_spaced(c) || "#_/\\+&=@°²³".contains(c) || MONEY.contains(c) || COUNTERS.contains(c),
        None => false,
    };
    !is_joined_left && !is_joined_right
}

/// Letters of a script that puts a space between a word and a number.
fn is_spaced(c: char) -> bool {
    c.is_alphanumeric()
        && !matches!(c, '\u{e00}'..='\u{e7f}' | '\u{1100}'..='\u{11ff}' | '\u{3040}'..='\u{30ff}' | '\u{3130}'..='\u{318f}' | '\u{3400}'..='\u{9fff}' | '\u{ac00}'..='\u{d7af}' | '\u{f900}'..='\u{faff}')
}
