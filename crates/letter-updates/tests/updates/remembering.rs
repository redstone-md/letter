use chrono::TimeDelta;
use letter_updates::Version;

use crate::world::{RUNNING, Release, World};

#[tokio::test]
async fn later_is_quiet_for_this_version_and_some_days() {
    let world = World::new().await;
    world.publish(&[Release::new("1.10.0")]);
    let letter = world.letter(RUNNING);
    letter.ask_now().await.expect("an answer");
    assert!(!letter.known().is_put_off);
    letter.put_off(&Version::new(1, 10, 0)).expect("noted");
    assert!(world.letter(RUNNING).known().is_put_off);

    world.publish(&[Release::new("1.11.0"), Release::new("1.10.0")]);
    letter.ask_now().await.expect("an answer");
    assert!(!letter.known().is_put_off, "another version");
    letter.put_off(&Version::new(1, 11, 0)).expect("noted");
    world.wait(TimeDelta::days(3));
    assert!(!letter.known().is_put_off, "some days later");
}

#[tokio::test]
async fn a_version_is_announced_once() {
    let world = World::new().await;
    let version = Version::new(1, 10, 0);
    let may = |version: &Version| world.letter(RUNNING).may_announce(version).expect("noted");
    assert!(may(&version));
    assert!(!may(&version));
    assert!(may(&Version::new(1, 11, 0)));
}

#[tokio::test]
async fn the_first_start_of_a_new_version_tells_what_is_new_once() {
    let world = World::new().await;
    world.publish(&[Release::new("1.10.0")]);
    let old = world.letter(RUNNING);
    assert_eq!(old.note_start().expect("noted"), None, "a new installation");
    old.ask_now().await.expect("an answer");
    assert_eq!(old.note_start().expect("noted"), None);

    let new = world.letter("1.10.0");
    let arrived = new.note_start().expect("noted").expect("a new version");
    assert_eq!(arrived.version, Version::new(1, 10, 0));
    assert_eq!(arrived.notes, "### Added\n\n- What is new in 1.10.0.");
    assert_eq!(new.note_start().expect("noted"), None);
    // Who puts an old program in place again hears nothing of it.
    assert_eq!(world.letter(RUNNING).note_start().expect("noted"), None);
}
