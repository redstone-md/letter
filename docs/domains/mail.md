# Mail

## Store

Messages live in SQLite with a full-text index (FTS5). Lists, chats and search
read only the store, so they work offline.

- The HTML of a message and the pictures inside it are kept compressed, apart
  from its text. Search, the spam filter, chats and AI use the text.
- After an update that changes the store, mail is downloaded again. An update that only
  adds tables keeps it, as versions 13 and 14 do.
- **Mail with wrong letters** from before version 14 is repaired without loading everything again.
  A walk through the store, newest first, finds it by its text. Subject and sender are put right at
  once. The text is read again from the kept source; without one, mail of the last 90 days comes from
  the server again and older mail when it is opened. Until then it stays as it was. What the server
  no longer has and no source was kept of stays garbled.
- A damaged file is kept beside the new one as `mail.sqlite3.damaged`. Letter
  says so and reads the mail again, also when the damage shows while it runs.
  Cases and decisions are in another file ([why](../adr/0004-two-databases.md)).
- Sources kept with cases go back into a store that was made anew, before the servers are
  asked. One whose server copy does not turn up after a complete reading counts as lost there.
- Gmail's All Mail is read as well: mail that a filter kept out of the inbox is
  only there. Starred and Important repeat others and are skipped. Copies of a
  message share its place, which the copy that was read furthest decides. Mail
  that goes from there to the inbox or to another folder gets a label and stays,
  because taking it out of All Mail may delete it.
- An analysis that says the same as before is not written again, and old mail is
  stored in groups of up to 100. The network is asked for signatures before a group begins, so
  nobody waits for it. The first reading of 60,000 invented mails writes about 8 GB to the disk:
  each mail is stored in steps and judged twice.
- All mail is judged on one thread, new mail first. Patterns and the allocator keep memory for each
  thread that used them. Old mail is fetched for three accounts at a time, unless one of them is slow.
- Memory is given back one to two minutes after the last mail, every two minutes while mail streams in,
  and every ten minutes otherwise. Without a window no list is read, and on Windows the graphics
  card is let go of after two minutes.
- Measured on Linux with 12 mailboxes, 60,200 invented mails, four busy cores and no graphics card.
  Private memory is the part that no other program shares:

  | | Before | Now |
  |---|---|---|
  | First reading, most memory, private | 363 MB | 259 MB |
  | First reading, most memory, all | 520 MB | 426 MB |
  | First reading, processor time | 17 min | 15 min |
  | At rest with a window, private | 184 MB | 160 MB |
  | At rest with a window, all | 347 MB | 316 MB |
  | At rest after a start in the background, private | 140 MB | 98 MB |
  | At rest after a start in the background, all | 202 MB | 166 MB |

