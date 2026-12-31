use letter_updates::{Answer, TrustedKeys, UpdateError, Updates};

use crate::world::{RUNNING, Release, World, new_keys};

#[tokio::test]
async fn a_letter_with_a_key_wants_its_signature_as_well() {
    let world = World::new().await;
    let (owner, forger) = (new_keys(), new_keys());
    let keys = TrustedKeys::parse(&owner.pk.to_base64()).expect("a key");
    let letter = || world.letter_with(&world.server.address, RUNNING, Some(keys.clone()));
    let ask = async |letter: Updates| letter.ask_now().await;
    let signed = |signer| Release {
        signer,
        ..Release::new("1.10.0")
    };

    // The owner signs after the release was published; until then it waits.
    world.publish(&[signed(None)]);
    let error = ask(letter()).await.expect_err("no signature");
    assert!(matches!(error, UpdateError::NoFile { .. }), "{error:?}");

    world.publish(&[signed(Some(forger))]);
    let error = ask(letter()).await.expect_err("a forger");
    assert!(matches!(error, UpdateError::NotSigned), "{error:?}");
    assert_eq!(letter().known().offer, None);

    world.publish(&[signed(Some(owner))]);
    let answer = ask(letter()).await.expect("an answer");
    assert!(matches!(answer, Answer::Newer(_)));
    assert!(letter().known().offer.is_some());
}
