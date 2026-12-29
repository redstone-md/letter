use super::*;

struct Typist {
    guard: KeyGuard<usize>,
    now: Instant,
}

impl Typist {
    fn new() -> Self {
        Self {
            guard: KeyGuard::default(),
            now: Instant::now(),
        }
    }

    fn tap(&mut self, key: &str, text: &str, after: u64, actions: usize) -> Verdict<usize> {
        self.now += Duration::from_millis(after);
        let verdict = self.guard.press(key, Some(text), self.now, actions);
        self.guard.release(key);
        verdict
    }
}

#[test]
fn a_held_key_acts_once_and_an_arrow_key_repeats() {
    let mut guard = KeyGuard::<usize>::default();
    let now = Instant::now();
    assert_eq!(guard.press("d", Some("d"), now, 0), Verdict::Pass);
    assert_eq!(guard.press("d", Some("d"), now, 1), Verdict::Stop);
    // The next key goes down before this one comes up.
    assert_eq!(guard.press("j", Some("j"), now, 1), Verdict::Pass);
    guard.release("d");
    assert_eq!(guard.press("j", Some("j"), now, 1), Verdict::Pass);
    guard.release("j");
    assert_eq!(guard.press("d", Some("d"), now, 1), Verdict::Pass);
}

#[test]
fn a_held_key_does_not_go_on_where_the_focus_went() {
    let mut guard = KeyGuard::<usize>::default();
    let now = Instant::now();
    // R opens an answer.
    assert_eq!(guard.press("r", Some("r"), now, 0), Verdict::Pass);
    assert_eq!(guard.press_in_field("r", Some("r"), now), Verdict::Stop);
    guard.release("r");
    assert_eq!(guard.press_in_field("r", Some("r"), now), Verdict::Pass);
    assert_eq!(guard.press_in_field("r", Some("r"), now), Verdict::Pass);
    // Enter in a field closes a sheet, and the page is below it.
    assert_eq!(guard.press_in_field("enter", None, now), Verdict::Pass);
    assert_eq!(guard.press("enter", None, now, 0), Verdict::Stop);
}

#[test]
fn words_are_taken_as_text_in_the_script_they_were_typed_in() {
    let mut typist = Typist::new();
    assert_eq!(typist.tap("d", "в", 900, 7), Verdict::Pass);
    assert_eq!(typist.tap("s", "ы", 90, 8), Verdict::Pass);
    assert_eq!(typist.tap("n", "т", 90, 9), Verdict::Pass);
    let began = typist.now - Duration::from_millis(180);
    let typed = |text: &str| {
        Verdict::Typed(Words {
            text: text.to_owned(),
            since: 7,
            began,
            written: 0,
        })
    };
    assert_eq!(typist.tap("e", "у", 90, 10), typed("выту"));
    assert_eq!(typist.tap("e", "у", 300, 10), typed("вытуу"));
    assert_eq!(typist.tap("d", "в", 900, 10), Verdict::Pass);
}

#[test]
fn quick_commands_are_no_words() {
    let mut typist = Typist::new();
    for _ in 0..8 {
        assert_eq!(typist.tap("j", "j", 60, 0), Verdict::Pass);
    }
    for key in ["d", "n", "s", "d", "n", "s"] {
        assert_eq!(typist.tap(key, key, 180, 0), Verdict::Pass);
    }
}

/// The words that a run of letters became, each `gap` milliseconds after the
/// one before.
fn typed_at(gap: u64, word: &str) -> Option<String> {
    let mut typist = Typist::new();
    let letters = word.split("").filter(|letter| !letter.is_empty());
    let verdicts = letters.map(|letter| {
        let key = if letter == " " { "space" } else { letter };
        typist.tap(key, letter, gap, 0)
    });
    match verdicts.last() {
        Some(Verdict::Typed(words)) => Some(words.text),
        _ => None,
    }
}

#[test]
fn a_slow_word_is_a_word_and_a_slow_round_through_the_list_is_none() {
    for word in ["invoice", "delete", "smlouva", "like"] {
        assert_eq!(typed_at(200, word).as_deref(), Some(word));
        assert_eq!(typed_at(90, word).as_deref(), Some(word));
    }
    for keys in ["jdjdke", "ddddd", "jjdkke"] {
        assert_eq!(typed_at(200, keys), None, "{keys}");
    }
}

