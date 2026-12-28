use super::*;

struct Typist {
    guard: KeyGuard,
    now: Instant,
}

impl Typist {
    fn new() -> Self {
        Self {
            guard: KeyGuard::default(),
            now: Instant::now(),
        }
    }

    fn tap(&mut self, key: &str, text: &str, after: u64, actions: usize) -> Verdict {
        self.now += Duration::from_millis(after);
        let verdict = self.guard.press(key, Some(text), self.now, actions);
        self.guard.release(key);
        verdict
    }
}

#[test]
fn a_held_key_acts_once_and_an_arrow_key_repeats() {
    let mut guard = KeyGuard::default();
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
    let mut guard = KeyGuard::default();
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
fn quick_commands_are_no_words() {
    let mut typist = Typist::new();
    for _ in 0..8 {
        assert_eq!(typist.tap("j", "j", 60, 0), Verdict::Pass);
    }
    for key in ["d", "n", "s", "d", "n", "s"] {
        assert_eq!(typist.tap(key, key, 180, 0), Verdict::Pass);
    }
}
