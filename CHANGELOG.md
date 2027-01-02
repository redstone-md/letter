# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.0.6] - 2027-01-02

Opening a mail no longer stops the window, and every wait says what Letter is doing and how far it is.

### Added

- The foot of the sidebar says what Letter is doing and how far it is: mailboxes that are checked, older
  mail, mail that is judged again. A click opens a list of all of it, which also names every mailbox
  whose server does not answer, and why. At rest the line says how long ago the mailboxes were read, and nothing moves.
- One sign for work whose end is not known, a postmark with a turning arc, always beside words. It
  appears after 0.3 seconds, so what is quick does not flash, and it stops turning when a server has
  said nothing for 20 seconds. It stands at a file that is fetched, at the rest of a large mail, at the
  provider of a new address, at a draft of another program, at translations, the journal, the groups,
  imports and copies. One bar, in one look, stands wherever the number is known: searches on servers,
  older mail for each mailbox, connecting several mailboxes, languages, updates and large jobs.
- After the time to take a letter back, the title bar says that it is being sent, until it is out or for
  one minute. The same place says that a mail is read to be passed on, or its original fetched.
- A translation of several paragraphs says how many of them are here.
- A file, the rest of a mail and an original say while they are fetched how much has come. The mark turns
  as long as something comes.
- A start that takes longer than 0.8 seconds opens a small window that says so.

### Changed

- Opening a mail looked through all the mail of its mailbox. On Linux with 35,000 invented mails the window
  stood still for up to 1.2 seconds when the files were not in memory; now for less than 0.1.
- A mail, a conversation and the mail of a notification are read beside the window, which answers keys
  meanwhile. The head stands at once; after 0.3 seconds bars stand where the text will be.
- Another folder or the first search keeps the old rows for 0.3 seconds and then shows the places of the
  new ones. The results of one search stay until those of the next are here. No key acts on a row that
  is not on the screen.
- A chat that was clicked is marked at once.

### Fixed

- A list, a search or a chat said that it was empty while it was still being read.
- A second click on a file that is being fetched opened it twice.
- A key pressed while a mail is on its way means the case of its conversation, and a mail marked as unread
  meanwhile stays unread.
- A draft of another program that was still being fetched took the place of a letter begun meanwhile.
- After a quick restart the foot says at once that the mailboxes are checked. A fault of the last run is
  shown only when it is one of this run, too, or when nothing answers for 20 seconds.
- "Check mail" in the menu of the tray shows how far the check is, like the button.
- A conversation with hundreds of mails scrolls without drawing those that are out of sight.
- A date with its year has room in search results.

## [0.0.5] - 2027-01-01

Spam found from the first day, mail without broken letters, tables that stand still, less memory, and
fewer false cases. The program judges the mail of the last 90 days again after the first start, which
takes a few minutes in a large mailbox.

### Added

- Spam stands under Spam from the first day, without any training: shops with two pictures for somebody
  else, gifts of money, prizes, blackmail, traps for your mailbox. Letter looks at who it is written
  to, at the address of the sender, at how it is built and at what it offers, in 39 languages, and
  says which signs it found. Only signs that honest mail does not have together count. Mail of people
  you know and answers to you are never spam by signs.
- "Not spam" speaks for the sender: the next mail from this address stays in sight, too.
- One mark as spam catches the campaign: pictures with the same name or subject go too, from any
  address, also what waits already. Undo gives them back.
- A case of somebody you know names blackmail with a wallet and traps for your mailbox: the account
  may be in other hands.

### Changed

- Words of earlier spam put a mail under Spam only when the address or the build of the mail speaks
  for it, too. Alone they also hit honest mail about money and prizes.
- "Spam" about mail whose answers go elsewhere, such as that of a web form, reaches mail like it and not
  everything from the address.
- A code from a stranger who offers games or a prize does not ring.
- Letter needs less memory: on Linux with 60,200 invented mails up to 259 instead of 363 MB during
  the first reading, 160 instead of 184 MB with its window open and 98 instead of 140 MB after a
  start in the background.
