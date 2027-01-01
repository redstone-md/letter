<div align="center">

<p>
<picture>
  <source media="(prefers-reduced-motion: no-preference) and (prefers-color-scheme: dark)" srcset="docs/assets/banner-dark-en-motion.webp">
  <source media="(prefers-reduced-motion: no-preference)" srcset="docs/assets/banner-light-en-motion.webp">
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark-en.webp">
  <img src="docs/assets/banner-light-en.webp" alt="Letter: the mail that needs you, pulled out of the pile. Yellow ribbons lead from three letters in a heap to their dates in the window of the program" width="100%">
</picture>
</p>

**English** · [Русский](README.ru.md)

[![CI](https://img.shields.io/github/actions/workflow/status/redstone-md/letter/ci.yml?branch=main&style=flat-square&label=CI&labelColor=1b2550)](https://github.com/redstone-md/letter/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/redstone-md/letter?include_prereleases&style=flat-square&label=release&labelColor=1b2550&color=1d4fd7)](https://github.com/redstone-md/letter/releases)
[![License: GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-1d4fd7?style=flat-square&labelColor=1b2550)](LICENSE)
[![Platforms: Windows, macOS, Linux](https://img.shields.io/badge/platforms-Windows_%7C_macOS_%7C_Linux-1d4fd7?style=flat-square&labelColor=1b2550)](docs/install.md)

Letter is a native mail client for Windows, macOS and Linux, written in Rust with [GPUI](https://www.gpui.rs).<br>
It reads all your mailboxes and puts first what needs an answer or an action, with the date and the reason.

<p>
<a href="https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-windows-x64-setup.exe"><img src="docs/assets/download/windows-en.svg" alt="Download for Windows 10 and 11" width="300"></a>
<a href="https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-macos-arm64.dmg"><img src="docs/assets/download/mac-apple-en.svg" alt="Download for a Mac with an M chip" width="300"></a>
<a href="https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-macos-x64.dmg"><img src="docs/assets/download/mac-intel-en.svg" alt="Download for a Mac with Intel" width="300"></a>
<a href="https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-linux-x64.deb"><img src="docs/assets/download/ubuntu-en.svg" alt="Download for Ubuntu and Debian" width="300"></a>
<a href="https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-linux-x64.tar.gz"><img src="docs/assets/download/linux-en.svg" alt="Download for other Linux" width="300"></a>
</p>

<p>Which Mac? Apple menu, <b>About This Mac</b>: the line <b>Chip</b> says Apple M…, or <b>Processor</b> says Intel.<br>
<a href="#download"><b>What to press after the download</b></a> · <a href="https://redstone-md.github.io/letter/"><b>See Letter at work on its website</b></a></p>

[Website](https://redstone-md.github.io/letter/) · [How&nbsp;it&nbsp;works](#how-it-works) · [Download](#download) · [Features](#features) · [Quick&nbsp;start](#quick-start) · [Usage](#usage) · [Configuration](#configuration)<br>
[Privacy](#privacy) · [Project&nbsp;structure](#project-structure) · [Documentation](#documentation) · [Contributing](#contributing) · [License](#license)

</div>

> [!IMPORTANT]
> **0.0.5 is an early version.** Keep your current mail program as well.
>
> - Letter can miss important mail. In the last test, on invented mail, 6 of 652 important messages went unnoticed. Make a [dry run](#dry-run) before you rely on it.
> - Of about 60 messages a day, 7 to 18 lines stay in Unclear and wait for your decision.
> - Letter has hardly been used on Windows yet, and on macOS only automatic tests have run.

## How it works

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/now-dark-en.webp">
  <img src="docs/assets/now-light-en.webp" alt="The page Now: six cases with the time left, below them seven unclear messages, and a timeline of all mail since yesterday evening" width="100%">
</picture>
</p>

Letter puts every incoming message in one place. The message itself stays in its folder on the server.

| Place | What goes there |
|---|---|
| **Needs&nbsp;me** | A sender you know, or one you marked as important, names a loss, or a date with a request, or asks you something. This is a case. It ends when it is settled, not when it is read. |
| **Unclear** | Letter does not understand the message or cannot confirm its sender. It stays in sight until you decide. |
| **Later** | What you put away until a time or until somebody answers. |
| **Quiet** | Repeated notices and newsletters, only after you saw which messages of the last 90 days would have been quiet. |
| **Other&nbsp;mail** | Mail without a demand. You find it in the mailbox. |

The rules find losses, dates and questions in 39 European languages. English, Russian, Ukrainian and Czech are covered in full; in the other 35 more ordinary mail stays in Unclear. A small model inside the program points at sentences that no word list knows. All of this runs on your computer. [What needs you](docs/attention.md) describes the order, the measurements and what Letter can miss.

## Download

The buttons at the top of the page start the download. Then:

### Windows

[`letter-0.0.5-windows-x64-setup.exe`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-windows-x64-setup.exe) for Windows 10 (1903 or newer) and 11, x64

1. Open the downloaded file.
2. "Windows protected your PC" appears: press **More info**, then **Run anyway**.
3. Choose **Install for me only**; it needs no administrator.
4. Press **Next** until **Finish**. Letter starts and [welcomes you](#first-start). From then on it stands in the Start menu.

A newer version goes over the old one in the same way; mail and settings stay. You remove Letter in the Windows settings under **Apps**.

Without installing: [`letter-0.0.5-windows-x64.zip`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-windows-x64.zip) is the portable version. Extract it and start **letter.exe**.

### Mac

[`letter-0.0.5-macos-arm64.dmg`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-macos-arm64.dmg) for M chips, [`letter-0.0.5-macos-x64.dmg`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-macos-x64.dmg) for Intel, both for macOS 12 or newer

1. Open the file. In its window drag Letter along the arrow into **Applications**.
2. Start Letter. macOS says that it cannot verify the program: press **Done**.
3. Open **System Settings**, **Privacy & Security**, scroll down and press **Open Anyway** beside Letter. The button is there for about an hour after step 2.

On macOS 14 or older press Letter in **Applications** with the right mouse button and choose **Open** instead.

### Linux

[`letter-0.0.5-linux-x64.deb`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-linux-x64.deb) for Ubuntu 22.04, Debian 12 or newer, x64. In the folder of the download:

```bash
sudo apt install ./letter-0.0.5-linux-x64.deb
```

[`letter-0.0.5-linux-x64.tar.gz`](https://github.com/redstone-md/letter/releases/download/v0.0.5/letter-0.0.5-linux-x64.tar.gz) for other systems with glibc 2.35 or newer: extract it and start `letter`.

### Good to know

- Windows and macOS warn because the programs are not signed yet: a signature costs money each year. The [release page](https://github.com/redstone-md/letter/releases/tag/v0.0.5) holds `SHA256SUMS` to check a download.
- Letter does not start, or its window is empty? [Installing](docs/install.md) has the details for each system.
- Signing in to Outlook needs a [client ID of your own](docs/domains/accounts.md#registering-letter) from Microsoft.
- Version 0.0.1 does not update itself. Later ones look for a [new version](docs/domains/updates.md) once a day and offer it.

## Features

### Each case shows its evidence

The card beside a message quotes the words that made it a case: the date, what happens otherwise, where to answer. Reminders come before the date. If Letter is wrong, you correct the date below the card or say that this is no case.

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/case-dark-en.webp">
  <img src="docs/assets/case-light-en.webp" alt="A complaint from a hosting provider and its card: 21 hours left, the quoted deadline, the consequence, a button to the provider's panel and the reasons" width="100%">
</picture>
</p>

### One mailbox, as mail or as chats

Folders and threads, or one chat for each person. Both show the date of a case.

<p>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/messenger-dark-en.webp">
  <img src="docs/assets/messenger-light-en.webp" alt="Messenger view: people on the left, a chat about a magazine layout on the right, with a flag for Thursday below the last message" width="100%">
</picture>
</p>

### More

- **Mail in other languages.** <kbd>T</kbd> [translates a message](docs/domains/translation.md) on your computer, from and into 34 European languages. Each language is downloaded once, after you agree. It is a machine translation: good for understanding, and the original is one key away.
- **Many messages at once.** A plan says how many, whose, and what is left out because it may still need you. You can take it back for 30 days.
- **Letters with a time.** Send later, while Letter is running. Answer invitations from their card, or start from a saved reply. Each letter waits 10 seconds and can be taken back.
- **One field for everything.** <kbd>Ctrl</kbd>+<kbd>K</kbd> finds mail, files, people and commands, on any keyboard layout and despite typing mistakes.
- **HTML mail without a browser.** Scripts do not run, and pictures from the internet load only when you allow them.
- **All accounts together.** One inbox for every mailbox, or one at a time. Accounts come over from Mailspring and Thunderbird with their passwords.
- **Modules, AI and MCP.** A [module](docs/domains/modules.md) is a folder and a switch. The AI assistant is off by default and uses a local model unless you name another. Over MCP other programs can read the accounts you tick, and only read.

<details>
<summary><b>Picture:</b> the plan before 531 messages are archived</summary>
<br>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/bulk-dark-en.webp">
  <img src="docs/assets/bulk-light-en.webp" alt="Archive 531 of 552: newsletters, notices and other mail are ticked; 21 messages that may need you are left out" width="100%">
</picture>
</details>

<details>
<summary><b>Picture:</b> an invitation that was moved</summary>
<br>
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/invitation-dark-en.webp">
  <img src="docs/assets/invitation-light-en.webp" alt="Invitation card with the time converted from Tokyo, the earlier time, and the buttons Accept, Maybe and Decline" width="100%">
</picture>
</details>

## Quick start

This builds Letter from its source. You need stable Rust, tested with 1.100, and on Debian or Ubuntu these libraries:

```bash
sudo apt-get install build-essential libxkbcommon-dev \
  libxkbcommon-x11-dev libwayland-dev \
  libfontconfig-dev libfreetype-dev
```

macOS and Windows need [other tools](docs/getting-started.md#prerequisites). Then:

```bash
git clone https://github.com/redstone-md/letter.git
cd letter
cargo run -- --demo
```

The demo opens with invented mail and writes no mail to disk. `cargo run --release` starts Letter for your own mail.

## Usage

### First start

Letter greets you and helps to set up your mail, one question per page:

1. **Mail.** Letter finds the accounts of Mailspring and Thunderbird on this computer and takes over those you tick. The passwords come along where they can be read; from Mailspring on Linux only seldom. Accounts that sign in with Google or Microsoft need a new sign-in.
2. **Old mail.** Count unread mail from today, from another day, or all of it.
3. **Alerts.** What a notice shows, and when it is quiet.
4. **In the background.** Whether Letter watches your mail without its window.

A tour on invented mail then shows the program in five steps. You can put all of this off and find it again in the settings under **About Letter**.

### Connecting a mailbox

Enter the address. Letter knows the servers of [Gmail, iCloud, Outlook, Seznam and others](docs/domains/accounts.md#mail-services), also behind company domains. Gmail signs in on the page of Google. Some services want an [app password](docs/getting-started.md#connecting-a-mailbox): a guide beside the form shows where to create it, and what to check when it is refused.

### Dry run

A dry run tries the rules on your real mail and writes a report to your computer. It only reads: nothing on the server is marked, moved or sent. Connect a mailbox, quit Letter, and begin with ten minutes:

```bash
letter dry-run --minutes 10
```

Look for mail that needed you and is not among the cases. In a terminal on Windows the program is `letter-cli`; [Installing](docs/install.md#macos) names the path on macOS, and in the source it is `cargo run -- dry-run`. [All options](docs/getting-started.md#dry-run).

### Keys

| Keys | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>1</kbd>&nbsp;<kbd>2</kbd>&nbsp;<kbd>3</kbd> | Now, mail, messenger |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Find mail, files, people and commands |
| <kbd>D</kbd> | Done: the case is closed, the message stays where it is |
| <kbd>L</kbd> | Later: until a time, or until they answer |
| <kbd>N</kbd> | Needs me: a message becomes a case |
| <kbd>W</kbd> | Why it is here |
| <kbd>R</kbd> | Reply |
| <kbd>E</kbd> | Archive |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> | Undo |
| <kbd>F1</kbd> | The keys that work here |

On macOS use <kbd>Cmd</kbd> instead of <kbd>Ctrl</kbd>. [All keys](docs/getting-started.md#shortcuts).

## Configuration

The settings are sorted into ten categories, from language and themes to alerts, modules, AI and your data. The interface speaks [39 European languages](docs/interface-languages.md), at first that of your system. The files can also be edited by hand while Letter is closed:

| System | Configuration | Data |
|---|---|---|
| Linux | `~/.config/letter` | `~/.local/share/letter` |
| macOS | `~/Library/Application Support/md.Redstone.Letter` | the same |
| Windows | `%APPDATA%\Redstone\Letter\config` | `%LOCALAPPDATA%\Redstone\Letter\data` |

`LETTER_HOME` keeps both in a folder of your choice. All keys, own themes and other variables are in [Configuration](docs/configuration.md).

## Privacy

Letter has no telemetry and no server of its own. It connects to:

| Where | When |
|---|---|
| Your mail servers | To read, send and carry out what you do. Opening a message marks it as read there. [All changes on the server](docs/domains/mail.md#changes) |
| Microsoft or Google | When you sign in on their page, and to renew that sign-in |
| GitHub | Once a day for a [new version](docs/domains/updates.md), and to download it when you agree. The settings switch it off |
| DNS | To recognise the mail service of a domain. For keys of senders, when you switch on the check of signatures or unsubscribe |
| Servers named in a message | For pictures, styles and fonts after you allow the pictures, and to unsubscribe when you press it |
| The server of the translation languages | When you translate from a new language for the first time and press "Download". It learns nothing about your mail |
| The address of the AI | Only when the assistant is on. By default this is a model on your computer |

Modules and connected programs are off until you switch them on. A module is a program with your rights and is [not sandboxed](docs/domains/modules.md#install).

Passwords are kept in the system keychain. The local copy of your mail is not encrypted.

## Project structure

```
crates/
├── letter-app/       # GPUI interface and wiring
├── letter-mail/      # messages, SQLite store, IMAP, SMTP
├── letter-attention/ # which mail needs you, and why
├── letter-work/      # cases, decisions, alerts and drafts
├── letter-html/      # draws HTML messages
├── letter-accounts/  # accounts and secrets
├── letter-spam/      # learning spam filter
├── letter-modules/   # modules, AI assistant, MCP
├── letter-import/    # Thunderbird and Mailspring
├── letter-settings/  # preferences and themes
├── letter-language/  # languages of the interface
├── letter-updates/   # newer versions: found, checked, installed
├── letter-translate/ # mail in another language
├── letter-translator/ # its helper process
└── letter-core/      # paths and files
examples/modules/     # a module to copy
packaging/            # packages for all systems and their tests
site/                 # website, built with volt.rs
```

## Documentation

- **Using it:** [installing](docs/install.md), [getting started](docs/getting-started.md), [configuration](docs/configuration.md), [moving your data](docs/domains/transfer.md)
- **How it decides:** [what needs you](docs/attention.md), [cases and rules](docs/domains/attention.md), [languages of mail](docs/languages.md), [spam filter](docs/domains/spam.md)
- **Parts:** [mail](docs/domains/mail.md), [writing](docs/domains/writing.md), [accounts](docs/domains/accounts.md), [modules, AI and MCP](docs/domains/modules.md)
- **Development:** [architecture](docs/architecture.md), [decisions](docs/adr/), [languages of the interface](docs/interface-languages.md), [making a release](docs/releasing.md), [changelog](CHANGELOG.md)

## Contributing

A report from Windows or macOS helps most at the moment: [open an issue](https://github.com/redstone-md/letter/issues). For code:

1. Create a branch: `feature/short-description` ([Conventional Branch](https://conventional-branch.github.io/)).
2. Commit with [Conventional Commits](https://www.conventionalcommits.org/): `feat(scope): add something`.
3. Run the [checks](docs/getting-started.md#checks).
4. Open a pull request into `main`.

## License

Letter is free software under the [GNU General Public License, version 3](LICENSE). Whoever passes on a changed version passes on its source too.

The bundled Onest font, with Greek letters from Inter, is under the SIL Open Font License, and the Lucide icons are under ISC. The word numbers of the small model come from models under the [MIT licence](crates/letter-attention/tools/second_opinion/LICENSES.md). Letter shows these notices and those of its libraries in the settings under "About Letter".
