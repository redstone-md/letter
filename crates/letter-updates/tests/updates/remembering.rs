use chrono::TimeDelta;
use letter_updates::{Updates, Version};

use crate::world::{RUNNING, Release, World};

fn is_put_off(letter: &Updates) -> bool {
    letter.known().quiet_until.is_some()
}

#[tokio::test]
async fn later_is_quiet_for_this_version_and_some_days() {
    let world = World::new().await;
    world.publish(&[Release::new("1.10.0")]);
    let letter = world.letter(RUNNING);
    letter.ask_now().await.expect("an answer");
    assert!(!is_put_off(&letter));
    letter.put_off(&Version::new(1, 10, 0)).expect("noted");
    assert!(is_put_off(&world.letter(RUNNING)));

    world.publish(&[Release::new("1.11.0"), Release::new("1.10.0")]);
    letter.ask_now().await.expect("an answer");
    assert!(!is_put_off(&letter), "another version");
    letter.put_off(&Version::new(1, 11, 0)).expect("noted");
    world.wait(TimeDelta::days(3));
    assert!(!is_put_off(&letter), "some days later");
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