- It writes less to the disk, above all while it fetches copies of undecided mail every hour.
- Without a window no list is read again, and on Windows the graphics card is let go of after two
  minutes: Letter then holds 55 instead of 87 MB, and its window comes back as fast as before.

### Fixed

- Tables no longer move by themselves. On Now, Unclear, Later, in lists of mail and in the messenger the
  rows stay where they are while a mailbox is checked, a fault comes or goes, or mail arrives. What is
  new is counted on a button in the head, "Show 2 new", and appears with a click, with G T, when mail is
  asked for by hand (Ctrl+R) or when the page is opened again. The button is blue while a case that needs
  you waits behind it, and one that is due within four hours stands in the title bar as well. On a page
  without rows a case appears at once. A case that was settled on another device stays dimmed until then.
- The journal and the groups of notices and newsletters keep their rows in the same way.
- Now has one line below its title that is always there: how far the mailboxes were read, or what is
  wrong and what helps. Several faults open over the list instead of pushing it down.
- The offer of an update and the questions at the lower edge wait until a page is opened.
- The rows of the accounts page and the line about the mailboxes in the sidebar keep their height. In an
  opened mail the text appears together with the notes above it.
- "Failed in 3 minutes" says how long the work took and is no deadline, in 20 languages. Such builds
  stood on Now as overdue. Nor is the day a deadline on which something was issued: "renewed today
  and valid until 1 March".
- The line at the foot of a mail that names the owner of its text ("Copyright © 2026 ...") is no
  complaint about rights, in all 39 languages. A real complaint, a lock and a date still count, also
  right beside it, and so does a mail that begins with such a line.
- The same work that fails again joins its open case and rings once a day: twelve failed runs of
  one workflow on one branch are one case with twelve mails. Where the title does not name the work
  ("Backup failed"), the text has to be the same but for times, commits and run numbers. A mail that
  says more than the failure (a request, a payment, a lock, a deletion, a date) has a case of its own.
- Later reminders about the same domains, project or invoice join the open case and still ring. The
  newest title and text show, with the nearest date that still lay ahead. One domain more or less, another
  project, another product (a certificate, a mail plan) and another trouble have a case of their own,
  and so has a reminder with a nearer date than the one you set. The three cases that
  0.0.4 made of three warnings become one, unless you touched them.
- New terms of a service that you are only asked to review are no case for the day they take effect.
  With a loss, a price, or anything to sign, send or move by then they are one, as before. The mail stands in Unclear, with its day.
- "You have at least 30 days after this notice" counts from the mail. The day of the change itself
  stood there, so the case looked overdue the next morning.
- "New sign-in. If this was not you, reset your password immediately" is no overdue case and stands in
  Unclear. A sign-in that is called suspicious or of somebody else, from an unknown device, or with a
  payment, a changed address or a locked account still opens one. A new app password or key does too,
  but without an hour that has passed on arrival, in 17 languages.
- A comment of a program on a pull request ("reviewer[bot]") opens no case for the losses and dates in
  its review, and code in such notices counts for nobody. One about something of yours with a day does:
  "Your access token expires on 30 December". A notice that a person pastes there counts. A failed deployment and a request for your
  review stay in sight.
- Quotes show the words of a mail without its markup: "B's cart" and not `B&apos;s <code>cart</code>`.
- "Your project birch-shop will be paused" is a case. The word "shop" in the name was taken for a
  thing that is not yours, and so were "bot", "budget" and others behind a hyphen.
- A date or a loss that older rules misread goes from a case when its mail is judged again. A date
  that you set, or that another mail of the case named, stays.
- The note that the middle of a long mail was not read leaves its case when the mail is read whole,
  and the row does not show it beside a loss or a date.
- Cases that only the old rules opened leave Now once, with the first start: the mail of the last 90
  days is judged again. A case that you touched, that holds several mails or whose mail still warns
  of a loss or names a date stays.
