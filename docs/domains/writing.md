# Writing and sending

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
  before, many visible recipients. A second "Send" goes past them,
  and "That is fine" settles one line. An address that no
  server takes, and a file that could not be read, have to be settled.
- **After sending.** The line says what becomes of the case, or of a mail in Unclear, and
  offers to bring the letter back if nobody answers. A question sets that by itself unless
  `writing.awaits-answers` is off. A case that asks for more than a mail, such as a form
  in a panel, stays open, also after a question, and nothing is put away beyond its due
  date. The wish is stored with the letter and carried out once a server took it, after a
  restart as well. When the end is taken back, the copy in Sent does not close the case
  again. When no copy came into Sent, Letter says that it cannot remind of an answer. A saved draft answers nothing, and a mail passed on to somebody else is no answer.
- **On its way.** Case, chat and Drafts say "leaving", "not sent" or "not confirmed". When
  the connection broke after the text went out, Letter looks for the mail in Sent. If it
  cannot tell, it asks before sending again, because the letter may arrive twice. If a letter
  cannot be saved, it stays open and Letter tries again. If it goes out while its draft is
  open in an editor, the draft stays and does not go out by itself. What was
  waiting when Letter closed is asked about at the next start.

## Drafts

`Drafts` saves every change in `work.db` and copies the text to the Drafts folder
of the server when the editor closes or after two minutes without a change.

- **One copy.** A new version goes up first, then the former one is removed by its
  number. That needs `UIDPLUS`; without it, drafts stay on this computer. On Gmail
  former versions go to the trash, because All Mail would keep them otherwise.
- **Only own versions.** Letter removes a message only from the Drafts folder, and only if it
  has the text or the Message-ID of the version that Letter put there.
- **Interruptions.** Each version has its own Message-ID, written down before the
  upload. After a broken connection the next round looks for it.
- **Large files.** Files go along up to 1 MB together. The others stay on this
  computer until the message is sent.
- **At the start.** Drafts folders are read before old mail. Until all of them are
  here the page says so instead of "nothing unfinished".
- **Other programs.** A version saved elsewhere is never overwritten: both stay in
  the list. Opening such a draft makes it one of Letter's, and the next upload
  replaces it, unless a part of it could not be taken over: an unread part, a
  recipient without an address, a sender that is none of the user's addresses.
- **Undo.** A draft that was sent or thrown away leaves the server after a minute
  and can be restored for a day.

## Saved replies

`ReplyBook` keeps texts with a name in `replies.toml`, which can be edited by hand.
A reply may have a language, a subject and files. Names are unique, whatever the case.

- **Blanks.** `{name}` becomes the name of the recipient. With several recipients, or
  when only the address is known, it stays. `{ask: which day?}` always stays until the
  user answers. Other text in braces is text.
- **In the window.** Ctrl+K in a letter lists the replies by name and puts one in at the
  cursor; a subject comes along only where there is none. The same sheet keeps the written or
  selected text, the menu of a sent mail keeps that mail. Settings changes and removes them.
- **Before sending.** `blanks_in` names what is still open in a text or subject. The
  editor does not send a letter with a blank, and Tab goes from one to the next.
- **Names of others.** A name comes from the mail of a stranger, so braces and
  invisible signs are taken out of it.

## Outbox

`PostRoom` sends mail in the background. A message is encoded once and written
to `work.db` through the port `OutboxLog` before its first byte goes out, so a
later attempt sends the same Message-ID.

- **Undo and later.** Both are one moment, `send_after`. Until then the message
  can be recalled. A draft has one entry, however often it is sent. A new text
  replaces the old one as long as the server cannot have it; after that `post`
  answers `AlreadyPosted`, so a changed text is never dropped quietly.
- **Send later.** `post_later` takes a `SendPlan`: one moment in UTC, and the time
  zone in which it was chosen, only for showing it. A restart, sleep and a journey
  change nothing about it. A time that clocks leave out in spring becomes the next
  one that exists; of a double hour in autumn the first counts. The message bears the
  date at which it goes out. `plan` gives it another moment, `release` sends it at
  once, `recall` takes it back. A letter that is out answers `TooLate`, one that may have
  arrived `MayHaveArrived`: only `plan_again`, after a word of the user, sends it twice. It leaves from this computer, so Letter has to run.
- **Choosing the time.** Ctrl+Shift+Enter or the clock beside "Send" asks when the letter
  goes out. "Drafts" shows the time of each waiting letter and changes it; there it can also
  go out now or become a draft again. A draft that is opened again waits for "Send" and
  proposes its former time. "Remind me if no answer" counts from the time of sending. A time
  chosen in another time zone is shown in both.
- **Too late.** Up to two hours after its time a planned message goes out by itself,
  after that it asks. Hours without a network count as well.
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

## People from vCard files

`WorkStore::import_people` reads the cards of a `.vcf` file, of versions 2.1 to 4.0 and in old
charsets.

- A card names its addresses and joins them into one person. A name that the user gave
  stays.
- Cards that share an address are one person and are taken over together.
- An address that stands on cards with different names, such as that of a family, joins
  nobody and is counted as shared.
- Addresses that somebody has taken apart stay apart.
- **Bounds.** 64 MB, 50,000 cards and 50 addresses of a card. The report says when a file was
  cut, and how many cards had no address.
