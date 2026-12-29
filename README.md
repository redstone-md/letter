<div align="center">

<img src="docs/assets/banner.svg" alt="Letter: a light mail client with a messenger view" width="100%">

**English** · [Русский](README.ru.md)

[![CI](https://github.com/redstone-md/letter/actions/workflows/ci.yml/badge.svg)](https://github.com/redstone-md/letter/actions/workflows/ci.yml)

Letter is a native desktop mail client for macOS, Linux and Windows. It shows
the same mail as a classic mailbox or as chats, filters spam on your computer,
and grows with plug-and-play modules, including AI.

</div>

> [!NOTE]
> Early development. Signing in to Outlook needs a [client ID
> from Microsoft](docs/domains/accounts.md#registering-letter).

![Messenger view in the dark theme](docs/assets/messenger.png)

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

- **Two views of one mailbox:** folders and threads, or a chat per person.
- **All accounts together:** one inbox for every mailbox, or one at a time.
- **HTML mail as designed:** drawn without a browser, scripts or tracking.
- **Attachments:** open, save and send files, or drop them on a letter or a chat.
- **Smooth everywhere:** lists, pages and the wheel move with springs; one switch turns the motion off.
- **A spam filter of your own:** it learns locally from what you do with mail.
- **Plug-and-play modules:** drop in a folder, press a switch. No rebuild, no restart.
- **AI on your terms:** summaries and reply drafts from a local model or any OpenAI-compatible API, off by default.
- **MCP in both directions:** modules are MCP servers, and Letter can serve your mail to AI clients, read-only.
- **An easy move:** accounts are imported from Thunderbird and Mailspring.
- **Private by default:** no telemetry, remote images only when you ask, passwords in the system keychain.

![Mail view in the light theme](docs/assets/mail.png)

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
are set up from the address alone. See
[connecting a mailbox](docs/getting-started.md#connecting-a-mailbox),
[shortcuts](docs/getting-started.md#shortcuts) and
[modules](docs/domains/modules.md).

## Configuration

The settings page covers themes, density, text size, language, spam, modules
and AI. The same options, custom themes and environment variables are described
in [docs/configuration.md](docs/configuration.md).

## Project structure

```
crates/
├── letter-app/       # GPUI interface and wiring
├── letter-mail/      # messages, SQLite store, IMAP, SMTP
├── letter-attention/ # which mail needs you, and why (being built)
├── letter-work/      # cases and decisions in work.db (being built)
├── letter-html/      # draws HTML messages
├── letter-accounts/  # accounts and secrets
├── letter-spam/      # learning spam filter
├── letter-modules/   # modules, AI assistant, MCP
├── letter-import/    # Thunderbird and Mailspring
├── letter-settings/  # preferences and themes
└── letter-core/      # paths and files
examples/modules/     # a module to copy
```

## Documentation

- [Getting started](docs/getting-started.md)
- [Architecture](docs/architecture.md)
- [What needs you](docs/attention.md)
- [Configuration](docs/configuration.md)
- [Modules, AI and MCP](docs/domains/modules.md)
- [Decisions (ADR)](docs/adr/)
- [Changelog](CHANGELOG.md)

## Contributing

1. Create a branch: `feature/short-description` ([Conventional Branch](https://conventional-branch.github.io/)).
2. Commit with [Conventional Commits](https://www.conventionalcommits.org/): `feat(scope): add something`.
3. Run the [checks](docs/getting-started.md#checks).
4. Open a pull request into `main`.

## License

No licence has been chosen yet, so all rights are reserved. The bundled Onest
font is under the SIL Open Font License, and the Lucide icons are under ISC. The word
numbers of the second opinion come from models under the [MIT licence](crates/letter-attention/tools/second_opinion/LICENSES.md).