- A case that you closed and took back, or decided about once, does not leave Now by itself. Undo of
  "Spam", "Stay visible" and "Not a case" brings it back too.
- A date that you gave to a case during the first reading of a mailbox could be lost with the case.
- A designed mail of up to 128 kB is read whole at the first look. The limit was 16 kB, which its
  styles often fill, so a warning in the text could be missed until the mail was read again.
- A case without a date says "no date" and no longer "today". It is as urgent as before.
- The row of a case offers Reply only where answers are read. A reminder of a program offers Open.
- Czech, Polish, Hungarian, Turkish, Baltic and Greek letters are right in mail whose sender names a
  wrong alphabet or none, in the text, the subject, names and files. Mail that is stored already is
  repaired by itself; only such mail is loaded again.
- A mail that arrives with "?" in place of letters says so in one line: its sender's program lost
  them. In Czech, Slovak, Polish, Hungarian, Romanian and Turkish Letter fills in words that your own
  mail knows and that are certain, with dots below; many stay as they came. "Show original" shows the mail as it was sent.
- The translation of such a mail no longer breaks a sentence at every "?", gets whole words, and says
  that it may be wrong.
- Designed mail is no longer cut at the right edge of a narrow column, and a long address in it
  breaks instead of making all letters small.

### Known limits

- Spam is found by its signs in invented mail only so far: 147 of 172, and none of 280 honest mails that
  were written to mislead the rules stood under Spam. Expect less from real mail. What looks like honest
  mail of a stranger, and fraud in the name of a bank, an office or a boss, stays in Unclear.

## [0.0.4] - 2026-12-31

Settings in categories, a sidebar that unfolds again, and more one-time codes.

### Changed

- The settings are sorted into ten categories, listed at the left: General, Appearance, Reading,
  Sending, Notifications, Organisations, Sorting mail, Modules, Your data and About. The list of
  organisations has a page of its own and a field to find one.

### Fixed

