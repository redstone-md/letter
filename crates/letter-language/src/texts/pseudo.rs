//! English that looks foreign: accents on every letter, a third more length,
//! and brackets that show where a text was cut or glued.

const PLAIN: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
const ACCENTED: &str = "áƀçđéƒĝĥîĵķļɱñöþɋŕšţûṽŵẋýžÅƁÇĐÉƑĜĤÎĴĶĻṀÑÖÞɊŔŠŢÛṼŴẊÝŽ";
const FILLING: &str = " ẅıđěŕ ţěẋţ őñ ţĥě šçŕěěñ ẅıţĥőûţ ěñđ";

pub fn stretch(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut stretched = String::from("[");
    let mut is_place = false;
    let mut before = ' ';
    for sign in text.chars() {
        is_place = is_place && before != '}' || (before == '%' && sign == '{');
        let index = PLAIN.find(sign).filter(|_| !is_place);
        let accented = index.and_then(|index| ACCENTED.chars().nth(index));
        stretched.push(accented.unwrap_or(sign));
        before = sign;
    }
    let extra = (text.chars().count() * 2).div_ceil(5);
    stretched.extend(FILLING.chars().cycle().take(extra));
    stretched.push(']');
    stretched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_gets_longer_and_keeps_its_places() {
        let text = stretch("%{count} new mails, %{time}");
        assert!(text.starts_with("[%{count} ñéŵ ɱáîļš, %{time}"), "{text}");
        assert!(text.chars().count() > 35);
    }
}