- Measured on a Windows Server 2025 runner with 12 mailboxes, 24,000 invented mails and no real
  graphics card, two runs each. A driver of a real card needs memory of its own on top. Committed
  memory counts here, because Windows takes unused pages out of the working set by itself:

  | | Before | Now |
  |---|---|---|
  | First reading, most memory | 248 to 259 MB | 208 to 211 MB |
  | First reading, written | 3.2 to 3.5 GB | 2.5 GB |
  | At rest with a window | 83 MB | 83 MB |
  | At rest, three minutes after closing it | 87 MB | 55 MB |
  | At rest after a start in the background | 54 MB | 53 MB |
  | Processor at rest with a window, of one core | 0.5 to 1.0 % | 0.3 to 0.5 % |
  | Window back five minutes after closing it | 26 to 42 ms | 30 to 32 ms |
  | First window after a start in the background | 33 to 39 ms | 48 to 59 ms |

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
  even be listed is known to `FolderHealth` only. Of attached files only the text of
  PDF is searched, once it was read ([below](#text-of-pdf-files)).
- **Removed accounts** leave no words behind. Those of single deleted messages stay
  in the list of known words until then.

### On the server

`ServerSearch::ask` asks the server of one account when mail is not complete here. What it
finds is stored and placed like old mail, without an alert.

- **Read only.** Folders are opened with `EXAMINE` and mail is read with `BODY.PEEK`, so
  nothing on the server changes. The user has to ask for it.
- **Words** go out in UTF-8. A server that refuses it names its charsets, and the question is
  put again in one that has all the letters. Gmail gets its own search (`X-GM-RAW`) in All
  Mail, spam and trash.
- **Limits** that a server cannot check, such as places and types, are checked here
  afterwards. A search with nothing else is refused as `NothingToAsk`.
- **Bounds.** At most `limit` mails are read, the newest of each folder, for up to a minute.
  The answer names the folders that were left out.
- **News.** Mail that came after the last synchronisation of a folder is only counted, as
  `arriving`. The synchronisation brings it, so that it can raise an alert.

- **In the window** `command/asking/` keeps the newest question with one answer for each
  account. A line below the finds of the command field asks, and a button above the results in Mail
  does. A second press asks those that failed, or for more of those that have more. What only
  a server finds stands in a group of its own, because a search here would leave it out.
- **Threads.** The round holds its connection, which cannot be shared. What borrows it over
  an `await` keeps the whole search from running on the network runtime.

`ServerSearch::largest` names the largest mails of an account over all folders, from one
megabyte. It asks for sizes only and brings the headers of what is missing here.

### Saved searches

`WorkStore::views` keeps searches with a name and an order in `work.db`. A chip that a
newer program wrote makes the view unreadable (`query` is `None`), and it stays stored.

## Text of PDF files

`Documents::read_waiting` reads the text of attached PDF files in the background. The text is
found by the search and comes to the analysis as `MessageContent::file_texts`.

- **A process of its own.** Each file is read by `letter-document-reader`, or by the program
  itself when it was started to call `read_document`. It gets the file on its standard input
  and no environment. After 15 seconds or 512 MB of memory it is stopped. Files over 25 MB are not
  opened, and 256 KB of text are kept.
- **What cannot be read** (broken, protected by a password, stopped, too large) is a
  `Gap::File`, like any file that Letter did not read. The rules then leave the mail in
  Unclear when its sender is known or important. A file is tried once.
- **Scans** hold no text. There is no recognition of letters in pictures.
- The memory is measured every 10 ms, so a file can take more for that moment. The process is
  not kept from the network or the disk by the system.

## Invitations

- **Versions.** `MailStore::meeting` compares all mail of an account about one meeting: changed,
  replaced, cancelled, the last answer of the user and those of guests. Only mail from the
  organiser, or from whoever sent the invitation, changes a meeting, and only if its sender is
  confirmed at least as well as that of the mail it changes. Other mail in the name of the
  organiser stands under `claims`. Single dates of a series are listed apart.
- **Older mail.** Programs before version 13 of the store did not write down how well a sender
  was confirmed. After the update Letter looks through the mail that is here and judges only
  that about meetings once more, of the last 90 days.
- **Disputes.** `Meeting::disputes` names the earlier invitation that a mail would change if its
  sender were known as well. Its card says so and offers no main answer.
- **Answers.** `Invitations::answer` writes accepted, tentative or declined (RFC 5546 and 6047)
  from the address that was invited to the organiser alone, and `PostRoom::post_mail` sends it
  with the usual time for undo, and withdraws an earlier answer that still waits. An old,
  cancelled or own invitation is refused.
- **The card.** It draws what `MailStore::meeting` says, in the time zone of this computer, and
  names the time that the organiser wrote. "Accept", "Maybe" and "Decline" name who gets the
  answer. After a press they rest until the answer is out, because `own_answer` only knows what
  stands in Sent. A case that is nothing but the invitation ends with the answer.
- **Bounds.** 1 MB and 5 calendars of a mail are read, 20 events and 500 guests.

## Fill level

The worker asks for the quota of the inbox once an hour (`GETQUOTAROOT`, RFC 9208) and keeps it
in `work.db`. `MailboxSpace::level` warns from 90 percent and is nearly full from 97. Seznam
takes 120,000 mails and does not say so; there they are counted. Where a server names no limit
the level is unknown, also when its answer cannot be read. After a broken connection the last
level stays. The window shows measurements of the last 24 hours: Accounts from 90 percent on,
Now from 97.

## Synchronisation

`AccountSync` runs for each account and never ends by itself.

- **Connections.** One watches the inbox (IDLE), one reads folders when they are
  due, one reads history and closes afterwards. After "too many connections", or
  when the server just closes every second one, a single one does all of it in
  turn, and the state of the mailbox says so. New mail of another folder gives way to the
  inbox after each batch.
- **History.** Everything on the server is read, newest first: recent and unread
  mail with its text, the rest by headers and then in excerpts. Mail of up to
  128 kB is read whole at once, 25 of them in a batch. There is no saved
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

## Leaving a newsletter

`Unsubscriber` acts only after a click, and only for a sender that is proven. The wish
stands in `work.db` first and waits for the end of the undo time. Then one way is taken:

1. **The request of RFC 8058.** Only when a DKIM signature that is aligned with the one
   address in From covers `List-Unsubscribe` and `List-Unsubscribe-Post`, and each of
   them is there once. The signature is checked anew over the whole source.
2. **A letter to the list** from the address that is on it, through the outbox. Its text is
   always "unsubscribe". Of a `mailto:` address one recipient is taken, and of its subject the
   word for leaving with one key at most. If the recipient is not at the domain of the sender,
   an aligned signature has to cover `List-Unsubscribe`. `Unsubscribe::possible_letter` shows
   both before the undo time ends.
3. **The page**, as a link. Letter does not open it.

- **The request.** `POST` over HTTPS at port 443, without cookies, login or the name of
  the program, and past the proxies of the system. The server needs a name, and every
  address behind the name has to be public. A redirect is followed up to three times,
  only on the same server and only with 307 or 308. Every other answer but success is
  a refusal.
- **Which newsletter.** Its list id counts together with the domain of the sender, so nobody
  else can answer for a list by copying its id.
- **Once.** A newsletter is asked one time. A request that may have arrived is unclear
  and never repeated. Without a connection it is tried again for a day.
- **After a restart** Letter asks about wishes that were in their undo time.
- **Still writes.** For a hundred days Letter looks every six hours for mail that came
  more than ten days after the wish went out. Then, and after a refusal,
  `Unsubscribe::still_writes` is true.
- **The window.** "Unsubscribe" stands beside a mail with a proven sender and below a
  group of newsletters; U opens the same sheet. The sheet shows each way that may be taken.
  The press writes the wish down for ten seconds and makes the newsletter quiet with the
  same step, and one undo takes both back. `carry_wishes` does the rounds. What became of a
  wish stands above the mail and in the journal; a wish that Letter was closed over asks
  in the line of the outbox.
- **What leaves the computer.** The DNS is asked for the key of the sender and for the
  server of the newsletter, and that server learns the address of this computer.

## Encryption

Letter trusts the certificate authorities it carries and those of the system, so
a mail server of a company works once its authority is installed there. A letter
names no computer: the greeting to the server is `[127.0.0.1]`, and the
Message-ID ends with the domain of the sender.

## Attachments

A synchronisation reads the first 512 KB of each message. The rest is
downloaded when a larger message is opened, or on request in a chat.

- **Open.** A click opens a file in the program the system uses for it. When no
  program opens it, Letter says so and offers to save it. The copy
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

## Alphabets

- **Named wrongly or not at all.** Many programs call every text Latin-1, ASCII or gb2312. Letter
  compares the letters that the name gives with those of 25 alphabets (`parsing/latin.rs`,
  `parsing/sense.rs`), for the text, the headers and names of files. It takes another one only when
  the named one gives words that no language writes, so "Schůzka s Müller" stays. UTF-8 that is valid
  always wins. Of 10,620 invented texts under all names 576 stay wrong (4,296 before): mostly Estonian
  and Turkish ones that are short. None with the right name was among them. Half-width Japanese
  letters with few of them in a text can still be taken for Latin ones.
- **Stored already.** Mail of older versions with doubtful letters is repaired at the first start, and
  marked until its source is read again: what the source says then replaces the repaired subject.
- **Lost before sending.** Some programs write "?" for a letter that their alphabet lacks. Three of
  them between letters, and a line above the mail says so. Addresses, code, questions as in Spanish
  and lines whose writer could write all letters do not count, unless there are twelve.
  `letter-language/src/lost` works out from the surviving letters which ones are lost, capitals apart
  from small ones. It puts a word back when one word fits, or is 30 times as common as the next, and
  two texts have it; ten for a word with fewer than three letters left or a sign at its end. The words
  come from the newest 1,500 mails and the texts of Letter, are learned when the first such mail is
  opened, and stay in memory only.
- **Filled in** are Czech, Slovak, Polish, Hungarian, Romanian and Turkish, where 98 to 100 of 100
  changed words were right in invented mail; the wrong ones were mostly a capital. That is a tenth to
  a fifth of the lost words, and half of them in Czech after 600 mails; the others keep their sign. Mail that has no letter
  beyond ASCII left, Slovak without an "ň", and all other languages get the line alone.
- **Marked.** Filled in words have dots below, in the text, in chats and in the design. In a text and
  a chat the pointer shows what came. Subjects have no dots.
- **The line does not push the text.** That letters are missing is known with the text (`Letter` in
  `mail/dossier.rs`). The words follow, so the line has the height of the longest it may say from the start.
  A bubble asks its own text until the whole mail was looked at.
- **Never touched** are addresses, sums, codes, what follows a word for a password, short words before
  a number ("?t 5. 1."), names inside a sentence and a sign that may end one.
  The list, cases, spam, search and answers keep what came. "Show original" shows it, and copying
  takes what is shown.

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
- **Width.** Messages wider than the window shrink to fit, to 45 % at most. Measured are
  the pictures, the words and the boxes around them that have a border or a colour, because a cell
  of a table does not tell that its content is wider. What the sender put out of sight does not count.
  An address or another long word breaks instead of making the page small. The page is laid out at most
  three times, so a box of 100 % with a padding shrinks once, and designs that begin on the right keep
  their left side.
- **Quotes.** In a thread, repeated earlier messages are behind a "•••" button.

- **Time.** A page with more than 50,000 elements, with styles that compare
  thousands of neighbours, or without a layout after ten seconds is shown as text, and a line above says so.

A page is drawn in strips of 400 pixels, and only strips near the visible part
are kept. SVG pictures are not shown.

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
| Search on the server | Nothing |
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
  While 200 mails or more come back, a notice says so and a second Ctrl+Z does
  not reach the act before.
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
- **Servers without `UIDPLUS`.** `EXPUNGE` erases everything that is marked as
  deleted there. Letter takes the marks of other programs off, erases its own
  messages and sets the marks again. When the connection breaks in between, those
  marks are lost: the messages of the other program stay and have to be deleted
  there once more.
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
- **Left out.** Mail of an open case, unclear mail, mail put away, mail whose text was not read yet, stars, people
  the user wrote to, and news of important organisations that nobody decided about.
  One tick takes such a line in. In the trash and the spam folder open cases, unclear
  mail and mail put away are left out as well. "Done" and "Later" leave out only open cases, and
  only when other mail was picked with them.
- **Not read yet.** Mail whose text is missing stands on lines of its own. They can be
  ticked, or the act is repeated once the mail was read.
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
