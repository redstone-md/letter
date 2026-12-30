# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]
### Added
- Letter is free software under the GNU General Public License, version 3.
- Sign-in with Microsoft for Outlook.com and Microsoft 365, and with Google for Gmail.
- Servers for Gmail, iCloud, Seznam, Email Profi and other services, also on company
  domains.
- Several IMAP and SMTP accounts, kept up to date with IMAP IDLE.
- Mail view with threads and a messenger view with chats.
- HTML messages as their senders designed them, with pictures from the internet
  blocked until allowed.
- Attachments: open, save, send, and drop files on a message.
- Full-text search in local mail.
- Search with fields for people, account, case number, type, place, state, content, dates
  and folder. It repairs typing mistakes, finds file names and says what it could not
  search. Mail is downloaded again once after the update.
- One field for everything, Ctrl+K: mail, files, people, places and commands while you
  type, on any keyboard layout. F1 shows the keys that work, C copies a code, an amount
  or a case number. A word typed outside a field changes no mail. A mail opened from the
  results keeps them: the arrows go through them and Esc leads back.
- Send later, with Ctrl+Shift+Enter or the clock beside "Send". "Drafts" shows when each
  letter goes out, and there you change the time or take the letter back. If Letter was
  away for more than two hours after that time, it asks first.
- Saved replies with places to fill in: Ctrl+K in a letter puts one in, Tab goes from one
  place to the next, and a letter with an open place does not go out.
- "Unsubscribe" beside newsletters of confirmed senders. Letter first shows what it will
  send, waits ten seconds for undo, and keeps the newsletter quiet from then on. If it still
  writes after ten days, Letter says so.
- Invitations are answered from their card: accept, maybe or decline, with the usual time for
  undo. The card shows changes, newer versions, cancellations and doubtful claims.
- A search goes on at the mail servers when the user asks for it, and says which accounts
  answered.
- An invitation that somebody less known sends again with another time says so first, and
  none of its answers stands out. A new answer withdraws one that still waits.
- Mail that providers send in bulk still opens a case when it names something of yours, such
  as your domain or your customer number.
- Mail kept with a case survives a new local copy and going back to an older one.
- Spam filter that learns on the computer.
- Import of all accounts from Thunderbird and Mailspring at once.
- A first look after the first start: how far each mailbox is, what may still need you
  among old mail, and "Start from today", which keeps the rest out of the count. The
  old mail stands there as a pile, and yellow sheets show where the finds lie, in
  proportion to the rest. Ctrl+K opens it again.
- Reads faults, debts, dates and denials in English, Russian, Ukrainian and Czech, and
  what neighbouring languages say in similar words.
- A second opinion for mail that no word list understands, in 39 languages. It works on
  the computer, is part of the program and only asks you to look.
- Notices with an unusual number, such as a backup of 0.1 GB after many of 212 GB, stand
  in Unclear, also when you made their text quiet. Two earlier values are enough when the
  new one is far from them.
- A mail address or bank account that a known service never named before keeps its mail
  in Unclear.
- Modules that load without a restart, and a built-in AI assistant.
- Read-only MCP server for other programs, `letter mcp`. You tick each account that
  programs may read; codes and security mail stay out, and a page shows what was read.
- Every undo says what it took back, also after a restart and for many mails at once. While
  thousands of mails come back Letter says so, and a second Ctrl+Z waits for them.
- When no program opens a file, Letter says so and offers to save it.
- The plan of an act names mail whose text was not read yet, and the quiet preview keeps
  a text that came once on a line of its own.
- The journal has a way back to Now, and a link there leads to it. User themes can set the
  colours of the "New message" button, notices and the bar of picked mail.
- Undo and redo while writing, word by word, and keys for lists and quotes.
- Messages can be read with the keyboard: Tab goes through the links, Space turns the
  page. The text view keeps headings and links. "Save as…" stores a message as a file.
- One-line message list with messages opening over it, or a split layout.
- Sidebar with every account under each folder, which folds into icons.
- Animated interface that can be switched off, and smooth wheel scrolling.
- Three themes and user themes, list density, text size, English and Russian.
- Everything needed for 39 interface languages: plurals, dates, numbers, lists and
  sorting as each of them writes them, 24-hour times, Greek letters in the bundled font,
  and English in place of a missing text. The language follows the system or a list in
  the settings, and changes without a restart.
- The prepared reminder of an unanswered mail is written in the language of that mail, in
  all 39 languages.
- Search ignores accents and capitals in Greek, Turkish, German and all other alphabets.
  The local copy of the mail is read from the servers once more for that.
