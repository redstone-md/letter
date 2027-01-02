# Architecture

Letter is a Cargo workspace. Each business domain is a crate with its own
layers; `letter-app` is the only crate that knows GPUI.

```mermaid
flowchart TD
    app[letter-app<br>GPUI interface, wiring] --> mail[letter-mail]
    app --> attention[letter-attention]
    app --> work[letter-work]
    work --> attention
    work --> mail
    work --> accounts
    work --> settings
    work --> spam
    attention --> core
    app --> html[letter-html]
    app --> modules[letter-modules]
    app --> import[letter-import]
    app --> spam[letter-spam]
    app --> settings[letter-settings]
    app --> language[letter-language]
    language --> core
    modules --> mail
    modules --> accounts
    import --> accounts[letter-accounts]
    mail --> accounts
    accounts --> core[letter-core<br>paths, TOML files, words about mail]
    mail --> core
    settings --> core
    release[letter-release<br>signs releases, in packaging] --> updates[letter-updates]
    updates --> core
    app --> translate[letter-translate]
    app --> translator[letter-translator<br>helper process]
```

| Crate | Responsibility | Guide |
|---|---|---|
| `letter-core` | Data directories, atomic TOML files, the types every crate uses to talk about a message | [configuration](configuration.md) |
| `letter-accounts` | Accounts, server presets, secret storage | [accounts](domains/accounts.md) |
| `letter-mail` | Messages, SQLite store, IMAP, SMTP, synchronisation, and the helper process that reads PDF files | [mail](domains/mail.md) |
| `letter-attention` | Which mail needs the user, and why: the rules and the ports they need | [attention](domains/attention.md) |
| `letter-work` | `work.db`, which implements those ports: cases, decisions, history, alerts, health, drafts, people, saved searches. Exports and imports all of it | [two databases](adr/0004-two-databases.md), [transfer](domains/transfer.md) |
| `letter-html` | Draws HTML messages into pictures, loads remote pictures | [mail](domains/mail.md#html-messages) |
| `letter-spam` | The local learning filter | [spam](domains/spam.md) |
| `letter-settings` | Preferences, themes and saved replies | [configuration](configuration.md) |
| `letter-language` | The languages of the interface: texts, plurals, numbers, dates, lists | [languages](interface-languages.md) |
| `letter-import` | Accounts from Thunderbird and Mailspring | [accounts](domains/accounts.md) |
| `letter-modules` | Modules, AI assistant, MCP client and server | [modules](domains/modules.md) |
| `letter-updates` | Newer versions of Letter: the daily question, the download, the installation | [updates](domains/updates.md) |
| `letter-translate` | Mail in another language: the list of models, the download, what must not change, the port `Translator` | [translation](domains/translation.md) |
| `letter-translator` | The helper process with the engine | [translation](domains/translation.md#the-helper-process) |
| `letter-app` | Windows, views, own components, dependency wiring | below |

## Layers

- `domain/` holds types and rules and does no I/O.
- `application/` holds use cases, such as `MailSynchronizer` and `Outbox`.
- `infrastructure/` talks to SQLite, servers and the operating system.

Small crates keep these roles in single files instead of folders.

`work.db` and `mail.db` in this guide and in comments are the files `work.sqlite3` and
`mail.sqlite3`.

## Inside `letter-app`

```
src/
├── app/        # composition root: Services, gateway, demo data, launch
│   ├── demo/   # sample mail for --demo
│   ├── dry_run/ # the read-only run over real mail and its report
│   ├── dispatch/ # changes, drafts and letters on their way to servers
│   ├── presence/ # alerts, tray, one instance, start with the computer
│   └── triage/ # rules over both stores: intake, repair, decisions, undo
├── entrance.rs # the command line of letter and letter-cli
├── areas/      # what an area may bring: page, keys, settings, state
├── session/    # Session, the state every view observes, and its operations
│   ├── data/   # export, import, copies, going back
│   └── writing/ # planned letters, saved replies, newsletters, meetings
├── workspace/  # window layout, folder and account tree, shortcuts, notices
├── attention/  # Now, Unclear, Later, the reasons and the sheets
├── mail/       # message list, reader, composer, module actions
├── messenger/  # chat list and chat view
├── accounts/   # account form and import
├── welcome/    # intro, setup and tour, see domains/welcome.md
├── settings/   # settings page
├── command/    # command field, table of commands, help on the keys
├── bulk/, journal/ # areas of their own
└── shared/     # palette, motion, figures, dates, error texts, own UI components
```

Views never call the network. They call `Session`, which starts work on a
Tokio runtime and applies the result on the interface thread.

Everything the user does to mail goes through `Dispatch`. An act is written to
`work.db` on one line of work, in the order of the keys, and only then the screen
says that it is done. `Couriers` bring it to the servers: one worker of marks and
moves and one of drafts for each account, and one for the outbox. They sleep
until the next moment they were given or until they are called. `Dispatch` is
made by the program that holds `letter.lock`, so no letter goes out twice. The
demo has a `LocalPost`, which files letters without a server.

`ReplyBook` holds the saved replies, and `Backup` writes the copies into a folder of the
user. Both share it, because an export carries the replies too. After an import or after
going back to a copy, the session reads the replies, the newsletters and the outbox again.

`MailGateway` fetches the source of a mail and puts a lost one back.

`BoardReader` reads the first cases alone at the start, so that they do not wait for
the rest. While mail streams in, the board is read again at most a quarter of the time.

Lists are read from SQLite off the interface thread. Moving, starring and
deleting change the visible list at once; the server is told afterwards. What it
refuses comes back into the list and is named in the title bar. Search has a
reading connection of its own, so a list never waits for it.

A list holds the order of all its messages and few of the messages themselves. The
number of a message holds the time of its arrival, so its order, its day and its
time are known before it is read. `MailStore::list_ids` reads the first page and then
the whole order, `session/paging.rs` the rows around the screen, and
`shared/ui/long_list.rs` draws the lines in sight. What is done to many messages
goes through `mail/list/bulk.rs`, which asks when the eye cannot check it.

An `Area` brings a page, letters, a part of the settings or something that floats
above the window. It stands in one module, and `areas::ALL` names it once.

## Nothing moves by itself

A row stays where it is while somebody may look at it. What comes or goes by itself does one of
these: it has room that is always kept, it takes the place of something of the same height, it
floats, or it waits until the page is opened again, G T is pressed or mail is asked for by hand.

- **Now, the first look, Unclear, Later.** `AttentionState::board` says what is true,
  `AttentionState::laid` which rows are on the screen and in what order. A board that was read
  replaces both only when nobody looks at the rows, after an undo, or when the user raised a mail
  (`session/attention/laying.rs`). Otherwise new rows are counted on the button "Show 2 new" in the
  head of the page, and a row that somebody else settled stays, dimmed.
  A case must not be overlooked behind that button: a case makes it blue, an urgent one stands in the
  title bar too (`workspace/safety_line.rs`), and Now without rows shows a case at once.
- **The head of Now** has one line of state (`attention/now/state_line.rs`): how far the mailboxes
  were read, or the gravest fault with what helps. More faults open over the list.
- **Lists of mail and chats.** `session/list_hold.rs` changes the order that was read: new mail at or
  above the last row in sight waits for "Show 2 new", mail that left the folder keeps its row, and
  chats keep their order. Own acts show at once, and a mail that the user decided about stays out of
  the list until it was judged again.
- **The journal** is read again after an act of the user and with each visit, not when mail comes.
  **Groups** are read again, but keep their order; new ones stand at the end until the next visit.
- **The lower edge of the sheet.** Offers and questions wait for the next page
  (`workspace/waiting_lines.rs`). Faults and running jobs come at once; they take their height
  from the end of the page, so its rows stay.

`workspace/tests/steady.rs` measures rows before and after such events. A new line that comes by
itself belongs there.

## Decisions of the user

`Session::decide` hands a `Command` to `Decisions`. It appends to the journal in
`work.db`, judges the mail again that the decision reaches, and returns a
`Receipt`. Taking a receipt back restores the journal entry, the state of the
case, the lesson of the spam filter and the move on the server. Judgements are stored in groups, so a
command and its undo read and write inside `WorkStore::together`: what they read is never older than
the last group. Judging runs on a thread of its own that writes too and must not be waited for in there. Plain moves and
decisions share one list of steps in `session/notices.rs`; `Session::undo` takes
back the last one that still has something to restore.

## Quiet mail

Nothing becomes quiet without an agreement, and `Decisions::agree` is the only way
to write one. Before it, `Rehearser` tries the agreement on the mail of the last 90
days with the rules that judge new mail; `Supposed` stands in for the stores and
writes nothing. So the preview names the mails that go and stay, and cannot
promise anything else. A trial is an agreement with an end that quiets nothing.
`undo_decision` takes either back and judges the mail of the sender again. "Stay
visible" ends an agreement too: for a text in every wording that the agreement
covered, for a newsletter with all its issues. A later agreement counts again.

`IncidentWatch` belongs to it: an outage whose end does not come in time leaves the
quiet and needs the user. `app/groups` puts repeated notices and newsletters
together from what both stores know; a group shows the place its newest mail
really has.

## Outside the window

`presence::watch` runs one task that owns the window and the icon beside the
clock; everything else sends it a `Wish`. A second start does so too, through the
socket of `presence::visit`: to open the window, to write from a `mailto:` link, or to
end once the letters are out, which the setup for Windows asks for. The `Herald` looks every half minute,
and after each change, at both stores: `Look::take` reads them, `Look::plan`
decides without side effects, and the herald shows the result. An alert is
marked as told only after the desktop took it. A crash in between shows it
again, never loses it. What was told, reminded and put off is kept in the tables
`alerts` and `signals` of `work.db`.

The first Letter of a data folder holds `letter.lock` and listens on a local
socket. A second one hands over its wish to open the window and ends.

## Dry run

`dry_run::Engine` runs the same synchronisation, `TriageIntake` and `Caretaker` as the window
does, on a `Scratch` home that is deleted at the end. Its `ReadingGateway` refuses every change
of a server. `Findings` reads the two stores, and `report/` turns them into one HTML page, which
is replaced every half minute while the run lasts.

## Motion

`shared/motion.rs` holds the springs and durations; views do not define their
own. Springs keep their speed when the target changes midway, so quick clicks
do not cause jumps. `SmoothScroll` turns wheel steps into a glide and leaves
touchpads alone. With `appearance.animations` off, GPUI jumps to the final state.

### Waiting

Everything in Letter that moves without an end is one loop, `motion::waiting`, and only
`shared/ui/working.rs` uses it; a test holds that. The loop turns the scene that is there already at
most 15 times a second and draws no view. It stands still without animations and where no graphics
card draws, and it only fades in a window in the background.

- **Mark** (`Working`): the end is not known. It never stands without words, for the eye or beside
  them for a screen reader.
- **Bar** (`ProgressBar`): both numbers are known and true.
- **Places** (`placeholder_rows` in `mail/list/row_parts.rs`, and the bars of a text): instead of
  content that will stand there, never over content that is right.

`shared/patience.rs` decides when: nothing in the first 300 ms, then at least 400 ms, and after 20 s
without an answer of a server nothing turns. `Working` keeps this clock itself: `patient()` for a mark
whose place the content takes, `in_place_of()` for one that takes the place of an icon. A download
counts its bytes (`session/attachments/downloads.rs`), and its 20 s begin again with every one that comes. `LongWait` is
the same for a state that has to know it, such as `session/list_wait.rs`, where no key may act on rows
that left the screen.

A sign is drawn from the state of the work, `mail.downloading`, `writing.adopting` or a phase, and never
from a flag of its own that somebody has to clear. What has no place on the page is said where the
notices stand (`session/under_way.rs`). `session/doing/` puts together what the foot of the sidebar says.

### Figures

`shared/figures/` draws pictures made of numbers with quads and projected faces;
GPUI has no shaders of its own. `Level::of` decides for every picture what it may
do:

| Level | When | Picture |
|---|---|---|
| Full | otherwise | moves, and ends within 1.2 s |
| Calm | no graphics card, battery saving, a window in the background, or two pictures in a row above 12 ms | the same, changes at once |
| None | `appearance.animations` is off | flat |

- **Shelf** (`shelf/`): every mail since yesterday 18:00 is one sheet at its time.
  `ShelfPlan` places them; mail that nobody has to act on shares a sheet when
  there is no room, and the shelf says so. `attention/day_shelf/` joins it with
  the mail. The numbers are counted from the same sheets, so they add up.
- **Pile** (`stack/`): all unread mail of the first look as one block. Length is
  the number of mails, the yellow sheets show where those lie that may need the
  user. Up to three finds of a part have a sheet each, more of them share sheets, so
  that yellow keeps its proportion.
  `attention/first_look/pile.rs` joins it with the list and tells it when to sink.
  With little room it is a flat bar.

Both are views that are drawn with `.cached(...)`: nothing else repaints when they
move, and they do not repaint when something else does. A figure at rest asks for
no frame.

The intro is a picture of the same kind in `welcome/scene/`, see
[welcome](domains/welcome.md#the-picture).

## Flow of a new message

1. A worker per account opens a connection that watches the inbox, then
   synchronises all folders over a second connection.
2. New messages are parsed and stored in the place Unclear. The `Intake` port
   then decides their place. `TriageIntake` collects the evidence, lets the
   rules of `letter-attention` judge it, and writes history, case and kept copy
   to `work.db`. The place follows in `mail.db`, the alert after that.
3. Every one of these writes may be repeated. `Repair` finishes what a crash
   interrupted: messages without a place, alerts that did not go out, cases and
   places that differ. It runs at the start and every hour, when `Balance`
   counts whether each received message has a place. What it judges again is stored in
   batches: `work.db` first, then the marks in `mail.db`.
4. `Caretaker` does this work, one thing after another, and brings put-away
   items back. Copies are fetched beside it, because a server may be slow. What
   synchronisation and the caretaker report changes `Session`, which reloads the
   visible lists and `attention.board`. Nothing polls.
5. The worker waits on the watching connection (IMAP IDLE) until the server
   reports a change. After an error it retries with growing delays, from
   15 seconds to 15 minutes.
