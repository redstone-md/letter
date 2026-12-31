//! The helper as a program of its own, for the build that needs a newer
//! processor. `letter` does the same with an argument.

fn main() -> std::process::ExitCode {
    letter_translator::translate_lines()
}
