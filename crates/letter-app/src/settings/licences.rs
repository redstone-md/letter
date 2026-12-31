//! The notices of everything that is part of the program. Their authors ask that
//! every copy has them. The package for Windows holds the same files, see
//! `packaging/windows/build.sh`.

use letter_attention::SmallReader;

/// Name and notice of each work: Letter itself, then the short ones first.
const WORKS: [(&str, &str); 7] = [
    ("Letter", include_str!("../../../../LICENSE")),
    ("Onest", include_str!("../../assets/fonts/OFL.txt")),
    ("Lucide", include_str!("../../assets/icons/LICENSE")),
    ("Small reader", SmallReader::LICENCES),
    (
        "Languages for translation",
        include_str!("../../assets/licences/translation-models.txt"),
    ),
    (
        "Compilers",
        include_str!("../../assets/licences/compilers.txt"),
    ),
    (
        "Libraries",
        include_str!("../../assets/licences/libraries.txt"),
    ),
];
/// Letters in a line. The list has rows of one height, so none may be wrapped.
const WIDTH: usize = 92;

/// All notices, line by line.
pub(super) fn lines() -> impl Iterator<Item = String> {
    WORKS.iter().flat_map(|(name, notice)| {
        let lines = notice.lines().filter(|line| !line.starts_with("```"));
        let title = [name.to_uppercase(), String::new()];
        title
            .into_iter()
            .chain(lines.flat_map(wrapped))
            .chain([String::new()])
    })
}

fn wrapped(line: &str) -> Vec<String> {
    if line.chars().count() <= WIDTH {
        return vec![line.to_owned()];
    }
    let mut lines = vec![String::new()];
    let words = line.split_whitespace().flat_map(|word| {
        let letters: Vec<_> = word.chars().collect();
        let parts = letters.chunks(WIDTH);
        parts.map(String::from_iter).collect::<Vec<_>>()
    });
    for word in words {
        let length = lines.last().map_or(0, |line| line.chars().count());
        if length > 0 && length + word.chars().count() >= WIDTH {
            lines.push(String::new());
        }
        if let Some(line) = lines.last_mut() {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&word);
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use std::{collections::HashSet, process::Command};

    use super::*;

    /// The libraries that end up in the program for one kind of computer.
    fn libraries(target: &str) -> Vec<String> {
        let tree = Command::new(env!("CARGO"))
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .args(["tree", "--locked", "--edges", "normal", "--prefix", "none"])
            .args(["--format", "{p}", "--target", target])
            .output()
            .expect("cargo runs");
        let problem = String::from_utf8_lossy(&tree.stderr);
        assert!(tree.status.success(), "{problem}");
        let tree = String::from_utf8(tree.stdout).expect("names are text");
        let names = tree.lines().filter_map(|line| {
            let (name, rest) = line.split_once(" v")?;
            let version = rest.split(' ').next()?;
            (!name.starts_with("letter-")).then(|| format!("- {name} {version}"))
        });
        names.collect()
    }

    /// After a change of `Cargo.lock`: `packaging/licences/build.sh`.
    #[test]
    fn every_library_of_the_program_has_its_notice() {
        let (_, notices) = WORKS[WORKS.len() - 1];
        let known: HashSet<_> = notices.lines().collect();
        for target in [
            "aarch64-apple-darwin",
            "x86_64-apple-darwin",
            "x86_64-pc-windows-gnu",
            "x86_64-pc-windows-msvc",
            "x86_64-unknown-linux-gnu",
        ] {
            let libraries = libraries(target);
            assert!(libraries.len() > 100, "{target}: {}", libraries.len());
            let missing: Vec<_> = libraries
                .iter()
                .filter(|library| !known.contains(library.as_str()))
                .collect();
            assert!(missing.is_empty(), "{target}: {missing:?}");
        }
    }

    #[test]
    fn whoever_made_a_part_of_the_program_is_named() {
        let lines: Vec<_> = lines().collect();
        for name in [
            "GNU GENERAL PUBLIC LICENSE",
            "Onest Project",
            "Lucide",
            "Firefox Translations",
            "Thomas van Dongen",
            "staoxiao",
            "gpui",
            "Rust Project Developers",
            "mingw-w64 project",
            "Lockless Inc.",
        ] {
            assert!(lines.iter().any(|line| line.contains(name)), "{name}");
        }
        assert!(lines.iter().all(|line| line.chars().count() <= WIDTH));
    }
}
