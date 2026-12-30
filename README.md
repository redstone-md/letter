<div align="center">

<img src="docs/assets/banner.svg" alt="Letter: a light mail client with a messenger view" width="100%">

**English** · [Русский](README.ru.md)

[![CI](https://github.com/redstone-md/letter/actions/workflows/ci.yml/badge.svg)](https://github.com/redstone-md/letter/actions/workflows/ci.yml)

Letter is a native desktop mail client for macOS, Linux and Windows. It reads
all your mailboxes and brings forward what needs an answer or an action, with
the date and the reason. The same mail is there as a classic mailbox and as
chats, and plug-and-play modules, including AI, add more.

</div>

> [!NOTE]
> Early development. Signing in to Outlook needs a [client ID
> from Microsoft](docs/domains/accounts.md#registering-letter).

![Now: six cases that need an answer or an action, with the time left](docs/assets/now.png)

## Table of contents

- [Features](#features)
- [Quick start](#quick-start)
- [Usage](#usage)
- [Configuration](#configuration)
- [Project structure](#project-structure)
- [Documentation](#documentation)
- [Contributing](#contributing)
- [License](#license)

## Features

- **Now:** a mail from a sender you know that names a loss, a date or a question becomes a case, with the time left. A case ends when it is settled, not when it is read.
- **Unclear instead of hidden:** mail that Letter does not understand, or whose sender is not confirmed, stays in sight until you decide.
- **A reason for everything:** each case quotes the words it was read from, and every decision can be undone.
- **39 European languages:** Letter finds cases and dates in mail of all of them. Only in English, Russian, Ukrainian and Czech may ordinary mail leave Unclear; in the others it shares a few lines there, and only a notice that its sender repeats word for word leaves. A small reader inside Letter points at what no word list knows, and nothing leaves the computer.
- **Quiet mail:** see which mails of the last 90 days would have been quiet before you agree. An outage that does not end in time comes forward again.
- **Alerts that can be trusted:** reminders before a date, quiet hours, a digest that names its first mails, and a clear word when a mailbox is not read.
- **A dry run:** `letter dry-run` tries the rules on your real mail and writes a report. It only reads.
- **Two views of one mailbox:** folders and threads, or a chat per person.
- **Many mails at once:** a plan shows how many, whose and what stays because it may need you. A journal of a year takes acts back for 30 days.
- **One field for everything:** Ctrl+K finds mail, files, people and commands, on any keyboard layout and despite typing mistakes. When it is not here, it asks the mail servers.
- **All accounts together:** one inbox for every mailbox, or one at a time.
- **HTML mail as designed:** drawn without a browser, scripts or tracking.
- **Letters that fit the day:** send one later, start from a saved reply, answer an invitation, or leave a newsletter with one key.
- **Attachments:** open, save and send files, or drop them on a letter or a chat.
- **Smooth everywhere:** lists, pages and the wheel move with springs; one switch turns the motion off.
- **A spam filter of your own:** it learns locally from what you do with mail.
- **Plug-and-play modules:** drop in a folder, press a switch. No rebuild, no restart.
- **AI on your terms:** summaries and reply drafts from a local model or any OpenAI-compatible API, off by default.
- **MCP in both directions:** modules are MCP servers, and under "Connected programs" Letter lets other programs read the accounts you tick, and nothing more.
- **An easy move:** accounts are imported from Thunderbird and Mailspring.
- **Your data stays yours:** one file holds everything that is on no server, an import shows first what it would change, and you can go back to a daily copy.
- **Private by default:** no telemetry, remote images only when you ask, passwords in the system keychain.

![A mail beside its case: the date, the consequence and where to answer](docs/assets/case.png)

![Messenger view in the dark theme](docs/assets/messenger.png)

## Quick start

Prerequisites: stable Rust and the
[system libraries](docs/getting-started.md#prerequisites).

```bash
git clone https://github.com/redstone-md/letter.git
cd letter
cargo run -- --demo
```

The demo opens with sample mail and writes nothing to disk.

## Usage

```bash
cargo run --release
```

Letter asks for an address and a password, or finds accounts in Thunderbird
and Mailspring. Gmail, iCloud, Outlook, Seznam and other services
are set up from the address alone. After the first start Letter shows what may still
need you among old mail. To see how it would sort your mail first, make a
[dry run](docs/getting-started.md#dry-run). See also
[connecting a mailbox](docs/getting-started.md#connecting-a-mailbox),
[shortcuts](docs/getting-started.md#shortcuts) and
[modules](docs/domains/modules.md).

## Configuration

The settings page covers themes, density, text size, language, alerts, modules
and AI. The same options, custom themes and environment variables are described
in [docs/configuration.md](docs/configuration.md).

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
├── letter-updates/   # newer versions, signed
└── letter-core/      # paths and files
examples/modules/     # a module to copy
packaging/            # Windows program, signing of releases
```

## Documentation

- [Getting started](docs/getting-started.md)
- [Architecture](docs/architecture.md)
- [What needs you](docs/attention.md)
- Languages [of mail](docs/languages.md) and [of the interface](docs/interface-languages.md)
- [Configuration](docs/configuration.md)
- [How Letter decides what needs you](docs/domains/attention.md)
- [Mail](docs/domains/mail.md), [writing](docs/domains/writing.md), [accounts](docs/domains/accounts.md) and [spam filter](docs/domains/spam.md)
- [Modules, AI and MCP](docs/domains/modules.md)
- [Decisions (ADR)](docs/adr/)
- [Changelog](CHANGELOG.md)

## Contributing

1. Create a branch: `feature/short-description` ([Conventional Branch](https://conventional-branch.github.io/)).
2. Commit with [Conventional Commits](https://www.conventionalcommits.org/): `feat(scope): add something`.
3. Run the [checks](docs/getting-started.md#checks).
4. Open a pull request into `main`.

## License

Letter is free software under the [GNU General Public License, version 3](LICENSE).
Whoever passes on a changed version passes on its source too. The bundled Onest
font, with Greek letters from Inter, is under the SIL Open Font License, and the Lucide
icons are under ISC. The word numbers of the second opinion come from models under the
[MIT licence](crates/letter-attention/tools/second_opinion/LICENSES.md). Letter shows
these notices, and those of its libraries, in the settings under "About Letter".
