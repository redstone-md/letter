# Getting started

Ready programs are under [Installing](install.md). This page builds Letter from its source.

## Prerequisites

- Stable Rust, tested with 1.100.
- macOS: Xcode with its command line tools. From Xcode 26 on the compiler for Metal is a
  download of its own: `xcodebuild -downloadComponent MetalToolchain`.
- Windows: Visual Studio Build Tools with the C++ workload.
- Debian or Ubuntu:

```bash
sudo apt-get install build-essential libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev libfreetype-dev
```

Linux also needs a Vulkan or OpenGL driver, and a Secret Service such as GNOME Keyring
or KWallet for passwords.

## Run

```bash
cargo run -- --demo
```

The demo shows sample mail in memory and writes no mail to disk. `--demo --tour` begins with
the [tour](domains/welcome.md#the-tour). Without `--demo` Letter greets you and helps to
[set up your mail](domains/welcome.md):

```bash
cargo run --release
```

## Connecting a mailbox

Letter first offers the mailboxes that it finds in
[other mail programs](domains/accounts.md#import). To connect one by hand, enter the address: Letter recognises the [service](domains/accounts.md#mail-services),
also behind a company domain, and shows how it signs in.

- Gmail and Google Workspace: press **Sign in with Google**. A build without a
  [client ID](domains/accounts.md#registering-letter) asks for an app password instead.
- iCloud, Yahoo and some others want an app password. The form opens the page
  that creates it.
- Outlook.com and Microsoft 365: press **Sign in with Microsoft**. This needs a
  [client ID](domains/accounts.md#registering-letter).
- Other providers: servers are guessed as `imap.<domain>` and
  `smtp.<domain>`. Press **Servers** to enter `host` or `host:port`. Ports 143
  and 587 use STARTTLS, others TLS. A server on `localhost` is used without
  encryption. The user names are there too, for servers that do not take the address.
- An own domain at iCloud: the form also asks for your `@icloud.com` address.
- If the service refuses the password, the form lists what to check.

## First look

After the first mailbox Letter opens the first look in place of Now: how far each mailbox is
read, what may still need you among old mail, and two buttons. **Start from today** keeps older
unread mail in Mail and Search but out of every count; **Keep it all as it is** counts
everything. Both can be taken back, and the date can be changed in Settings. Nothing changes on
the servers.

Now shows dates of the next seven days first, then what was missed lately. Alerts of one kind
and cases whose time is long over are folded into one line each.

Reading does change the server, as in other mail programs: a mail that you open is marked as
read there. [What changes on the server](domains/mail.md#changes) lists all of it.

## Dry run

`letter dry-run`, or `cargo run -- dry-run` in the source, tries the rules on your real mail
and writes one local HTML report: the cases
Letter would raise, how many lines a day stand in Unclear and why, mailboxes that could not be
read, time, memory and disk.

- It only reads. Nothing on the servers is marked, moved or sent, and Letter's own cases,
  settings and mail stay as they are.
- It downloads the mail once more into the folder `dry-run` beside Letter's data and deletes it
  at the end. When it is killed, the next run deletes it.
- Ctrl+C stops reading. The report is then finished within about a minute and says how many
  mails were not judged a second time. A second Ctrl+C ends at once and leaves it unfinished.
- "Read, except 2 damaged mails" means that everything else is here. The server could not hand
  over these two, or they are empty.
- The report holds names and addresses of senders, the addresses of your own mailboxes, and
  dates. Subjects and sentences are in it only with
  `--with-text`. Read it before you give it to somebody.

| Option | Meaning |
|---|---|
| `--report <FILE>` | Where to write. Without it `letter-dry-run-<date>-<time>.html` in the downloads folder |
| `--with-text` | Adds subjects and the decisive sentences |
| `--mailbox <ADDRESS>` | Only this mailbox; may be given several times |
| `--minutes <MINUTES>` | Stops after so long, 1 to 1440; 120 without it |
| `--language <TAG>` | [Language](interface-languages.md) of the report, such as `de`; without it that of Letter |
| `--no-open` | Does not open the report in the browser |

### Dry run on Windows

The zip of a [release](install.md#windows) holds the program, so nothing has to be installed. It
needs Windows 10 (1903) or 11, 64 bit.

Data of an earlier Letter: copy `%APPDATA%\Redstone\Letter` and `%LOCALAPPDATA%\Redstone\Letter`
before the first start, because the earlier program can only read the file of cases once
this one has opened it. A dry run leaves both as they are, so begin with it and skip step 3.

1. [Extract the zip](install.md#windows) to a folder such as `C:\Letter`.
2. Look at the demo in PowerShell:

   ```powershell
   cd C:\Letter
   .\letter --demo
   ```

3. Start `letter.exe` and connect the mailboxes, by hand or from Thunderbird or Mailspring. The
   dry run signs in with what you enter here.
4. End Letter: close the window, and choose **Quit** in the menu of the icon beside the clock if
   it is there. Some servers allow few connections at a time.
5. Begin with one mailbox and ten minutes:

   ```powershell
   .\letter-cli dry-run --mailbox you@example.com --minutes 10
   ```

   The report opens in the browser and renews itself every half minute until the run is over.
6. Then read all of them. Ctrl+C stops early and still finishes the report
   within about a minute:

   ```powershell
   .\letter-cli dry-run
   ```

7. Look at three things: is a mail missing among the cases that needed you, does Unclear stay
   below 30 lines a day, and is any mailbox listed under "Not read".

`letter-cli` is Letter for terminals: a Windows program is made either for windows or for the
console. It takes the same commands. `letter dry-run` works too, but opens a console window of
its own, and `letter-cli` without a command starts `letter`. Keep both in one folder.

In the source, `cargo run -- dry-run` does the same.

## Shortcuts

Use Cmd instead of Ctrl on macOS.

| Keys | Action |
|---|---|
| Ctrl+N | New message |
| Ctrl+K | Find mail, files, people, places and commands |
| Ctrl+F | The same field, limited to what is open |
| F1 | The keys that work here |
| Ctrl+1, Ctrl+2, Ctrl+3 | Now, mail, messenger |
| Ctrl+Z | Undo the last action |
| Ctrl+R, F5 | Check for mail |
| Ctrl+S | Save the chosen file, or else the message; not while you write |
| Ctrl+B | Fold or unfold the sidebar |
| Ctrl+, | Settings |
| Ctrl+Q | Quit Letter, also when it goes on without its window |
| ↑ ↓, J K | Previous, next case, message or chat |
| Enter | Open it |
| D | Done: the case is closed, no mail moves |
| L | Later: until a time, or until they answer |
| N | Needs me: a mail becomes a case |
| S | Stay visible: mail like this never asks again. An open case stays as it is |
| B | Spam, or not spam |
| W | Why it stands here, and how to change that |
| R, Shift+R | Reply, reply to all |
| F | Forward |
| O | Open the saved address of their panel |
| P | Star |
| E, Delete | Archive, delete; in the trash Delete is for ever and asks first |
| X | Tick the mail; E, M, V, P and Delete then mean all ticked ones, D, L, N, S and B up to 200. Above ten, or out of sight, a plan comes first |
| Shift+↑, Shift+↓, Ctrl+A | Tick a range, or the whole list |
| M | Read or unread |
| V | Move to a folder |
| Home, End | First and last mail of the list |
| Page Up, Page Down | Go through the list, a page or a chat |
| C | Copy the code, amount or case number of a mail |
| Shift+C | Copy the code that came last, wherever you are |
| G, then N M P | Now, mail, messenger |
| G, then U L D A J | Unclear, later, drafts, accounts, journal |
| G, then T | Top of the list |
| Space, Page Down | Turn an open message by a page; with Shift+Space or Page Up back |
| Tab, Enter | Next link of an open message, follow it |
| Ctrl+Enter | Send. In chats Enter sends and Shift+Enter breaks the line |
| Escape | One step back |

While you write:

| Keys | Action |
|---|---|
| Ctrl+Z, Ctrl+Shift+Z | Undo and redo, word by word |
| Ctrl+Shift+L, Ctrl+Shift+O | Bullet list, numbered list |
| Ctrl+Shift+Q | Quote |
| Ctrl+B, Ctrl+Shift+K | Bold, link |

Letters act outside of text fields, and on every keyboard layout. When several
letters come like a typed word, Letter takes back what they did, also the read
marks and an answer they began, returns to where you were and offers to search
for the word.

In the command field `>` shows only commands, and limits such as `from:`,
`has:file` and `is:unread` become chips. Enter opens the chosen line, and Ctrl+S
saves a file. A command typed on the wrong keyboard layout is found as well.

## Known limits

On Linux with X11 the window library wakes 63 times a second to look for events, also
while nothing happens. That costs about 0 % of a processor and draws no frame, but it
keeps a laptop from sleeping deeply. It is part of GPUI and cannot be switched off from
here.

## The program for Windows

On Windows `cargo build --release` leaves `letter.exe` and `letter-cli.exe` in
`target\release`. It needs the Windows SDK, which comes with the C++ workload, for its shader
compiler. The runtime of Visual C++ becomes part of the programs. The packages of a
[release](releasing.md) are made this way.

On Linux this makes a zip for trying things out and its SHA-256 in `target`:

```bash
sudo apt-get install mingw-w64 nasm wine64 curl unzip zip
rustup target add x86_64-pc-windows-gnu
packaging/windows/build.sh
```

The script downloads Microsoft's shader compiler from NuGet and runs it in wine. Both programs
import only DLLs that belong to Windows.

## Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

GitHub Actions runs them on Linux, macOS and Windows, for pull requests, `main` and release
branches.

Some tests are ignored without a flag, because they run against a real IMAP server. They start
their own Dovecot from a temporary directory, so they need Linux, `dovecot-imapd` and root:

```bash
cargo test -p letter-mail --test servers -- --ignored
cargo test -p letter-app dry_run -- --ignored
```

`packaging/licences/build.sh` writes the notices of all libraries again after a change of
`Cargo.lock`. It needs [cargo-about](https://github.com/EmbarkStudios/cargo-about) and stops at
a licence that nobody has read yet. The notices of the Rust standard library, mingw-w64 and
winpthreads stand in `crates/letter-app/assets/licences/compilers.txt` and are kept by hand.

`measure_corpus` runs collections of invented mail through the real rules and
prints how much important mail was reached, false alerts, dates and time. Each
collection is a `.jsonl` file with one mail a line. `LETTER_FAILURES` is
optional and names a folder for the lists of failures:

```bash
LETTER_CORPUS=/path/to/collections LETTER_FAILURES=/path/to/lists \
    cargo run -p letter-attention --example measure_corpus
```