#[test]
fn short_words_and_signs_belong_to_what_is_typed() {
    for text in [
        "how are you",
        "e-mail",
        "to be",
        "2 new ones",
        "it's in 2025",
    ] {
        // A sign alone begins nothing, because no command came before it.
        let known = text.trim_start_matches(|sign: char| !sign.is_alphabetic());
        for gap in [90, 200] {
            assert_eq!(typed_at(gap, text).as_deref(), Some(known), "at {gap}");
        }
    }
    // Reading on with Space, and moving.
    assert_eq!(typed_at(90, "j j k j "), None);
    assert_eq!(typed_at(200, "j e j d "), None);
}

#[test]
fn enter_after_words_looks_for_them_and_delete_deletes_nothing() {
    let mut typist = Typist::new();
    for letter in ["m", "a", "i", "l"] {
        typist.tap(letter, letter, 90, 0);
    }
    assert_eq!(typist.tap("delete", "", 900, 0), Verdict::Stop);
    let search = Verdict::<usize>::Search("mail".into());
    assert_eq!(typist.tap("enter", "", 900, 0), search);
    assert_eq!(typist.tap("enter", "", 900, 0), Verdict::Pass);
    assert_eq!(typist.tap("delete", "", 900, 0), Verdict::Pass);
}

#[test]
fn a_word_goes_on_in_the_sheet_that_one_of_its_letters_opened() {
    let mut typist = Typist::new();
    for (key, actions) in [("i", 3), ("n", 3), ("v", 4)] {
        assert_eq!(typist.tap(key, key, 90, actions), Verdict::Pass);
    }
    let mut last = Verdict::Pass;
    for letter in ["o", "i"] {
        typist.now += Duration::from_millis(90);
        let (guard, now) = (&mut typist.guard, typist.now);
        last = guard.press_in_field(letter, Some(letter), now);
        guard.release(letter);
    }
    let Verdict::Typed(words) = last else {
        panic!("no words");
    };
    // The O was written before the I showed that a word goes on.
    let found = (words.text.as_str(), words.since, words.written);
    assert_eq!(found, ("invoi", 3, 1));
}

/// R opened an answer; what follows after `pause` goes into its field.
fn after_r(pause: u64, gap: u64) -> Verdict<usize> {
    let mut typist = Typist::new();
    typist.tap("r", "r", 900, 0);
    let mut last = Verdict::Pass;
    for (index, letter) in ["e", "p", "o"].into_iter().enumerate() {
        let after = if index == 0 { pause } else { gap };
        typist.now += Duration::from_millis(after);
        let (guard, now) = (&mut typist.guard, typist.now);
        last = guard.press_in_field(letter, Some(letter), now);
        guard.release(letter);
    }
    last
}

#[test]
fn a_word_that_opened_an_answer_leaves_it_and_an_answer_stays() {
    for gap in [80, 200] {
        let Verdict::Typed(words) = after_r(gap, gap) else {
            panic!("no words at {gap}");
        };
        // The last letter is stopped before it is written.
        assert_eq!((words.text.as_str(), words.written), ("repo", 2));
    }
    assert_eq!(after_r(240, 100), Verdict::Pass);
    assert_eq!(after_r(600, 100), Verdict::Pass);
}

#[test]
fn a_slow_program_does_not_hide_a_word() {
    let mut typist = Typist::new();
    typist.tap("r", "r", 900, 0);
    // The first letter waited until the mail was drawn, the others came with it.
    typist.guard.held_up = Duration::from_millis(700);
    let mut last = Verdict::Pass;
    for (letter, after) in [("e", 700), ("p", 2), ("o", 2)] {
        typist.now += Duration::from_millis(after);
        let (guard, now) = (&mut typist.guard, typist.now);
        last = guard.press_in_field(letter, Some(letter), now);
        guard.release(letter);
    }
    assert!(matches!(last, Verdict::Typed(words) if words.written == 2));
}

#[test]
fn a_pause_before_the_answer_counts_also_when_the_program_is_busy() {
    let mut typist = Typist::new();
    typist.tap("r", "r", 900, 0);
    typist.guard.held_up = Duration::from_millis(60);
    for (letter, after) in [("h", 2800), ("e", 60), ("l", 60), ("p", 60)] {
        typist.now += Duration::from_millis(after);
        let (guard, now) = (&mut typist.guard, typist.now);
        let verdict = guard.press_in_field(letter, Some(letter), now);
        guard.release(letter);
        assert_eq!(verdict, Verdict::Pass);
    }
}
