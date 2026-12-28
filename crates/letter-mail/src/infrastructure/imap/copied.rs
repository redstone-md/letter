//! `COPYUID`: where moved and copied messages went (RFC 4315, 3).

use std::collections::HashMap;

use async_imap::imap_proto::{Response, ResponseCode, rfc4315::UidSetMember};

/// No command of ours names more messages than this, so a longer answer is
/// broken or hostile.
const MOST: u64 = 10_000;

/// New UIDs by the old ones; empty when the server did not tell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Copied {
    /// The numbering of the target folder.
    pub uid_validity: Option<u32>,
    pub uids: HashMap<u32, u32>,
}

impl Copied {
    /// `COPY` tells it with its result, `MOVE` before that (RFC 6851, 4.3).
    pub(super) fn heed(&mut self, response: &Response<'_>) {
        let (Response::Done { outcome, .. } | Response::Data { outcome, .. }) = response else {
            return;
        };
        let Some(ResponseCode::CopyUid(uid_validity, from, to)) = &outcome.code else {
            return;
        };
        self.join(*uid_validity, from, to);
    }

    /// Adds what the next command told.
    pub fn extend(&mut self, other: Self) {
        if other.uid_validity.is_some() {
            if self
                .uid_validity
                .is_some_and(|known| other.uid_validity != Some(known))
            {
                // The target was numbered anew in between.
                self.uids.clear();
            }
            self.uid_validity = other.uid_validity;
            self.uids.extend(other.uids);
        }
    }

    fn join(&mut self, uid_validity: u32, from: &[UidSetMember], to: &[UidSetMember]) {
        let count = length(from);
        if count != length(to) || count > MOST {
            tracing::warn!("the server's list of moved messages does not add up");
            return;
        }
        self.extend(Self {
            uid_validity: Some(uid_validity),
            uids: each(from).zip(each(to)).collect(),
        });
    }
}

fn length(set: &[UidSetMember]) -> u64 {
    set.iter()
        .map(|member| match member {
            UidSetMember::Uid(_) => 1,
            UidSetMember::UidRange(range) => {
                u64::from(range.end().saturating_sub(*range.start())) + 1
            }
        })
        .sum()
}

/// In the order that the server gave, which is what joins the two lists.
fn each(set: &[UidSetMember]) -> impl Iterator<Item = u32> {
    set.iter().flat_map(|member| match member {
        UidSetMember::Uid(uid) => *uid..=*uid,
        UidSetMember::UidRange(range) => range.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(answer: &str) -> Copied {
        let mut copied = Copied::default();
        let (_, response) = Response::parse(answer.as_bytes()).expect("an answer");
        copied.heed(&response);
        copied
    }

    #[test]
    fn the_two_lists_are_joined_in_the_order_of_the_server() {
        let copied = told("* OK [COPYUID 38505 304,319:320 3956:3958] Moved\r\n");
        assert_eq!(copied.uid_validity, Some(38505));
        assert_eq!(
            copied.uids,
            HashMap::from([(304, 3956), (319, 3957), (320, 3958)])
        );

        let mixed = told("A1 OK [COPYUID 7 9,2 30,31] Done\r\n");
        assert_eq!(mixed.uids, HashMap::from([(9, 30), (2, 31)]));
    }

    #[test]
    fn a_list_that_does_not_add_up_is_no_list() {
        assert_eq!(
            told("* OK [COPYUID 7 1:3 5:6] Moved\r\n"),
            Copied::default()
        );
        let endless = "* OK [COPYUID 7 1:4294967295 1:4294967295] Moved\r\n";
        assert_eq!(told(endless), Copied::default());
        assert_eq!(told("* OK Moved\r\n"), Copied::default());
    }
}