- Now, Unclear and Later: the cases that need you with the time left, mail that is not
  clear, and what you put away, each with its reasons, one-key decisions and undo.
- Quiet mail. Q shows which mails of the last 90 days would have been quiet and which
  stay visible, and why, before you agree. An outage that does not end in time comes
  forward out of the quiet. How much mail is meant shows at once, however large the
  mailbox. Reports of passed builds and receipts of paid bills can be quiet. "Repeated
  mail" lists notices and newsletters by group, with your decision about each, and takes
  an agreement back.
- A shelf below Now: every mail since yesterday evening is one sheet, high when it needs
  you. Its numbers add up, a click opens the mail, and it folds into one line.
- A card beside a case with its date, the words it was read from, its reminders and its
  actions.
- Drafts are saved while you write, also answers below a mail, and stand together under
  Drafts with those of other programs, which show whom they are for. Servers that can
  replace drafts keep a copy. Closing Letter with an unfinished letter asks first.
- A letter waits 10 seconds after "Send", or as long as you choose, and can be taken back.
  One that did not go out stays in sight with the words of the server and a way on.
- Archive, delete, star and read marks work without a connection and are brought to the
  server later. Undo takes them back there too.
- A plan before an act changes many mails: how many, whose, in which mailboxes, and what
  is left out because it may still need you. Mail that got such a reason while the plan
  was open stays too. A line shows how far the servers are and why they wait, with Pause
  and Undo.
- A journal of a year, G then J: what you did, what Letter did with your mail and what
  programs did, each with its mails and its result. You can take acts back for 30 days,
  and the mail that came is counted against the places where it went. Letters you sent
  stand there as well, and newsletters have their names.
- Alerts for cases that need you, with reminders, quiet hours, digests and one repetition;
  they survive a crash, a restart and a sleeping computer.
- An icon beside the clock, start with the computer, and mail watched without a window.
- "After sending" above a reply: close the case, wait for the answer or keep it. An
  answered case that stays open says when you answered.
- An order of your own for the mailboxes. Their stamps show a second letter where the
  first is the same.
- Letter repairs damaged files while it runs, goes on with the last good copy of
  `settings.toml` and `accounts.toml` when a file has a mistake, and says so when the
  disk is full.
- The status line says how much old mail is still on its way.
- `letter dry-run` tries the rules on your real mail, read-only, and writes a report. It says
  what it is doing, and Ctrl+C finishes the report within about a minute. A mailbox that
  lacks only mails nobody can read is "read, except 2 damaged mails".
- Now begins with the dates of the next days. Repeated alerts and cases whose time is long
  over are one line each.
- A chat marks only mail as read that stood on the screen.
- Certificate authorities of the system are trusted, for mail servers of companies.
- Letters name no computer, neither to the server nor in the Message-ID.
- A program for Windows that needs no installation: `letter.exe`, and `letter-cli.exe`, which
  shows the progress of a dry run in PowerShell and hears Ctrl+C.
- Unclear lists what a sender you know dates or may cost you first, then unusual numbers and
  new addresses, then what the second opinion noticed, then the rest. What a sender repeats
  is one line. A digest names the first three lines of Unclear.
- Dates and first texts of confirmed senders stand above urgent words of senders that nobody
  confirmed. A first text of a known service is shown once, and leaked keys and passwords are recognised.
- Archives, spam and trash are found under their Czech, Slovak, Ukrainian and German names,
  and Gmail archives into All Mail without a label. Nothing is ever taken out of All Mail
  but into spam or the trash.
- A server that allows one connection is read over that one. A mailbox counts as read when
  its mail is here, not when its list is.
- The first reading writes half as much to the disk: a judgement that says the same again is
  not stored again, and old mail is stored in larger groups.
- Page Down and Page Up move every page, chats too. A page opens at its top and keeps its
  place while a mail is open.
- Mail is read in 39 European languages. In all of them cases and dates are found. Only in
  English, Russian, Ukrainian and Czech may ordinary mail leave Unclear; in the other 35 it
  stays there, because their word lists miss important mail in unusual words, unless a known
  sender writes the same again and again and it never mattered. In the last blind proof 6 of
  652 important mails were lost when nobody decided, 8 before. The one that was new among
  them, a payout to another account, is noticed since.
- A month is read in the language of the mail: Czech "do 23. prosince" is December, also in
  a mail of one line. Where two languages disagree, the earlier date counts as uncertain.
