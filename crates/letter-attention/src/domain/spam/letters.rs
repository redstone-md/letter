//! Tells "ibqyqx" from the names and words of people.

/// How rarely a letter (column) follows another (row), from 0 for "often" to 9
/// for "never", on a logarithmic scale. Counted over 95,000 words and names of
/// invented mail in all languages, without accents and in Latin letters.
const RARITY: [&[u8; 26]; 26] = [
    b"44336545343332647232446764",
    b"25662864256375288256367947",
    b"29582892263474288454377955",
    b"26642765265454259345356954",
    b"45435545454332657233546664",
    b"27962365257475289353376857",
    b"27662744357464379344365947",
    b"26652678355354268363355948",
    b"35343545543332357333546674",
    b"16651688365654379744269977",
    b"26672787364365289334257949",
    b"26642656245354368744356947",
    b"24762775266545249645387957",
    b"26432536254673377633467845",
    b"54435545444332547233435774",
    b"28672675366375249254388968",
    b"35873787457576585545058758",
    b"25542655254544368443356955",
    b"36362664263455348632356954",
    b"26772774265565379343356655",
    b"44434545444332549223456664",
    b"17671878265584279456479935",
    b"26462865275564368445595927",
    b"26472774266668328783387558",
    b"34333444443333347333455954",
    b"24642855264453359554345945",
];
/// Shorter rows are initials.
const SHORTEST: usize = 6;
/// Tenths of the mean rarity. 7 of 10,000 words reach the first, none of 4,000
/// names; two rows of chance letters out of three do.
const ODD: usize = 45;
/// None of 32,000 words but a misspelt Welsh one reaches it.
const RANDOM: usize = 54;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Look {
    Plain,
    Odd,
    Random,
}

/// The oddest row of letters in the part before the @.
pub(super) fn look(email: &str) -> Look {
    let local = email.split_once('@').map_or("", |(local, _)| local);
    let local = local.to_ascii_lowercase();
    let rows = local.split(|sign: char| !sign.is_ascii_lowercase());
    rows.filter(|row| row.len() >= SHORTEST && !is_number(row))
        .map(look_of)
        .max()
        .unwrap_or(Look::Plain)
}

/// "bafbafc" is a piece of a number in the digits 0 to f.
fn is_number(row: &str) -> bool {
    row.bytes().all(|sign| sign <= b'f')
}

fn look_of(row: &str) -> Look {
    let index = |sign: u8| usize::from(sign - b'a');
    let pairs = row.as_bytes().windows(2);
    let rarity: usize = pairs
        .map(|pair| usize::from(RARITY[index(pair[0])][index(pair[1])] - b'0'))
        .sum();
    let mean = rarity * 10 / (row.len() - 1);
    match mean {
        RANDOM.. => Look::Random,
        ODD.. => Look::Odd,
        _ => Look::Plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_of_chance_letters_are_no_names() {
        for local in ["uqlyvfxx", "ibqyqx", "info.xkvzqw"] {
            assert_eq!(
                look(&format!("{local}@shop.example")),
                Look::Random,
                "{local}"
            );
        }
        for local in [
            "krzysztof.brzeczyszczykiewicz",
            "peter.lindqvist",
            "hysbysfwrdd",
            "wkbauer",
            "zmrzlikova",
            "2b28d5a84bedbfd7",
            "bcfafcb",
            "smtp",
            "",
        ] {
            assert_eq!(
                look(&format!("{local}@firm.example")),
                Look::Plain,
                "{local}"
            );
        }
    }
}
