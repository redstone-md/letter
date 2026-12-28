//! Words with which mail programs introduce an earlier message.

/// Last words of the line before a quote, "On … Ann wrote:".
const ATTRIBUTION_ENDINGS: &[&str] = &[
    "wrote:",
    "пишет:",
    "писал:",
    "писала:",
    "писал(а):",
    "писали:",
    "написал:",
    "написала:",
    "написал(а):",
    "пише:",
    "писав:",
    "писав(ла):",
    "написав:",
    "написав(ла):",
    "napsal:",
    "napsala:",
    "napsal(a):",
    "píše:",
    "napísal:",
    "napísala:",
    "napísal(a):",
    "schrieb:",
    "napisał:",
    "napisała:",
    "napisał(a):",
    "pisze:",
    "írta:",
];

/// A line that says "what follows was forwarded", without its dashes.
const FORWARD_TITLES: &[&str] = &[
    "forwarded message",
    "begin forwarded message",
    "пересылаемое сообщение",
    "пересланное сообщение",
    "перенаправленное сообщение",
    "переадресованное сообщение",
    "начало переадресованного сообщения",
    "начало пересылаемого сообщения",
    "переслане повідомлення",
    "переслане повідомлення від",
    "пересланий лист",
    "початок пересланого повідомлення",
    "початок переадресованого повідомлення",
    "přeposlaná zpráva",
    "přeposlaný e-mail",
    "přesměrovaná zpráva",
    "začátek přeposlané zprávy",
    "preposlaná správa",
    "weitergeleitete nachricht",
    "anfang der weitergeleiteten nachricht",
    "wiadomość przekazana dalej",
    "przekazana wiadomość",
    "továbbított üzenet",
];

/// The same for a message that was either answered or forwarded.
const ORIGINAL_TITLES: &[&str] = &[
    "original message",
    "original appointment",
    "исходное сообщение",
    "оригинальное сообщение",
    "первоначальное сообщение",
    "вихідне повідомлення",
    "оригінальне повідомлення",
    "початкове повідомлення",
    "původní zpráva",
    "původní e-mail",
    "originální zpráva",
    "pôvodná správa",
    "ursprüngliche nachricht",
    "originalnachricht",
    "wiadomość oryginalna",
    "oryginalna wiadomość",
    "eredeti üzenet",
];

const FROM_LABELS: &[&str] = &[
    "from",
    "от",
    "от кого",
    "отправитель",
    "від",
    "від кого",
    "відправник",
    "od",
    "odesílatel",
    "odosielateľ",
    "von",
    "feladó",
];

const OTHER_LABELS: &[&str] = &[
    "sent",
    "date",
    "to",
    "cc",
    "отправлено",
    "дата",
    "кому",
    "копия",
    "надіслано",
    "відправлено",
    "копія",
    "odesláno",
    "datum",
    "komu",
    "kopie",
    "odoslané",
    "dátum",
    "gesendet",
    "an",
    "wysłano",
    "wysłane",
    "data",
    "do",
    "dw",
    "elküldve",
    "küldve",
    "címzett",
];

/// Every program writes this line, also when the subject is empty.
const SUBJECT_LABELS: &[&str] = &[
    "subject",
    "тема",
    "předmět",
    "predmet",
    "betreff",
    "temat",
    "tárgy",
];

const START_WORDS: &[&str] = &["start", "begin", "начало", "початок", "začátek", "anfang"];
const END_WORDS: &[&str] = &["end", "конец", "кінець", "konec", "ende"];
const EVIDENCE_WORDS: &[&str] = &[
    "log",
    "logs",
    "details",
    "complaint",
    "evidence",
    "report",
    "лог",
    "логи",
    "лога",
    "логов",
    "жалоба",
    "жалобы",
    "скарга",
    "скарги",
    "данные",
    "данных",
    "дані",
    "даних",
    "stížnost",
    "stížnosti",
    "záznam",
    "záznamu",
    "podrobnosti",
    "podrobností",
    "protokoll",
    "beschwerde",
];

