//! The notices of everything that is part of the program. Their authors ask that
//! every copy has them. The package for Windows holds the same files, see
//! `packaging/windows/build.sh`.

use letter_attention::SmallReader;

/// Name and notice of each work, the short ones first.
const WORKS: [(&str, &str); 4] = [
    ("Onest", include_str!("../../assets/fonts/OFL.txt")),
    ("Lucide", include_str!("../../assets/icons/LICENSE")),
    ("Small reader", SmallReader::LICENCES),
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
    use super::*;

    #[test]
    fn whoever_made_a_part_of_the_program_is_named() {
        let lines: Vec<_> = lines().collect();
        for name in [
            "Onest Project",
            "Lucide",
            "Thomas van Dongen",
            "staoxiao",
            "gpui",
        ] {
            assert!(lines.iter().any(|line| line.contains(name)), "{name}");
        }
        assert!(lines.iter().all(|line| line.chars().count() <= WIDTH));
    }
}
