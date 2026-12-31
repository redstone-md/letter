# Configuration

Everything on the settings page is stored in files that can also be edited by
hand while Letter is closed.

| System | Configuration | Data |
|---|---|---|
| Linux | `~/.config/letter` | `~/.local/share/letter` |
| macOS | `~/Library/Application Support/md.Redstone.Letter` | the same |
| Windows | `%APPDATA%\Redstone\Letter\config` | `%LOCALAPPDATA%\Redstone\Letter\data` |

| File | Contents |
|---|---|
| `settings.toml` | Preferences, below |
| `accounts.toml` | Accounts and servers, without passwords |
| `replies.toml` | Saved replies, below |
| `*.last.toml` | What the files above held when Letter could read them last. It is used, and Letter names the line, when a file has a mistake |
| `*.broken.toml` | A file with a mistake, put aside before Letter wrote a new one |
| `themes/*.toml` | Your themes |
| `modules/*/` | [Modules](domains/modules.md) |
| data: `mail.sqlite3` | Local copy of mail, not encrypted. A damaged one is read again from the servers |
| data: `work.sqlite3` | Your cases, decisions and everything else that no server has |
| data: `copies` | Daily copies of `work.sqlite3`, of the last seven days with Letter, and its last three states before [going back](domains/transfer.md#going-back-to-a-copy) to one |
| data: `transfer-*` | What is being exported or imported, only while it lasts |
| data: `opened` | Attachments opened in other programs, kept for a week |
| data: `dry-run` | Mail of a [dry run](getting-started.md#dry-run), only while it lasts |
| data: `letter.lock` | Held by the running Letter, so that each data folder has only one |
| data: `updates` | When Letter looked for a new version last, what it found, and the file of it. May be deleted while Letter is closed |
| data: `translation` | Languages that [translate mail](domains/translation.md). They can be removed in the settings and downloaded again |
| data: `spam.toml` | What the spam filter has learned |

Passwords, sign-in tokens and API keys are kept in the system keychain only.

## `settings.toml`

| Key | Default | Meaning |
|---|---|---|
| `mode` | `"mail"` | `"mail"` or `"messenger"` |
| `mcp-server` | `false` | Allows `letter mcp` to serve mail of the accounts below |
| `programs.accounts` | `[]` | Main addresses of the accounts that connected programs may read; empty for none |
| `programs.security-mail` | `false` | Serves them one-time codes and mail about sign-ins too |
| `appearance.theme` | `"airmail"` | Theme id: its file name without `.toml` |
| `appearance.density` | `"compact"` | Or `"comfortable"`, with higher rows |
| `appearance.layout` | `"list"` | `"list"` opens a message over the list, `"split"` beside it |
| `appearance.shows-quiet` | `false` | Shows quiet mail one by one in the list of all mailboxes, not as a line for each day |
| `appearance.narrow-sidebar` | `false` | Shows the sidebar as a column of icons |
| `appearance.folded-shelf` | `false` | Leaves only the numbers of the shelf below Now |
| `appearance.animations` | `true` | Moving and fading interface parts |
| `appearance.font-size` | `14.0` | Base text size in pixels |
| `appearance.language` | the system's | Tag of a [language](interface-languages.md), such as `"en"` or `"ru"` |
| `spam.threshold` | `0.95` | Score from 0 to 1 that counts as spam. Such mail stands under Spam in Letter; nothing moves on the server |
| `reading.always-text` | `false` | Opens HTML messages as text |
| `reading.translate-to` | the interface's | Code of the language that mail is [translated](domains/translation.md) into, such as `"en"` |
| `reading.reads` | `[]` | Codes of the languages you read, for which no translation is offered; empty means those of the interface and the system |
| `reading.never-offer` | `[]` | Codes of more languages without an offer |
| `pictures.show-always` | `false` | Loads pictures from the internet without asking, except in spam |
| `pictures.trusted-senders` | `[]` | Addresses whose pictures are always loaded, except in spam |
| `notifications.digest-times` | `["08:30", "13:00", "17:00"]` | When what did not ring is told together; empty for never |
| `notifications.quiet-hours.enabled`, `.from`, `.to` | `true`, `"22:00"`, `"08:00"` | Only a case that ends before the morning, or a loss from an organisation that may wake you, rings then |
| `notifications.end-of-work` | `"18:00"` | "By Friday" is reminded before this time |
| `notifications.hide-content` | `true` | Alerts without names, subjects and the digits of a code. The button "Copy code" is there in any case |
| `notifications.keep-watching` | not set | Whether Letter goes on without its window; asked when it is first closed |
| `notifications.digest-only` | `[]` | Domains of organisations whose less urgent mail waits for the digest |
| `notifications.tells-guesses` | `true` | Mail of a person that only the small reader noticed may ring, twice a day at most |
| `writing.main-address` | not set | Address that new mail leaves from; not set uses the first mailbox |
| `writing.signs-answers` | `true` | Replies carry the signature of their address |
| `writing.awaits-answers` | `true` | A letter with a question comes back if nobody answers; changed for each letter above "Send" |
| `start.date` | not set | Unread mail from before this day, such as `"2026-12-28"`, stays in Mail and Search but does not count; not set counts everything |
| `start.first-look` | not set | The day on which the first look took the place of Now; set with the first mailbox, removed by its buttons |
| `start.counts-all` | `false` | You chose to count all unread mail, however old |
| `welcome.intro` | `false` | The intro was seen or skipped; it does not play by itself again |
| `welcome.step` | not set | Where the [setup](domains/welcome.md) was interrupted: `"mail"`, `"start"`, `"alerts"` or `"watch"`. Removed at its end |
| `welcome.tour` | `false` | The tour was taken or declined |
| `notifications.is-checked` | `false` | You answered whether you saw and heard an alert |
| `sending.undo-seconds` | `10` | How long a letter waits after "Send", `0` for not at all |
| `updates.daily` | `true` | Asks GitHub once a day for a [new version](domains/updates.md) |
| `sign-in.microsoft-client-id` | `""` | [Client ID](domains/accounts.md#registering-letter) for Microsoft; empty uses the built-in one |
| `sign-in.google-client-id`, `sign-in.google-client-secret` | `""` | The same for Google |
| `data.copy-folder` | not set | Folder that gets [a copy of everything](domains/transfer.md#the-daily-copy-into-a-folder) once a day |
| `modules.enabled` | `[]` | Ids of enabled modules |
| `modules.options.ai.base-url` | `"http://localhost:11434/v1"` | OpenAI-compatible API |
| `modules.options.ai.model` | `"llama3.2"` | Model name |

## `accounts.toml`

The Accounts page writes one `[[accounts]]` for each mailbox. These keys may be missing:

| Key | Meaning |
|---|---|
| `signature` | The text below your messages |
| `addresses` | Your other addresses of this mailbox; `*@example.com` stands for a domain |
| `declined_addresses` | Proposed addresses that you refused |
| `forwarders` | Your addresses elsewhere that forward to this mailbox. Can be set only here |
| `result_servers`, `writes_no_results` | What Letter learned about how the server checks senders |
| `checks_signatures` | Letter [checks signatures itself](domains/mail.md#signatures) |

## `replies.toml`

One `[[replies]]` for each [saved reply](domains/writing.md#saved-replies):

```toml
[[replies]]
name = "Offer"
language = "en"
subject = "Offer for {name}"
text = "Dear {name},\n\nshall we meet on {ask: which day?}"
files = ["/home/me/price-list.pdf"]
```

Only `name` and `text` are needed.

## Themes

A theme is a TOML file with a name, a kind and 13 colours. Fourteen more are
optional; Letter derives them when they are missing:

- `sidebar`, `sidebar-end`, `sidebar-text`, `sidebar-muted` and
  `sidebar-selected` colour the desk around the sheet, from its upper to its
  lower end.
- `border-strong` outlines buttons, `bar` outlines fields, `ink` draws icons
  and `quiet` the least important marks.
- `accent-hover` is the accent colour under the pointer, and
  `signal-background` lies behind a fault.
- `compose` fills the button that begins a letter, `note` the short notes that
  offer to undo, and `selection-bar` the bar about the ticked rows. Their words
  are pale, so they need a dark colour. Without them Letter takes the accent
  and the colour of the desk.

Copy one of
[the built-in themes](../crates/letter-settings/themes) into `themes/`, change
it and restart Letter. A broken theme is reported and skipped.

## Command line

| Command | Meaning |
|---|---|
| `letter` | Opens the window, or brings the one of the running Letter to the front |
| `letter --background` | Starts without a window, with an icon beside the clock; used when Letter starts with the computer |
| `letter mailto:eva@example.com` | Opens a new letter to this address, as a link on a page does. Subject, text, Cc and Bcc of the link are taken; nothing is sent by itself |
| `letter quit` | Asks the running Letter to end and waits up to 90 seconds until its letters are out. Prints `ended`, or `absent` when none runs; any other end is an error |
| `letter forget-passwords` | Deletes the passwords of all accounts and of the AI module from the keychain |
| `letter --demo` | Sample mail, without alerts and without a second start |
| `letter --demo --tour` | The same, beginning with the [tour](domains/welcome.md#the-tour) |
| `letter --demo --theme <ID>`, `--language <TAG>` | The look and the language of the demo |
| `letter dry-run` | Tries the rules on your real mail and writes a report, see [its options](getting-started.md#dry-run) |
| `letter mcp` | Serves mail of the ticked accounts to a connected program, read-only, see [modules](domains/modules.md#letter-as-an-mcp-server). "Let programs read mail" (`mcp-server`) must be on |

## Environment variables

| Variable | Default | Meaning |
|---|---|---|
| `LETTER_FIGURES` | not set | `full` moves the intro and the figures of Now also without a graphics card |
| `LETTER_HOME` | not set | Keeps configuration and data under this directory, for portable use. Such a Letter does not start with the computer |
| `LETTER_LOG` | `warn` | Log filter, for example `letter_app=debug`. Logs go to stderr; `letter.exe` writes them to `letter.log` in the data folder. What is sent to servers is never logged, because passwords are in it |
| `LETTER_UPDATE_SERVER` | not set | For tests: a [server on this computer](domains/updates.md#trying-it) in place of GitHub |

While building, `LETTER_MICROSOFT_CLIENT_ID`, `LETTER_GOOGLE_CLIENT_ID` and
`LETTER_GOOGLE_CLIENT_SECRET` set the built-in ones, and `LETTER_UPDATE_KEYS` the public keys of
[releases](domains/updates.md#signing-when-there-is-a-key). `letter-release` takes the place of the private key from
`LETTER_RELEASE_KEY`.