/// Longer lines are prose, not titles.
const MAX_TITLE: usize = 160;
const RULE_CHARACTERS: &[char] = &['-', '=', '*', '_', '#', '~', '–', '—'];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Title {
    Forward,
    Original,
}

/// Reads a line such as `-------- Forwarded message --------`.
pub(super) fn title(line: &str) -> Option<Title> {
    if line.len() > MAX_TITLE {
        return None;
    }
    let words = line.trim_matches(|sign: char| {
        RULE_CHARACTERS.contains(&sign) || sign.is_whitespace() || sign == ':'
    });
    // A title stands out; the bare words may begin a sentence.
    if words.len() == line.len() {
        return None;
    }
    let words = words.to_lowercase();
    if FORWARD_TITLES.contains(&words.as_str()) {
        Some(Title::Forward)
    } else {
        ORIGINAL_TITLES
            .contains(&words.as_str())
            .then_some(Title::Original)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Label {
    From,
    Subject,
    Other,
}

/// Reads a line of a copied message head, such as `*Sent:* Monday`.
pub(super) fn label(line: &str) -> Option<Label> {
    let (name, _) = line.split_once(':')?;
    if name.len() > MAX_TITLE {
        return None;
    }
    let name = name.trim_matches(['*', ' ', '\u{a0}']).to_lowercase();
    if FROM_LABELS.contains(&name.as_str()) {
        Some(Label::From)
    } else if SUBJECT_LABELS.contains(&name.as_str()) {
        Some(Label::Subject)
    } else {
        OTHER_LABELS
            .contains(&name.as_str())
            .then_some(Label::Other)
    }
}

pub(super) fn ends_attribution(line: &str) -> bool {
    let line = line.trim_end();
    let Some(last) = line.split_whitespace().next_back() else {
        return false;
    };
    if last.len() > MAX_TITLE || !last.ends_with(':') {
        return false;
    }
    ATTRIBUTION_ENDINGS.contains(&last.to_lowercase().as_str())
        // "28.12.2026, 10:00, "Ann" <ann@example.com>:"
        || (line.len() <= 2 * MAX_TITLE && line.ends_with(">:") && has_date(line))
}

/// Whether a sentence ends here. "2026 г." is a date, not an end.
pub(super) fn ends_sentence(line: &str) -> bool {
    let last = line.split_whitespace().next_back().unwrap_or_default();
    last.ends_with(['.', '!', '?']) && last.chars().count() > 3
}

/// Whether a line speaks to the reader, which names and addresses do not.
pub(super) fn is_prose(line: &str) -> bool {
    const WORDS: usize = 4;
    const LONG: usize = 60;
    line.ends_with([',', '!', '?'])
        || (line.split_whitespace().nth(WORDS - 1).is_some()
            && (ends_sentence(line) || line.chars().count() >= LONG))
}

/// Whether a line holds numbers that are not part of an address.
pub(super) fn has_date(line: &str) -> bool {
    line.split_whitespace()
        .any(|word| !word.contains('@') && word.contains(|sign: char| sign.is_ascii_digit()))
}

pub(super) fn is_rule(line: &str) -> bool {
    line.len() >= 5 && line.chars().all(|sign| RULE_CHARACTERS.contains(&sign))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fence {
    Start,
    End,
}

/// Reads a line such as `-- start of the technical details --`, with which
/// providers set off the complaint they pass on.
pub(super) fn fence(line: &str) -> Option<Fence> {
    let is_ruled = |sign: Option<char>| sign.is_some_and(|sign| RULE_CHARACTERS.contains(&sign));
    if line.len() > MAX_TITLE
        || !is_ruled(line.chars().next())
        || !is_ruled(line.chars().next_back())
    {
        return None;
    }
    let line = line.to_lowercase();
    let mut words = line
        .split(|sign: char| !sign.is_alphanumeric())
        .filter(|word| !word.is_empty());
    let first = words.next()?;
    let names_evidence = words.any(|word| EVIDENCE_WORDS.contains(&word));
    if !names_evidence {
        None
    } else if START_WORDS.contains(&first) {
        Some(Fence::Start)
    } else {
        END_WORDS.contains(&first).then_some(Fence::End)
    }
}
