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
    assert!(guard.press_in_field("r"));
    guard.release("r");
    assert!(!guard.press_in_field("r"));
    assert!(!guard.press_in_field("r"));
    // Enter in a field closes a sheet, and the page is below it.
    assert!(!guard.press_in_field("enter"));
    assert_eq!(guard.press("enter", None, now, 0), Verdict::Stop);
}

#[test]
fn words_are_taken_as_text_in_the_script_they_were_typed_in() {
    let mut typist = Typist::new();
    assert_eq!(typist.tap("d", "в", 900, 7), Verdict::Pass);
    assert_eq!(typist.tap("s", "ы", 90, 8), Verdict::Pass);
    assert_eq!(typist.tap("n", "т", 90, 9), Verdict::Pass);
    let typed = |text: &str| Verdict::Typed {
        text: text.to_owned(),
        since: 7,
    };
    assert_eq!(typist.tap("e", "у", 90, 10), typed("выту"));
    assert_eq!(typist.tap("e", "у", 300, 10), typed("вытуу"));
    assert_eq!(typist.tap("d", "в", 900, 10), Verdict::Pass);
}

#[test]
fn a_word_goes_on_in_the_field_that_one_of_its_letters_opened() {
    let mut typist = Typist::new();
    for (key, actions) in [("i", 3), ("n", 3), ("v", 4)] {
        assert_eq!(typist.tap(key, key, 90, actions), Verdict::Pass);
    }
    let now = typist.now + Duration::from_millis(90);
    let typed = Verdict::Typed {
        text: "invo".to_owned(),
        since: 3,
    };
    let guard = &mut typist.guard;
    assert_eq!(guard.press_in_sheet("o", Some("o"), now), Some(typed));
    // V and the name of a folder, by a quick hand.
    let mut typist = Typist::new();
    assert_eq!(typist.tap("v", "v", 900, 3), Verdict::Pass);
    let now = typist.now + Duration::from_millis(90);
    assert_eq!(typist.guard.press_in_sheet("t", Some("t"), now), None);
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
