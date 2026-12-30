//! Which saved replies of a file are new here.

use std::collections::{HashMap, hash_map::Entry};

use letter_settings::SavedReply;

use crate::infrastructure::foreign::name_in;

/// Compared by their names, whatever the case.
#[derive(Default)]
pub(super) struct NewReplies {
    /// Without their files. A path from elsewhere is never opened.
    pub new: Vec<SavedReply>,
    /// The names of those that say something else here.
    pub kept: Vec<String>,
    /// The names of the files that `new` had.
    pub lost_files: Vec<String>,
}

impl NewReplies {
    pub fn among(file: &[SavedReply], here: &[SavedReply]) -> Self {
        let key = |reply: &SavedReply| reply.name.trim().to_lowercase();
        let mut known: HashMap<_, _> = here.iter().map(|reply| (key(reply), reply)).collect();
        let mut found = Self::default();
        for reply in file {
            match known.entry(key(reply)) {
                Entry::Occupied(known) if says_the_same(known.get(), reply) => {}
                Entry::Occupied(_) => found.kept.push(reply.name.clone()),
                Entry::Vacant(place) => {
                    place.insert(reply);
                    let files = reply.files.iter();
                    found
                        .lost_files
                        .extend(files.map(|path| name_in(&path.to_string_lossy())));
                    found.new.push(SavedReply {
                        files: Vec::new(),
                        ..reply.clone()
                    });
                }
            }
        }
        found
    }
}

fn says_the_same(one: &SavedReply, other: &SavedReply) -> bool {
    (&one.language, &one.subject, &one.text) == (&other.language, &other.subject, &other.text)
}