- A folded sidebar has the button that unfolds it. Until now only Ctrl+B did.
- More one-time codes are found, in all 39 languages: a number that a mail only asks to type ("Type
  7306 in the app to confirm your e-mail"), codes with letters ("R7KM3Z") as readily as those of
  digits, and codes to reset a password or to get back into an account. A sender's name such as
  "Hotel Birch" or "Harbour Meeting Rooms" no longer hides the code of an account there, nor does an
  advertisement below the code of a mail about an account.
- A code with two or more letters in front is copied whole ("KX-90417"), except for labels such as
  "FB-", "PIN-" and "Code-", which are left out. Codes of meetings, exams and classes are no longer
  offered when they end in minutes.
- Codes of a course, a service or a parking zone are no longer offered ("Zone code is 610512").

### Known limits

- In a blind test on 373 new invented mails in 37 languages Letter found 139 of 168 codes; 0.0.3 finds
  103 of them. It offered three wrong codes in 205 mails without one, of a course, a service and a
  parking zone; all three are repaired since. A number typed after signing in, such as that of a poll,
  may still be taken for a code.

## [0.0.3] - 2026-12-31

Letter in 39 languages, translation of mail on your computer, and codes one key away.

### Added

- One-time codes lie ready as a button in the list and in the opened mail, and Shift+C or "Copy
  the last code" in the command field copies the newest one from anywhere. More forms of codes
  are recognised: `G-482913`, `123-456`, `ABCD-EFGH`, `4 8 2 9 1 3`, and a code on a line of its own.
- "Confirm email" for a mail that asks to confirm an e-mail address, with the registered domain it
  opens, only when the sender is proven and the link leads to the sender's own domain. For a sender
  who writes for the first time the button stands only in the opened mail.
- An alert about a case has the button "Done".
- Translation of mail on your computer, with T, from the menu or with Ctrl+K, in the reader and in
  the messenger. A mail in a language that you do not read offers it in one line. 34 European
  languages; each is downloaded once, after a yes. Links, numbers and account numbers stay what
  they are, sums are written as you are used to ("12.500 €" becomes "12 500 €"), HTML mail keeps
  its design, and the original is one key away. A language that was guessed wrong can be put right.
  The settings hold the languages you read and the downloaded ones.
- The interface in 37 more languages, 39 altogether: every European language in which Letter reads
  mail, and Serbian in both alphabets. Letter begins in the language of the system; Settings offers
  all of them, each by its own name. No native speaker has read the new texts yet: [corrections are
  welcome](docs/interface-languages.md#correcting-a-text).

### Changed

- A copied code stays out of the clipboard history and the cloud of Windows and leaves the
  clipboard after three minutes. On Wayland desktops that let no program change the clipboard from
  the background it leaves when you come back to Letter. Codes offer no button once their time is
  over.
- Alerts show the code, the domain of the sender and "Copy 482 913" when content is not hidden;
  with hidden content the button says "Copy code".
- Alerts go from the screen when the mail was read elsewhere. On Windows they are really
  withdrawn, show the picture of Letter, and a code obeys the focus mode.

### Fixed

- One-time codes and "Confirm email" are found in mail of all 39 languages. In Belarusian, Czech,
  Greek, Spanish, Icelandic, Luxembourgish, Latvian, Slovak, Turkish and others many usual wordings
  were missed, such as "Týmto kódom sa prihlásite" or "482913 kodunu girin".
- The code of a parcel, an order, a booking, a voucher or a postal address is no longer offered as a
  code to sign in, in the same languages.
- Codes to reset a password, codes of four digits below "Enter this code to sign in", a PIN that ends
  a registration, codes drawn in boxes or brackets, and codes in mail that names a bank, a customer
  or a brand such as "Fern & Oak" are found.
- The codes of a stay, a meeting, a licence, a document, a survey, a locker or a gift card, and codes
  that a mail only tells about or asks you to say on the telephone, are no longer offered.
- "Confirm email" is no longer offered in a mail that threatens to close an account, nor in Czech
  for the address of a delivery.

### Known limits

- In two blind tests on 779 invented mails in 40 languages and scripts Letter found 200 of 328 codes
  and offered one wrong code in 451 mails without one, the passcode of a meeting. It misses most
  often a number without the word "code" beside it, such as "Type 7306 in the app", and codes with
  letters that reset a password.

## [0.0.2] - 2026-12-31

The first minutes are easier: a setup program, a welcome, and guides for signing in.

### Added

- A welcome for somebody new: a short intro that any key ends, with the language and the light
  or dark look on the same page.
- A setup in four steps with one question per page: mail, old mail, alerts and the background.
  A closed window loses nothing but the open page.
- A guide for connecting a mailbox: the steps at the service stand beside the form, and after a
  refused password what to check stands in their place.
- A tour of five stops on invented mail in a window of its own. Each stop is over when you did
  what it shows.
- While the first mail is read, Now says how far it is and what one could do meanwhile.
- "Set up Letter again", the tour and the intro in Settings, and "tour" and "setup" in the
  command field.
- `letter --demo` takes `--tour` and `--theme`.
- User names for the incoming and the outgoing server can be changed under "Servers".
- A refused sign-in says next to the password what to check for this service, step by step, with
  its help page and the words of the server behind "Details".
- For an own domain at iCloud the form asks for the `@icloud.com` address, the only one that
  iCloud lets in.
- Connecting a mailbox also tries the server for sending, and says so when mail can be read but
  not sent.
- Accounts from Mailspring and Thunderbird can come over with their passwords: press "Import with passwords".
  Letter reads them only after that press and puts them into the keychain of the system. Where a
  password cannot be read, its field stays open to type. A primary password of Thunderbird is
  asked for once. Mailboxes that Letter cannot take are named with the reason.
- A password of its own for the outgoing server, by hand or from the other program. Each server
  gets only its own.
- `letter quit` and the setup also end the `letter mcp` that AI programs started.
- A setup program for Windows, in 23 languages and without an administrator. It asks a running
  Letter to close once its letters are out, updates an older version and keeps mail and settings.
  Uninstalling asks whether local mail, settings and passwords go as well. The zip stays as the
  portable version.
- The disk image for macOS opens as a window with an arrow from Letter to Applications.
- `mailto:` links open a new letter. On Windows and Linux Letter can be chosen as the program for
  mail.
- `letter quit` ends the running Letter after its letters are out, and `letter forget-passwords`
  deletes its passwords from the keychain.
- The package for Debian and Ubuntu describes Letter to the software centre.
- Letter looks for a new version on GitHub once a day and offers it in a line at the lower edge of
  the window, with what is new. "Later" is quiet for three days. The settings show when it looked
  last and switch it off.
- One button brings the file, which is checked against two checksums, and puts it in place: with the
  setup on Windows and in `Letter.app`. For the other packages Letter opens or shows the file and
  says what to do. It never ends for an update while a letter goes out. If the setup fails after
  Letter has ended, the next start says so.
- A [website](https://redstone-md.github.io/letter/) in English and Russian.

### Changed

- Gmail and Google Workspace have one way to sign in: the button "Sign in with Google", also for
  mailboxes from another program, where one press leads through all of them. App passwords are no
  longer asked for. Mailboxes that work with one go on as before. A build without a registration
  at Google still asks for an app password.
- While Letter waits for the browser, the form offers to open the page again or to copy its link. Among
  mailboxes from another program one can be skipped, and "Cancel" works until the mailbox is connected.
- The registration at Google that comes with Letter goes before one that you entered yourself, which
  only renews the sign-ins made with it.
- `updates.daily` is on unless you switched it off, and `updates.address` is gone. Nothing asks for
  consent on the page Now any more.

### Fixed

- On Windows a file that somebody else has open for a moment, often a virus scanner, no longer
  fails the settings that are saved or an update that is brought. Letter tries again for a second.
- On Windows "Sign in with Google" could open no page and say nothing. Letter now starts the
  default browser itself, and says so when a page does not open, with the link to copy. This holds
  for every link.
- A sign-in in the browser that failed at once could end Letter. Why it failed now stands on the
  form, and the usual errors of Google are told in plain words.
- A client ID or secret pasted with spaces, quotes or `https://` works.
- Signing in to Gmail as another user no longer puts that user's mail into the mailbox. On a company's
  domain Letter asks when the user differs from the one known until now.
- A password that a server refused is not sent again until it is changed.
- iCloud accepted no app password, because Letter always gave the whole address as the user name.
  Now it gives the part before the @ first, as Apple asks, and the address when that is refused.
- Spaces, line ends and invisible characters copied along with a password no longer spoil it.

## [0.0.1] - 2026-12-30

The first release: an early version for people who want to try Letter. The programs have no
paid signature, so Windows and macOS warn before the first start. Copies of mail and
decisions made with it will be taken over by later versions, but not the other way round.

### Added

Mail that needs you:

- Now: a mail from a sender you know that names a loss, a date or a question becomes a case,
  with the time left, the words it was read from, reminders and one-key decisions. The dates of
  the next days stand first.
- Unclear: what Letter does not understand, or whose sender is not confirmed, stays in sight
  until you decide. Unusual numbers, a new address or another bank account ending of a known
  service come here as well.
- Later: what you put away until a time or until somebody answers.
- Quiet mail, only with your consent: Q shows which mails of the last 90 days would have been
  quiet. An outage that does not end in time comes forward again.
- Cases and dates are found in mail of 39 European languages. Only in English, Russian,
  Ukrainian and Czech may ordinary mail leave Unclear by itself; in the other 35 it shares a
  few lines there.
- A small reader inside the program points at important mail that no word list knows. It works
  on the computer and only asks you to look.
- Alerts with reminders, quiet hours and digests. They survive a crash, a restart and a sleeping
  computer. An icon beside the clock watches mail without a window.
- A first look after the first mailbox: what may still need you among old mail, and "Start from
  today", which keeps the rest out of the count.
- A journal of a year, G then J: what you did, what Letter did and what programs did. Acts can
  be taken back for 30 days.
- Invitations are answered from their card: accept, maybe or decline. The card shows changes,
  cancellations and doubtful claims.
- Now warns when a mailbox is nearly full.
- `letter dry-run` tries the rules on your real mail, read-only, and writes a report.

Reading and finding:

- Several accounts, kept up to date with IMAP IDLE. Letter knows the servers of Gmail, iCloud,
  Outlook, Seznam, Email Profi and others, also behind company domains, and signs in with
  Microsoft and Google where a client ID is set.
- Folders with threads, or a messenger view with a chat for each person. Lists stay fast with
  half a million mails.
- HTML mail as its sender designed it, drawn without a browser. Pictures from the internet are
  blocked until you allow them.
- Full-text search with fields for people, accounts, case numbers, dates, files and folders. It
  forgives typing mistakes, says what it could not search, and goes on at the mail servers when
  you ask for it.
- One field for mail, files, people, places and commands, Ctrl+K, on any keyboard layout. F1
  shows the keys that work.
- A spam filter that learns on the computer.

Writing and tidying up:

- One way to write mail, replies, chats and forwarded mail, with Cc, Bcc, bold, lists, links,
  files and a signature for each address. Drafts are saved while you write.
- A letter waits 10 seconds after "Send", or as long as you choose, and can be taken back. Before
  that Letter names a missing file, an empty subject or a stranger among the recipients.
- Send later, with Ctrl+Shift+Enter or the clock beside "Send". If Letter was away for more than
  two hours after that time, it asks first.
- Saved replies with places to fill in. A letter with an open place does not go out.
- "Unsubscribe" beside newsletters of confirmed senders. Letter first shows what it will send,
  and keeps the newsletter quiet from then on.
- Many mails at once, with a plan that says how many, whose, and what is left out because it may
  still need you.
- Archive, delete, star and read marks work without a connection. Everything can be undone,
  permanent deletion for 10 seconds.

The rest:

- Accounts are imported from Thunderbird and Mailspring; passwords are typed in again.
- "Your data" in the settings: everything that is on no server goes into one file, without
  passwords, by hand or every day. An import first shows what would change.
- Go back to one of the daily copies of cases, decisions and drafts, and return from there.
- Modules that load without a restart, an AI assistant that is off by default, and a read-only MCP
  server, `letter mcp`, for the accounts you tick.
- Three themes and your own, list density, text size, and motion that can be switched off.
- The interface in English and Russian. Dates, numbers, plurals and sorting are ready for 39
  languages.
- Passwords stay in the keychain of the system. There is no telemetry.
- Damaged files are repaired from copies, and a mistake in `settings.toml` or `accounts.toml` is
  named with its line.
- Letter is free software under the GNU General Public License, version 3.
- Packages for Windows (x64), macOS (Apple silicon and Intel) and Linux (x64), and a demo with
  invented mail, `letter --demo`.

### Known limits

- On Windows and macOS only an automatic test has opened the demo. Nobody has worked with
  Letter on these systems yet.
- The rules were proven on invented mail. In the last blind proof 6 of 652 important mails went
  unnoticed, most often a personal message inside a newsletter. Begin with the dry run.
- Of about 60 mails a day, 7 to 18 lines stand in Unclear.
- Signing in to Outlook needs a client ID from Microsoft.
- There is no automatic update.

[Unreleased]: https://github.com/redstone-md/letter/compare/v0.0.6...HEAD
[0.0.6]: https://github.com/redstone-md/letter/compare/v0.0.5...v0.0.6
[0.0.5]: https://github.com/redstone-md/letter/compare/v0.0.4...v0.0.5
[0.0.4]: https://github.com/redstone-md/letter/compare/v0.0.3...v0.0.4
[0.0.3]: https://github.com/redstone-md/letter/compare/v0.0.2...v0.0.3
[0.0.2]: https://github.com/redstone-md/letter/compare/v0.0.1...v0.0.2
[0.0.1]: https://github.com/redstone-md/letter/releases/tag/v0.0.1
