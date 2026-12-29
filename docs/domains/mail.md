# Mail

## Store

Messages live in SQLite with a full-text index (FTS5). Lists, chats and search
read only the store, so they work offline.

- The HTML of a message and the pictures inside it are kept compressed, apart
  from its text. Search, the spam filter, chats and AI use the text.
- After an update that changes the store, mail is downloaded again.
- A damaged file is kept beside the new one as `mail.sqlite3.damaged`. Letter
  says so and reads the mail again, also when the damage shows while it runs.
  Cases and decisions are in another file ([why](../adr/0004-two-databases.md)).
- Gmail's All Mail is read as well: mail that a filter kept out of the inbox is
  only there. Starred and Important repeat others and are skipped. Copies of a
  message share its place, which the copy that was read furthest decides.
- An analysis that says the same as before is not written again, and old mail is
  stored in groups. The first reading of 64,000 invented mails (255 MB) still writes
  about 7 GB to the disk for 415 MB of files: each mail is stored in steps and judged
  twice.
- That reading takes ten minutes on four busy cores, and judging again another ten. Letter
  needs up to 390 MB of memory meanwhile, about 300 MB afterwards and about 245 MB after its
  next start, all without a graphics card. Then 85 MB of it draw the window.

## Search

`SearchQuery::parse` reads what was typed, `MailStore::find` answers it.

| Typed | Finds |
|---|---|
| `invoice nord` | mail with both words, also as the beginning of a longer one, in subject, people, file names or text |
| `"host nord"` | the words one after the other, as they stand |
| `from:` `to:` `person:` | words that begin a name or an address |
| `account:` | short name, name or address of an account, or an unmistakable beginning |
| `case:HN-4711` | a number as a whole, also written `HN4711` |
| `type:` | `person`, `infrastructure`, `money`, `travel`, `security`, `social`, `newsletter`, `advert`, `unknown` |
| `place:` | `needs-me`, `unclear`, `later`, `quiet`, `spam` |
| `is:` | `unread`, `older-unread`, `starred`, `answered`, `draft` |
| `has:` | `file`, `picture`, `code`, `amount`, `sign-in`, `invitation` |
| `before:` `after:` | `2025`, `2025-11`, `2025-11-03`, `3.11.2025`; `after` includes the day |
| `in:` | `inbox`, `sent`, `drafts`, `archive`, `spam`, `trash` or the name of a folder |

- Every chip limits the result. Of several accounts, types, places or folders one
  is enough. A part that is no query is an error with its position and limits
  nothing.
- Accents, ё, ґ and the apostrophe of Ukrainian make no difference. Up to three
  letters are completed only in subject, people and file names.
- An address that somebody has is found as it stands. Longer ones that begin with it
  are left out then.
- **Mistakes.** When nothing has all the words, similar ones are tried: one
  mistake in 4 to 7 letters, two in longer words. The answer names them. Numbers
  and words in quotes are never changed. Only words that stand in a message now are
  suggested. Words of another keyboard layout are offered and not taken.
- **Answered** needs mail of the user that is no draft and not in spam or trash.
- **Counting** ends at 5,000 messages. Copies in several folders count once.
- **What was not searched** comes with every answer for each account: mail that is
  only on the server, folders that were never compared with it, mail without its
  text or with a part of it, and mail without an analysis. A folder that could not
  even be listed is known to `FolderHealth` only. Contents of attached files are
  never searched.
- **Removed accounts** leave no words behind. Those of single deleted messages stay
  in the list of known words until then.

## Synchronisation

`AccountSync` runs for each account and never ends by itself.

- **Connections.** One watches the inbox (IDLE), one reads folders when they are
  due, one reads history and closes afterwards. After "too many connections", or
  when the server just closes every second one, a single one does all of it in
  turn, and the state of the mailbox says so. New mail of another folder gives way to the
  inbox after each batch.
- **History.** Everything on the server is read, newest first: recent and unread
  mail with its text, the rest by headers and then in excerpts. There is no saved
  position. Each step compares the server with the store, so an interruption
  costs one batch. History stops at 1,500 MB a day; new mail does not.
- **Messages that cannot be read.** One such message does not stop the others.
  New mail arrives at least with its headers, or as an empty entry in Unclear
  that the message replaces later. Old mail is tried again after a day.
- **Read.** A mailbox counts as read when its mail is here, not when the list of it
  is. A folder of which nothing could be read keeps it from being called ready.
- **Alerts.** Only mail that arrives after the first pass over a folder counts as
  new. A folder that the server renumbered is emptied, read again and history
  again. Nothing is changed or downloaded by a number from before. A new message
  stays new until its alert was handed over, also when the program ends before.
