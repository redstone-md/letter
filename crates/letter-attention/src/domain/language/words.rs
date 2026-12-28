//! The small words that tell one language from its neighbours.

use crate::model::finding::Language;

/// What people answer in a word or two. Only a text made of nothing else is
/// recognised by them.
pub(super) const SHORT_ANSWERS: [(Language, &[&str]); 4] = [
    (
        Language::English,
        &[
            "ok", "okay", "yes", "no", "thanks", "thank", "you", "many", "very", "much", "fine",
            "great", "agreed", "done", "got", "it", "all", "good", "perfect", "sure", "see", "bye",
            "hi", "hello", "dear", "cheers", "sounds", "will", "do", "well", "received",
        ],
    ),
    (
        Language::Russian,
        &[
            "да",
            "нет",
            "ок",
            "окей",
            "хорошо",
            "спасибо",
            "большое",
            "понял",
            "поняла",
            "понятно",
            "ясно",
            "договорились",
            "отлично",
            "супер",
            "привет",
            "пока",
            "готово",
            "принято",
            "согласен",
            "согласна",
            "вам",
            "тебе",
            "получил",
            "получила",
        ],
    ),
    (
        Language::Ukrainian,
        &[
            "так",
            "ні",
            "ок",
            "добре",
            "дякую",
            "дуже",
            "зрозумів",
            "зрозуміла",
            "зрозуміло",
            "ясно",
            "домовились",
            "домовилися",
            "чудово",
            "супер",
            "привіт",
            "бувай",
            "готово",
            "згоден",
            "згодна",
            "вам",
            "тобі",
            "отримав",
            "отримала",
        ],
    ),
    (
        Language::Czech,
        &[
            "ano",
            "ne",
            "ok",
            "jo",
            "dobře",
            "dobrý",
            "den",
            "díky",
            "moc",
            "děkuji",
            "děkuju",
            "jasně",
            "rozumím",
            "domluveno",
            "platí",
            "super",
            "výborně",
            "skvělé",
            "ahoj",
            "hotovo",
            "souhlasím",
            "mějte",
            "se",
            "mám",
            "to",
        ],
    ),
];
/// Small English words that are no words in Czech, Polish, German or Dutch.
pub(super) const ENGLISH: [&str; 30] = [
    "and", "are", "be", "been", "can", "did", "for", "from", "has", "have", "how", "if", "it",
    "me", "my", "not", "of", "our", "please", "thank", "thanks", "that", "the", "this", "we",
    "what", "will", "with", "you", "your",
];
/// Small Czech words that Slovak and Polish write differently.
pub(super) const CZECH: [&str; 9] = [
    "jsme", "jsem", "jste", "jsou", "není", "nebo", "pokud", "díky", "který",
];
/// The same without accents, which statistics take for Slovene or Croatian.
/// Two of them settle it.
pub(super) const PLAIN_CZECH: [&str; 10] = [
    "jsme", "jsem", "jste", "jsou", "neni", "nebo", "pokud", "ktery", "jeste", "protoze",
];
/// Small Ukrainian words that are no words in Russian.
pub(super) const UKRAINIAN: [&str; 14] = [
    "як",
    "що",
    "щоб",
    "бо",
    "чи",
    "від",
    "ось",
    "але",
    "або",
    "це",
    "цей",
    "якщо",
    "ще",
    "добрий",
];
/// Small Russian words that are no words in Bulgarian or Ukrainian.
pub(super) const RUSSIAN: [&str; 16] = [
    "что",
    "чтобы",
    "если",
    "только",
    "пожалуйста",
    "здравствуйте",
    "спасибо",
    "нужно",
    "можно",
    "сейчас",
    "здесь",
    "письмо",
    "ответ",
    "ваш",
    "ваша",
    "когда",
];