- A newsletter that says "calls went down" starts no outage, and the case of a trouble
  without its end counts from the mail that told of it and not from today.
- A mailbox believes its own mail about which server checks senders, not a neighbour on the
  same host.
- The Messenger shows all chats again after a search.
- Another account, card or IBAN ending than a sender wrote before stands in Unclear, however
  alike the numbers are, in all 39 languages. Numbers of invoices, orders, parcels and
  tickets may change.
- "412 old files were deleted" is no loss any more, a delivery to expect is no request, and
  the code of a parcel locker no longer rings like one for signing in.
- When a person you know writes something that only the second opinion finds important, and
  it is very sure, you hear of it within ten minutes, at most twice a day. The settings of
  the alerts can leave such guesses to the digest.
- "How Letter decides", in the settings and behind a button of the sheet that W opens.
- "About Letter" in the settings shows the licences of the font, the icons, the second opinion
  and all libraries, the Rust standard library and mingw-w64. The package for Windows has them in the folder `licences`.
- A train at 05:52 instead of 08:52, a freezer that thaws and "2100 GB" count as unusual
  numbers.
- News for you in the usual frame of a newsletter reaches Unclear sooner.
- "Stay visible" covers what a sender had written when you decided. What he never wrote before
  comes back to Unclear.
- A newsletter that tells you something about yourself, such as the end of your garden plot,
  stands in Unclear also when its words are friendly.
- In the 35 languages with short word lists, mail of known senders in which nothing stands out
  shares one line a day in Unclear.
- "Need a replacement by Monday" below "I cannot come" is a request with a date. So is the
  Russian "you have to" with any verb.
- The mail of an earlier version is read again after the update instead of stopping the
  judgement of new mail from the same senders.
- "Pulse : 72", a value below its name and "120/80" count as numbers. A number outside its
  usual range is shown again even after "Stay visible".
- What the small reader notices has a line of its own, is not hidden by the general "quiet
  newsletters", and one press no longer settles different mails that were noticed.
- The search says in which folders mail has no text yet, instead of a misleading date.
- Hundreds after nothing but zeros count as an unusual number from the second mail on.
- The notice that a fault is over is ordinary mail and no longer asks for a decision.
- "You need not be home on 5 January" is no date to keep, in all languages. A legal footer
  neither raises an alert, asks for anything, nor hides a loss beside it. "Open from 7 to 9."
  is no date either.
- Demo with sample mail, `letter --demo`.
- The mail list shows all mail of a mailbox, also half a million messages, with months
  and years beside it. Quiet mail of a day folds into one line, and chips narrow the
  list to unread mail, files, people, notices, newsletters or money.
- One way to write everywhere: new mail, replies, chats and forwarded mail (F) have the
  same sender with a reason, Cc, Bcc, bold, links, files and "After sending". Shift+R
  answers all, each address can have its own signature, and people can be renamed or
  joined. Before sending, Letter names a missing file, an empty subject or a stranger
  among the recipients. Cases and chats say whether your answer is leaving or not sent.
- Many mails at once: tick them with X, Shift, Ctrl or the mouse, all of a list or of a
  sender, then archive, mark, move or delete, or decide about them in one step.
  More than 50, or any out of sight, ask first.
- Spam of all mailboxes is one list that says who set it aside. Mail in the trash can be
  deleted for ever, and taken back for 10 seconds.
- "Your data" in the settings: everything that is on no server goes into one file, without
  passwords. An import first shows what would change; queued letters arrive as drafts. A
  folder of your choice gets such a file every day, and Now says when that fails.
- Go back to one of the daily copies of cases, decisions and drafts, and return from there.
- Updates, once a release has an address: Letter asks for a newer version only when you
  allow it, says whom, and believes only signed releases. You install the file yourself.
- Now warns when a mailbox is nearly full, and Accounts says how full from 90 percent on.
- The first hour is calmer. Old mail is judged again when the history of its senders is known,
  so less of it stays in Unclear. One alert tells of it at the end, and only a case that
  ends within hours rings before. Many reminders of one moment are one.
- Reasons name a request as a request, and leave out the imprint of a mail and subjects that a
  sender repeats. What a newsletter tells everybody opens no case. A reply that names no mail
  joins the open case of its title.
- The numbers of the first look, its badge and Unclear agree. Errors while a mailbox is added
  are in your language and open the server fields. Ctrl+Q quits.
- Letter needs less memory at rest: word lists and search patterns are given back.
- Prepared, and not in the window yet: people from vCard files, the text of PDF files for
  search, and saved searches.
