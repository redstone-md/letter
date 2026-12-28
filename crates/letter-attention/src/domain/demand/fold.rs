//! One spelling for capitals, accents and the many apostrophes.

/// Signs inside a word that nobody sees: soft hyphens, joiners and accents
/// written as characters of their own.
pub fn is_dropped(sign: char) -> bool {
    matches!(sign,
        '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' | '\u{300}'..='\u{36f}')
}

/// The plain form of a letter; `None` when it has none in the folded text.
///
/// Czech is often written without its accents, and й, ї, ё also arrive as two
/// characters, so both sides of a comparison lose them.
pub fn fold(sign: char) -> Option<char> {
    if is_dropped(sign) || "'’ʼ`".contains(sign) {
        return None;
    }
    let lower = sign.to_lowercase().next().unwrap_or(sign);
    Some(match lower {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ą' | 'ă' => 'a',
        'č' | 'ç' | 'ć' => 'c',
        'ď' => 'd',
        'é' | 'ě' | 'è' | 'ê' | 'ë' | 'ę' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ľ' | 'ĺ' | 'ł' => 'l',
        'ň' | 'ñ' | 'ń' => 'n',
        'ó' | 'ô' | 'ö' | 'ò' | 'õ' | 'ő' => 'o',
        'ř' | 'ŕ' => 'r',
        'š' | 'ś' | 'ș' | 'ş' => 's',
        'ť' | 'ț' | 'ţ' => 't',
        'ú' | 'ů' | 'ü' | 'ù' | 'û' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ž' | 'ź' | 'ż' => 'z',
        'ё' => 'е',
        'й' => 'и',
        'ї' => 'і',
        'ґ' => 'г',
        other => other,
    })
}
