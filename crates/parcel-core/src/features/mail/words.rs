//! Compares words as people do: without capitals and without accents.

/// Lower case without accents, for example `Entwürfe` as `entwurfe`.
pub fn fold(text: &str) -> String {
    let mut plain = String::with_capacity(text.len());
    for letter in text.chars().flat_map(char::to_lowercase) {
        match letter {
            // Accents that stand behind their letter.
            '\u{300}'..='\u{36f}' => {}
            'à'..='å' | 'ā' | 'ă' | 'ą' | 'ǎ' | 'ạ'..='ặ' => plain.push('a'),
            'æ' => plain.push_str("ae"),
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => plain.push('c'),
            'ď' | 'đ' | 'ð' => plain.push('d'),
            'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' | 'ẹ'..='ệ' => plain.push('e'),
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => plain.push('g'),
            'ĥ' | 'ħ' => plain.push('h'),
            'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' | 'ỉ' | 'ị' => plain.push('i'),
            'ĵ' => plain.push('j'),
            'ķ' => plain.push('k'),
            'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => plain.push('l'),
            'ñ' | 'ń' | 'ņ' | 'ň' => plain.push('n'),
            'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' | 'ơ' | 'ọ'..='ợ' => plain.push('o'),
            'œ' => plain.push_str("oe"),
            'ŕ' | 'ŗ' | 'ř' => plain.push('r'),
            'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => plain.push('s'),
            'ß' => plain.push_str("ss"),
            'ţ' | 'ť' | 'ŧ' | 'ț' => plain.push('t'),
            'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' | 'ư' | 'ụ'..='ự' => plain.push('u'),
            'ŵ' => plain.push('w'),
            'ý' | 'ÿ' | 'ŷ' | 'ỳ'..='ỹ' => plain.push('y'),
            'ź' | 'ż' | 'ž' => plain.push('z'),
            'ά' => plain.push('α'),
            'έ' => plain.push('ε'),
            'ή' => plain.push('η'),
            'ί' | 'ϊ' | 'ΐ' => plain.push('ι'),
            'ό' => plain.push('ο'),
            'ύ' | 'ϋ' | 'ΰ' => plain.push('υ'),
            'ώ' => plain.push('ω'),
            'ς' => plain.push('σ'),
            'ё' => plain.push('е'),
            'й' => plain.push('и'),
            other => plain.push(other),
        }
    }
    plain
}

/// The folded words of a name or an address. `ana.belle@x.example` has four.
pub fn split(text: &str) -> Vec<String> {
    fold(text).split(|letter: char| !letter.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_owned).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_and_capitals_do_not_count() {
        for (text, plain) in [
            ("Entwürfe", "entwurfe"),
            ("Éléments envoyés", "elements envoyes"),
            ("GÖNDERİLMİŞ", "gonderilmis"),
            ("Thư đã gửi", "thu da gui"),
            ("Wysłane", "wyslane"),
            ("Απεσταλμένα", "απεσταλμενα"),
            ("e\u{301}te\u{301}", "ete"),
            ("Straße", "strasse"),
            ("収信", "収信"),
        ] {
            assert_eq!(fold(text), plain, "{text}");
        }
        assert_eq!(split("Zoë O'Hara <zoe.ohara@x.example>"), ["zoe", "o", "hara", "zoe", "ohara", "x", "example"]);
    }
}
