//! The same commands for a terminal. A Windows program is either one with
//! windows or one with a console, so there have to be two.

fn main() -> std::process::ExitCode {
    letter_app::console()
}