- **Clock.** After a jump of the clock everything that waits is due at once.
- **Limits of time.** There is none for a whole answer, only for silence. A slow
  line that moves is not cut.
- **Health.** Each folder records its last success and its failure.
  `AccountState::of` turns that into what people see. An inbox that fails counts
  as not read after two minutes, a refused password at once. A refused password
  is not sent again until the user acts.

## Signatures

Some mail servers do not say whether a sender is genuine. For such an account
Letter can check DKIM signatures itself (`checks_signatures`, off by default).

- **What leaves the computer.** The DNS servers of the computer are asked for the
  keys of the domains that signed a message. Nothing is asked while it is off,
  nor for unsigned mail.
- **Answers.** Valid, invalid, or unknown. A missing, withdrawn or weak key, an
  expired signature and silence of DNS are unknown, never invalid. So is a
  genuine message that carries a second subject, sender, date, reply address or
  content type.
- **What is kept.** Keys stay in memory as long as their sender allows. The
  answer stays with the message, because senders withdraw or replace old keys. A
  proof is never taken back. Any other answer is looked for again when the
  message is analysed again and its source is at hand.
- **Mail from before.** When the check is switched on, and every hour after that,
  Letter looks through the newest 200 messages of the inbox. It fetches and
  checks those of the last 60 days that were never checked. An unknown answer is
  tried again for a day.
- **Old mail.** Invalid is said only of mail of the last seven days: a sender who
  replaced his key would make all his earlier mail look forged.
- **Limits.** 16 signatures and five seconds for one message; two seconds while
  DNS does not answer at all.

## Encryption

Letter trusts the certificate authorities it carries and those of the system, so
a mail server of a company works once its authority is installed there. A letter
names no computer: the greeting to the server is `[127.0.0.1]`, and the
Message-ID ends with the domain of the sender.

## Attachments

A synchronisation reads the first 512 KB of each message. The rest is
downloaded when a larger message is opened, or on request in a chat.

- **Open.** A click opens a file in the program the system uses for it. The copy
  is written to `opened` in the data directory and removed after a week, at the
  next start.
- **Save.** The arrow asks for a place, and "Save all" for a folder, where no file
  is replaced. Where the desktop has no such dialog, files go to the downloads
  folder. The menu "…" saves the message itself as an `.eml` file, or shows its
  source.
- **Programs.** A file that would run when opened (`exe`, `js`, `desktop` and
  others) carries a warning sign, and a click saves it instead. On Windows every
  file is marked as downloaded, so the system warns before running it.
- **Names.** A sender's name loses its path, characters that Windows forbids, and
  the marks that reverse text to hide the real extension.
- **Send.** The paper clip chooses files, and files can be dropped on a letter, a
  chat or a new message. Files are read when the message is sent. Above 18 MB
  Letter warns: encoding adds a third, and many servers stop at 25 MB.

Complete messages stay in the store up to 256 MB in total. Beyond that, those used
longest ago are downloaded again when needed.

## Threads and chats

A **thread** follows `References` and `In-Reply-To`. A **chat** in the
messenger view is everything exchanged with one person, group or mailing list
in one account. Quoted text is hidden in bubbles, and a subject is shown only
where it changes. Spam, trash and drafts are left out of both.

## HTML messages

`letter-html` draws a message in the mail view as its sender designed it. A
button in its header switches to text, and `reading.always-text` starts with it.
Chats always show text.

- **No tracking.** Pictures from the internet are blocked until the user asks
  for them, for one message or for all from a sender. Then the styles and
  fonts it links to are loaded as well. In spam they are never
  loaded on their own. Requests carry no cookies and no referrer.
- **No reach into the computer.** Scripts, frames and forms do not exist, local
  files are refused, and so are addresses in the local network. Behind an HTTP
  proxy, names are resolved by the proxy and only literal addresses are checked.
- **Honest links.** Only web and mail links open. Their real address is shown
  while the pointer is over them.
- **Text.** The text view takes its headings and links from the outline of the
  page. A link that the text does not contain stands below it, so nothing is lost
  by reading text. The outline also describes the drawn page to screen readers.
- **Keyboard.** Tab goes through the links, in the page and in the text, and shows
  where each one leads.
- **Colours.** A message that brings colours is shown on white paper. One
  without takes the theme, the font and the text size.
- **Width.** Messages wider than the window shrink to fit, to 45 % at most.
- **Quotes.** In a thread, repeated earlier messages are behind a "•••" button.

- **Time.** A page with more than 50,000 elements, with styles that compare
  thousands of neighbours, or without a layout after ten seconds is shown as text, and a line above says so.

A page is drawn in strips of 400 pixels, and only strips near the visible part
are kept. SVG pictures are not shown.

