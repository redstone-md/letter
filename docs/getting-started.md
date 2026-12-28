# Getting started

## Prerequisites

- Stable Rust, tested with 1.100.
- macOS: Xcode with its command line tools.
- Windows: Visual Studio Build Tools with the C++ workload.
- Debian or Ubuntu:

```bash
sudo apt-get install build-essential libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev libfreetype-dev
```

Linux also needs a Vulkan driver, and a Secret Service such as GNOME Keyring
or KWallet for passwords.

## Run

```bash
cargo run -- --demo
```

The demo shows sample mail in memory and writes nothing to disk. Without
`--demo` Letter asks for a mailbox:

```bash
cargo run --release
```

## Connecting a mailbox

Enter the address: Letter recognises the [service](domains/accounts.md#mail-services),
also behind a company domain, and shows how it signs in.

- Gmail, iCloud, Yahoo and some others want an app password. The form opens the page
  that creates it.
- Outlook.com and Microsoft 365: press **Sign in with Microsoft**. This needs a
  [client ID](domains/accounts.md#registering-letter).
- Other providers: servers are guessed as `imap.<domain>` and
  `smtp.<domain>`. Press **Servers** to enter `host` or `host:port`. Ports 143
  and 587 use STARTTLS, others TLS. A server on `localhost` is used without
  encryption.

## Shortcuts

Use Cmd instead of Ctrl on macOS.

| Keys | Action |
|---|---|
| Ctrl+N | New message |
| Ctrl+F | Search |
| Ctrl+1, Ctrl+2, Ctrl+3 | Now, mail, messenger |
| Ctrl+Z | Undo the last action |
| Ctrl+R, F5 | Check for mail |
| Ctrl+B | Fold or unfold the sidebar |
| Ctrl+, | Settings |
| ↑ ↓, J K | Previous, next case, message or chat |
| Enter | Open it |
| D | Done: the case is closed, no mail moves |
| L | Later: until a time, or until they answer |
| N | Needs me: a mail becomes a case |
| S | Stay visible: mail like this never asks again. An open case stays as it is |
| B | Spam, or not spam |
| W | Why it stands here, and how to change that |
| R | Reply |
| O | Open the saved address of their panel |
| P | Star |
| E, Delete | Archive, delete |
| G, then N M P | Now, mail, messenger |
| G, then U L D A | Unclear, later, drafts, accounts |
| G, then T | Top of the list |
| Ctrl+Enter | Send. In chats Enter sends and Shift+Enter breaks the line |
| Escape | One step back |

Letters act outside of text fields, and on every keyboard layout. When several
letters come as fast as typing, Letter takes back what they did and offers to
search for the word.

## Known limits

On Linux with X11 the window library wakes 63 times a second to look for events, also
while nothing happens. That costs about 0 % of a processor and draws no frame, but it
keeps a laptop from sleeping deeply. It is part of GPUI and cannot be switched off from
here.

## Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

GitHub Actions checks Linux on pull requests and on `main`. Start the workflow
by hand to check macOS and Windows as well: their minutes cost more.

One test runs against a real IMAP server. It starts its own Dovecot from a
temporary directory, so it needs `dovecot-imapd` and root:

```bash
cargo test -p letter-mail --test servers -- --ignored
```

`measure_corpus` runs collections of invented mail through the real rules and
prints how much important mail was reached, false alerts, dates and time. Each
collection is a `.jsonl` file with one mail a line. `LETTER_FAILURES` is
optional and names a folder for the lists of failures:

```bash
LETTER_CORPUS=/path/to/collections LETTER_FAILURES=/path/to/lists \
    cargo run -p letter-attention --example measure_corpus
```
