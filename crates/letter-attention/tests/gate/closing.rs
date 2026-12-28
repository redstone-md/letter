//! The closing cases of `gate2.py`: the raise rules run first, and only an
//! ending stated as a fact closes.

use letter_attention::{CaseState, Ledger};

use crate::world::{Mail, Mailbox};

#[test]
fn only_a_stated_ending_closes_a_ticket() {
    let cases = [
        (
            false,
            "If we do not hear from you, this ticket will be closed and the server locked in 24 \
             hours.",
        ),
        (
            false,
            "Ticket #417 closed: no answer received, the IP has been locked.",
        ),
        (false, "Your ticket will be closed on Friday."),
        (false, "The ticket was not closed."),
        (false, "Если вы не ответите, обращение будет закрыто."),
        (false, "Pokud neodpovíte, tiket bude uzavřen."),
        (true, "Ticket #417 has been closed. Thank you."),
        (true, "Ваше обращение закрыто. Спасибо."),
        (true, "Звернення закрито."),
        (true, "Váš tiket byl uzavřen."),
    ];
    for (closes, text) in cases {
        let mailbox = Mailbox::new();
        // Three mails in some weeks make the provider a known one.
        for day in [60, 40, 20] {
            mailbox.deliver(&Mail::plain(-24 * day, "News", "Everything is fine here."));
        }
        let ticket = Mail::plain(
            0,
            "Complaint [Ticket#417]",
            "Please send us your statement within 24 hours, or your server will be locked.",
        );
        mailbox.deliver(&ticket);
        let state = || {
            let case = mailbox.book.case_of(&ticket.key()).expect("asked");
            case.expect("a case").state
        };
        assert_eq!(state(), CaseState::NeedsMe, "{text}");

        mailbox.deliver(&Mail::plain(5, "Re: Complaint [Ticket#417]", text));

        let expected = if closes {
            CaseState::Done
        } else {
            CaseState::NeedsMe
        };
        assert_eq!(state(), expected, "{text}");
    }
}