## Writing

A new message, a forwarded mail, a reply below a mail and a message in a chat use the
same parts, so all of them have the same sender, checks and "After sending".

- **Drafts.** Every editor saves two seconds after the last key and when it closes, also
  a reply. Drafts and letters that did not go out stand together under Drafts; see
  [Drafts](#drafts) for the copy on the server.
- **Sender.** A reply leaves from the address that the mail came to. A new message leaves
  from the address last used with that person, else from the address chosen for new mail
  in Accounts. The line says why, and warns when the address had to be guessed. If a
  server refuses the address, the letter stays here and can be sent from the main one.
- **Signature.** Each address can have its own, in Accounts. Another sender brings its
  signature along unless the text was edited in this letter. `writing.signs-answers`
  leaves it out of replies.
- **Recipients.** Reply-To is honoured, and "Reply to all" names the number of people.
  Suggestions start with the first letter, those the user wrote to first, always with the
  full address. A click on a person renames them, joins two entries, parts them again, or
  stops the suggestion. Undo brings it back. The server and the recipients never see who is in Bcc.
- **Text.** Bold, links, lists and quotes. The recipient gets HTML when the text needs it,
  always with a plain version.
- **Earlier mail.** The quote is folded and can be removed. It keeps its design and its
  files. Pictures from the internet travel only if the user had loaded them, and are then
  part of the mail. "Forward as file" sends the untouched mail as an `.eml` file. Files
  that cannot be read are named, and nothing is sent without them.
- **Checks.** One line each above "Send": a file is mentioned but missing, no subject, a
  person outside the conversation, an address almost like a known one, another sender than
  before, many visible recipients. A second "Send" goes past them. An address that no
  server takes, and a file that could not be read, have to be settled.
- **After sending.** The line says what becomes of the case, or of a mail in Unclear, and
  offers to bring the letter back if nobody answers. A question sets that by itself unless
  `writing.awaits-answers` is off. A case that asks for more than a mail, such as a form
  in a panel, stays open, also after a question, and nothing is put away beyond its due
  date. The wish is stored with the letter and carried out once a server took it, after a
  restart as well. When the end is taken back, the copy in Sent does not close the case
  again. A saved draft answers nothing, and a mail passed on to somebody else is no answer.
- **On its way.** Case, chat and Drafts say "leaving", "not sent" or "not confirmed". When
  the connection broke after the text went out, Letter looks for the mail in Sent. If it
  cannot tell, it asks before sending again, because the letter may arrive twice. What was
  waiting when Letter closed is asked about at the next start.

## Changes

What changes on the server:

| What you do | On the server |
|---|---|
| Read, sort, search, import accounts, look at Now, run a dry run | Nothing |
| Put mail or a case elsewhere in Letter: Done, Later, a decision about a sender | Nothing |
| Open a mail | It and the unread mail of its conversation are marked as read (`\Seen`). A mail that is passed with the keys in the split layout only after 1.5 s |
| Open a chat | Only mail that stood on the screen for 1.5 s is marked as read |
| Star | The star (`\Flagged`) is set or taken away |
| Archive, delete, spam, "not spam" | The mail moves to that folder. It is found by the mark of the server, or by its name in English, Russian, Ukrainian, Czech, Slovak or German; one that does not exist is created. Gmail archives into All Mail without a new label |
| Undo of these | The mail moves back |
| Send | A copy is filed in Sent, except on Gmail |

`Outbox` changes the server first and the store second when moving, because a
local move alone would be undone by the next synchronisation. A message whose
new folder was not read yet is found there by its Message-ID. If the target
folder does not exist, it is created. A copy of sent mail is filed in Sent,
except on Gmail, which files its own.

Once SMTP accepted a message, problems with filing the copy are only logged:
reporting them as a failure would make the user send the message twice.

## Jobs

`Jobs` changes any number of messages and can take it back. A job is written
into `work.db` first, then the store changes, then the server hears of it, in
steps of up to 500 messages.

- **At once.** Lists show the change before the server has it. Until then a
  synchronisation does not take it back.
- **Undo.** Only messages that the job changed return to what they were, each to
  its own earlier state. What never went out is cancelled without a trace, unless
  a newer job builds on it. Several jobs are taken back newest first. Undo works
  for 30 days. A deletion for ever starts after ten seconds, and only the user can
  start it. It can be called off as long as it is not over, for what no server has
  erased yet; the undo of an earlier act on the same mail calls it off as well.
- **Interruptions.** A step that broke off is compared with the mailbox before it
  is repeated, after a lost line as after a restart.
- **Order.** Up to 50 messages of the user go before large jobs. Steps that share
  a message keep their order.
- **New numbers.** `COPYUID` tells the UID of a moved message. Without it the
  message is found by its Message-ID, sender and date. When several fit, none is
  touched and the job reports it.
- **Refusals.** When the server refuses a step, smaller shares find the messages
  it means. Those return to their place, the others go on. What another device
  changed meanwhile is counted and stays.
- **Servers without `MOVE`.** A message is copied and then erased. When the server
  keeps the original, the copy is removed again, so nothing is there twice.
- **Gmail.** Archiving takes the inbox label off. A message that returns from the
  trash gets its labels back.

- **Pause.** A paused job waits, also after a restart, until the user lets it go on.
  The part that is on its way to the server is finished first.

## The plan

An act on more than 50 mails, on mail out of sight, a deletion for ever, and a
decision about more than ten mails first show a plan (`bulk/`). It is made of what the
store knows, so it needs no connection.

- **Fixed.** The mails stand fixed when the plan opens. What arrives meanwhile is
  no part of it, and mail that is as wanted already is not counted.
- **Left out.** Mail of an open case, unclear mail, mail put away, stars, people
  the user wrote to, and news of important organisations that nobody decided about.
  One tick takes such a line in. In the trash and the spam folder open cases, unclear
  mail and mail put away are left out as well. "Done" and "Later" leave out only open cases, and
  only when other mail was picked with them.
- **Limit.** One decision covers at most 200 mails.

## The journal

The journal (`journal/`) is read from `jobs`, `decisions`, the outbox and the places
of the mail; nothing is written twice.

- **Results.** "4 391 of 4 394, 3 changed elsewhere" counts what the servers took,
  refused or no longer had. An opened line names those mails first, with the reason.
- **Way back.** Acts can be taken back for 30 days, and stand for a year. The undo is an
  entry of its own. A decision taken back also returns the mail that it moved on the
  server, once no other decision about that mail counts, and the spam filter forgets it.
- **One line.** A job that only carries out a decision is told by the decision, unless
  a server refused something. A job on its way says how much of it is on the server.
- **Sum.** Every mail that came in the period stands in one place. When the places do
  not add up to the number that came, the line says how many are missing.

## Drafts

`Drafts` saves every change in `work.db` and copies the text to the Drafts folder
of the server when the editor closes or after two minutes without a change.

- **One copy.** A new version goes up first, then the former one is removed by its
  number. That needs `UIDPLUS`; without it, drafts stay on this computer. On Gmail
  former versions go to the trash, because All Mail would keep them otherwise.
- **Interruptions.** Each version has its own Message-ID, written down before the
  upload. After a broken connection the next round looks for it.
- **Large files.** Files go along up to 1 MB together. The others stay on this
  computer until the message is sent.
- **Other programs.** A version saved elsewhere is never overwritten: both stay in
  the list. Opening such a draft makes it one of Letter's, and the next upload
  replaces it, unless a part of it could not be taken over: an unread part, a
  recipient without an address, a sender that is none of the user's addresses.
- **Undo.** A draft that was sent or thrown away leaves the server after a minute
  and can be restored for a day.

## Outbox

`PostRoom` sends mail in the background. A message is encoded once and written
to `work.db` through the port `OutboxLog` before its first byte goes out, so a
later attempt sends the same Message-ID.

- **Undo and later.** Both are one moment, `send_after`. Until then the message
  can be recalled. A draft has one entry, however often it is sent. A new text
  replaces the old one as long as the server cannot have it; after that `post`
  answers `AlreadyPosted`, so a changed text is never dropped quietly.
- **One sender.** Taking a message is one atomic change, so it is never sent
  twice. There is one `PostRoom` in one process: two could both file a copy.
- **After a restart.** Letter asks before it sends mail that was in its undo time
  or is more than two hours late. Other waiting mail goes out by itself.
- **No connection.** The message waits and is tried again after 30 seconds, then
  less often, at last every 15 minutes.
- **Refused.** The password, the sender, one recipient, the size or the text is
  named with the words of the server. One refused recipient stops the message
  for all.
- **Unclear.** If the connection ends after the text and before the answer, or
  Letter ends while it sends, nobody knows whether the message arrived. The
  Sent folder on the server is asked: for a day on Gmail and Microsoft, for five
  minutes elsewhere. A message that is found there was sent. Any other one stays
  unclear until the user decides.
- **Originals.** The styles of a quoted or forwarded message count only inside it.
  It loads nothing from the internet: such a picture becomes its description, so
  a tracker does not reach the next reader.
- **Copies.** The copy in Sent is looked for before it is uploaded, so a crash in
  between makes no second one.

A daily copy of `work.db` marks its waiting mail as unclear, because after a
return to that copy nobody knows what went out since.
