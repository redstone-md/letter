# Attention

Letter works with **cases**, not with unread mail. A case exists because somebody waits for
you, and it ends when it is settled, not when its mail is opened, read or archived. The rules
are in `letter-attention`, what you decided and what they need to remember in `letter-work`.

How numbers, new addresses, the second opinion and the partial word lists work, how well they
do and what they miss stands in [What needs you](../attention.md).

Two sentences decide everything else: raising a mail needs one reason, and mail that Letter
does not understand stays in sight.

## Places

Every received message stands in exactly one place. A place is a mark in the store of Letter;
the message stays in its folder on the server
([why](../adr/0005-placement-is-local.md)).

| Place | Meaning | Leaves when |
|---|---|---|
| **Needs me** | An open case | You press Done or Later, answer, or the other side closes it |
| **Unclear** | Letter cannot prove that it is harmless, did not read all of it, or cannot confirm its sender | You decide, or read it on another device before it was deleted there. Never by age |
| **Later** | Put away until a moment or an answer | One of the two comes |
| **Quiet** | A text or a newsletter that you agreed to silence in its preview | A mail differs from what you agreed to, an outage lasts too long, or you take the agreement back |
| Other mail | Ordinary mail without a demand, found in Mail only | |
| **Spam** | The spam folder of the server, and what Letter set aside here | You decide |

Mail becomes quiet only by your approval. The preview (Q) lists the mails of the last 90 days
that would have been quiet and those that stay visible. A text that came once stands on a line
of its own and is not ticked. Sentences that every such mail must hold are shown with `#` where
numbers, names and dates may differ.

## Order of decision

The first step that has an answer wins.

1. A message is stored as Unclear before anything looks at it.
2. What you decided about exactly this message.
3. An open or earlier case that it belongs to: same thread, same case number with the same
   organisation, same invitation, or the same message in another mailbox.
4. Plain spam: a sender you do not know, and [signs that only spam has together](spam.md). What such mail
   threatens or asks is part of the bait, so it opens no case and rings never.
5. The raise rules below. A rule that is sure opens a case; one that is not leaves the message
   in Unclear.
6. What you decided about this text or its sender.
7. Spam: the server says so, or the words of earlier spam and a sign of who sent it or how it is
   built; the sender is new, no rule fired, and it is not confirmed personal mail with a question.
8. Ordinary mail unless a guess speaks against it: a number or an address unlike all earlier
   ones of this sender, or a sentence that the small reader takes for important. Such mail is
   Unclear and never a case. Without a guess: everything was read, in a language that Letter knows, and it is an answer
   without a question, mail of a person you write to, a newsletter that asks for nothing, or a
   confirmed notice of a known organisation that never writes about servers or domains.
   A text that it sends for the first time stays in Unclear unless it is a mere receipt.
9. Everything else is Unclear.

At the first reading mail is judged while the history is still short. When a mailbox is read,
Letter judges once more what is unclear and what a better history can change. A case that is opened
again then keeps its number, because its row may be on the screen.

The result depends only on the message, your decisions, the version of the rules and the
history as it was when the message arrived. So Letter can judge old mail again after an
update, 90 days back.

## Raise rules

| Rule | Speaks when | Opens a case when |
|---|---|---|
| My thread | an answer to your mail asks something, or is the answer you waited for | the sender is not contradicted |
| Loss | the mail names a consequence: locked, closed, expired, overdue, abuse, a fault | the sender is confirmed and known |
| Date and request | a date stands beside a demand | the same |
| Known person | somebody you wrote to asks a question | the sender is confirmed |
| New text | an organisation that writes about servers or domains sends a text you have not decided about, each time it comes | never, it is Unclear |
| My mail failed | a mail of yours came back | it names a mail you sent |
| Always bring forward | you chose that for this text | the sender is confirmed |
| Invitation | a calendar invitation to one of your addresses | the sender is confirmed and known |
| Not read here | a demand stands in a quoted or forwarded part, in a file Letter did not read, or the mail is encrypted | never, it is Unclear |

- Words and dates are read in [39 languages](../languages.md). `words/<code>/` in
  `letter-attention` holds them. Only in English, Russian, Ukrainian and Czech may the words
  alone say that a mail is ordinary; elsewhere it takes the
  [routine of its sender](../attention.md#languages-with-a-partial-word-list). Mail in any
  other language is Unclear and never becomes ordinary because it came often.
- Capitals, red banners and "importance" headers have no weight.
- A newsletter with urgent words opens no case by them alone. It stands in Unclear on one line
  with others like it.
- What a newsletter tells everybody is no loss of yours: a court case that does not speak to
  you, or a "final reminder" in the subject without a date in the mail. It stays in Unclear. This
  holds for the four languages that Letter reads in full.
- A provider that keeps an account of yours is heard also when it writes to all: a deadline or a
  legal claim about your own domain, address or customer number opens a case.
- The imprint at the foot of a mail gives no reason, and neither does a subject that its
  sender repeats. After "©" and a year, words about rights and courts are left out up to the end
  of that line, if there is text above it. A lock, a debt or a date counts wherever it stands.
- Nor does it start a trouble whose end Letter waits for, unless it names something of yours or
  its sender reports ends of such troubles, as a monitor does.
- A loss without a date presses like the end of this day and says "no date": "today" would be a
  date that nobody set. The case of a trouble that did not end in time counts from the mail that reported it, not from the day it was opened.
- Unclear lists first what a confirmed sender, or one that matters to you, writes of a date
  ahead or a loss. Then come unusual numbers and new addresses in the mail of these senders,
  and what the small reader noticed there. After them stand dates of other senders, first texts
  of confirmed ones, losses and guesses in mail of others, and the rest. A folded line stands
  where its best mail would stand.
- A notice that its sender repeats three times within two weeks is one line, unless a mail of
  it names a loss, a date with a demand, an unusual number or a new address.
- A build that passed and a bill that is paid ask for nothing, so their texts can be quiet. A
  failed one of either stays visible.
- Mail whose text is still on its way waits in Unclear apart from the rest, and no question is
  asked about it before the text is here.
- Every reason is a sentence of the mail or a fact that can be counted. **W** shows all of them.

## Who sent it

The results of a sender check count only when the server of your own mailbox wrote them.
Letter knows how Gmail signs them and learns the names of other servers from the mail it reads.
A mailbox on the same host and port lends its names to a new one. A mailbox whose own mail
names a checking server believes that mail and no neighbour.

| | Means |
|---|---|
| Confirmed | DKIM or SPF passed for the domain that you see in From. A bare `dmarc=pass` is not enough. When a server name stands above several result headers, a pass in a lower one counts only if the upper ones do not speak of it |
| Not confirmed | There is no result. It never says "failed" |
| Contradicted | There is more than one sender, or the results disagree with it |

An organisation is **known** when you wrote to it, or when three confirmed mails came over at
least 14 days. While less than 90 days of a mailbox were read, one confirmed mail is enough.
A person is known when you wrote to that address. A first mail from a sender is not compared with
earlier ones, because there are none.

A countdown needs both, a confirmed sender and a known one. In other mail the date stands as
text until you click it. Links and files of such mail do not open at once: a card shows the real
address first.

If a server checks nobody, the route of earlier mail has to do, or
[Letter checks signatures itself](mail.md#signatures).

## Dates

- "Within 24 hours" counts from the arrival, or from the date in the mail when that is earlier
  by at most three days. "By 15 January" ends with that day, "expires on 15 January" with its
  beginning.
- With two readings, such as 03/04, the earlier one counts. The sentence always stands beside
  the date, and a click on the date corrects it.
- How long something took is no date: "failed in 3 minutes". Neither is today in "issued today and
  valid until 1 March".
- The day on which new terms take effect is no date to do anything by, unless the mail speaks of a
  loss, of money, or asks for more than a look at them ("sign", "move your files"). Days that a mail grants ("you have at least 30 days") count from its
  arrival, and not the day on which the sender changes something. The notice of an ordinary new
  sign-in sets no date with "if this was not you, reset your password immediately", unless it speaks of
  more: an unknown device, money, a changed address. These three rules read English only; other
  languages keep the case.
- "If you did not create this password, revoke it immediately" is as urgent as any "immediately", but
  names no moment: nobody knows yet whether it was you.
- A date is never made up. A loss without one says "no date" and stands with the cases of today.
- The row of a case offers **Reply** only where the other side is known to read answers: a person, or
  a mail or an organisation that says so. Otherwise it opens the mail, where the reply stands too.
- When newer rules judge the mail of a case again and read no date in it any more, a date that came
  from this very mail goes. One that you set or that another mail named stays. The same holds for
  the consequence.
- A case that only older rules opened goes once, when its mail is judged with newer ones: the mail
  names no loss and no date any more, has the signs of spam, or reports the failure of another open case again. It goes only
  if it holds this one mail, was read whole, stands on Now, and you never touched it: no decision,
  name, date, reply or time in Later. That its sender is not known any more is no reason. The mail
  then stands where a new one would.
- That the middle of a long mail was not read stands in its case until the mail is read whole. The
  row leaves it out where it quotes a loss or a request with a date.
- After its date a case stays and says how long ago that was.

### Notices of a code forge

A notice about a talk is known by the copy that names its reason (`author@noreply.<forge>`). Code in it
(closed fences, back quotes, `<code>`) gives no loss, date or request. A sentence there may be a pasted
notice: with a day it counts when a person wrote the comment, otherwise it keeps the mail in sight. When a program wrote the comment (its
name ends with `[bot]`), the losses in its text only keep the mail in sight, and its dates do not
count. A sentence that calls something yours and says that it ends on a day of the calendar counts all the
same: "Your access token expires on 30 December". "Tokens expire in 15 minutes", "your pull request will
be closed" and words in quotes are talk. A failed run or deployment that it reports is a loss as ever. Notices about runs
(`ci_activity`) and about weak spots (`security_alert`) are read like any other mail.

## Cases

- **Done** closes at once. The mail does not move.
- **Answering** closes a case only if a mail can settle it. A loss, a date, a case number or
  "please use our form" needs more; the line above the reply says what will happen and can be
  changed.
- **The other side** closes a case when a confirmed mail of the same party says as a fact that
  it is over, and nothing else. "Will be closed if" and "closed: no answer received" close
  nothing. A case closed this way stays on Now, dimmed, until midnight.
- **A new mail** in the thread or with the number brings a finished or put-away case back.
- **A reply without a thread**, "Re: Checkout is down" from the person of the open case with
  this title, joins that case. Some programs do not name the mail they answer.
- **The same failure again** joins the oldest open case of its sender in the same account about the
  same work. A title such as "[mira/shop] Run failed: CI - main (abc1234)" names the work, without the
  commit. Any other title ("Backup failed") is compared together with the text, without links,
  commits, "#772", times, days and how long it took: "db-1" and "db-2" are two. The sender must be
  confirmed, and the mail may say nothing but the failure: no other loss, date, request, number of a
  case or thing of yours. Such a case rings at the first failure of each day. That the work succeeded
  in between is not seen.
- **The next reminder** joins the open case about exactly the same things: the domains, projects and
  invoice numbers that the newest text names, without those of the sender. One thing more or less is
  another case, and so are another trouble (it expires, a payment, a lock with other words in its
  title) and another product (a certificate, hosting, a mailbox, a server, a transfer, a backup, or the words right
  before the domain: "the mail plan for"). A mail with a nearer date than the one you set yourself, or
  after that one has passed, opens a case of its own. The sender must
  be confirmed, the text read whole, and the mail may speak of no abuse, court or failure. Each reminder
  rings. The case takes the title of the newest one, unless you named it, and the nearest date that
  lay ahead when the newest one came, in whatever order they are read. A plain word as the name of a
  project is only recognised in quotation marks or in "project birch is, will, has, was"; without a
  name each reminder keeps its own case.
- **Later** ends at its moment, or when they answer. Automatic receipts and absence notes end
  no wait.
- The first mail of a case with a ticket number, a thread or both is joined by later ones, also
  from another of your mailboxes.

A letter that waits for an answer has an end chosen while it is written. If the letter
leaves after that end, because it was planned or there was no network,
`wait_after_sending` counts the working days again from the moment it left.

## Decisions and their reach

The bar at the bottom names the reach of each decision and takes it back.

| Decision | Reaches |
|---|---|
| Done, Later | this case or mail |
| Needs me | this mail; "always" adds mail with the same text |
| Stay visible | mail with the same text; for a confirmed person, the address |
| Spam | a new sender: the address, or the domain of bulk mail. Anybody who wrote normal mail before, or whose answers go elsewhere: this text only |
| Not a case | mail with the same text opens no case |

"The same text" means equal after numbers, dates and names were masked. A text that only
resembles a decided one is Unclear again. The journal of decisions is append-only; undo marks a
line and judges the mail again.

A plan for many mails is made again when you say yes. A mail that got a reason to stay in the
meantime stays, and Letter says how many did.

An agreement about a repeated text can be tried for seven days. Letter can ask then because it
kept the texts. A newsletter gets no such trial: no issue has the text of the one before, so there
would be nothing to compare. It is one decision for each sender, and one key under "Repeated mail"
ends it.

## Alerts

| When | What |
|---|---|
| At once | A case with a loss, or a date within the day; your mail came back; a one-time code |
| Within 10 minutes, together | An answer you waited for, mail you always bring forward, a new text of a provider, urgent mail that is not confirmed but comes by a known way |
| Within 10 minutes, at most twice a day | A guess: the small reader is very sure (weight 2.0) about the mail of a person you wrote to |
| In the digest | Everything else in Needs me and Unclear. It names the first three lines of Unclear, unless names are hidden |

- An alert at once that nobody opened is repeated one time, after ten minutes. More than five
  within an hour are told together.
- While old mail is read for the first time, only a case that ends within six hours rings.
  One alert tells of the others when the reading is over.
- More than three reminders of one moment are one. A loss without a date that is older than a
  day gets none: it stands on Now.
- A case is reminded of at half and at 85 % of the time left, a loss without a date after four
  hours, an invitation 15 minutes before it begins. A reminder that would
  fall into the quiet hours comes before or after them, as long as that is in time.
- In the quiet hours only a case that ends by the next morning rings, and a loss without a date
  from an organisation that may wake you.
- Mail that is not confirmed raises at most five alerts a day for one organisation, so a flood
  of forgeries does not ring all day. A different mail has its own alert, so a forgery does not
  use up that of the real one.
- A mailbox that is not read is told after 15 minutes, a refused password at once.
- What came while Letter was closed or the computer slept is told at the start, together and
  with its age.
- An alert goes from the screen when its mail was read after it was shown, here or in another
  program, and it is not repeated then. The case stays open and keeps its reminders. Mail that
  a filter of the server had marked as read before the alert keeps its alert.
- An alert about one case has "Done" and "In 1 hour" while content is shown, else only
  "In 1 hour": nobody can settle a case that has no name.

Times are in [`settings.toml`](../configuration.md#settingstoml).

## Codes and confirmation links

A one-time code lies ready as a button: in the alert, in the row of the list, above the text
of the opened mail, on C, and as "Copy the last code" (Shift+C, or in the command field).

- **Which ones.** The mail has to name the number as a code, or say beside it what to do with
  it ("Enter this code to sign in"), in any of the [39 languages](../languages.md). A number without
  any name counts when the mail asks to type it to sign in, to confirm or to reset something of an
  account ("Type 7306 in the app"), and speaks of no order, meeting, locker or amount beside it. It
  is none when the same number stands elsewhere in the mail as that of an order, a request or a user,
  when the sentence or the next one speaks of your password as well, or when it waits for a weekday.
  Eight digits or more without a name count only for a new password or when they end within the hour,
  because users and devices have such numbers. A PIN or a TAN
  counts only where the mail speaks of signing in. Forms such as `482 913`, `4 8 2 9 1 3`,
  `G-482913`, `123-456` and `ABCD-EFGH` count. Numbers of orders, invoices, telephones,
  postcodes, vouchers, parcels and years do not, in the same languages, and a mail with two
  different codes offers none: a wrong code is worse than none. A number that is only mentioned
  ("The code for card 4829 was sent") is no code either: when other words stand between, it needs
  an "is", a colon or a line of its own.
- **What is doubted.** Codes that are good for days are no codes to sign in with: those of a stay, a
  meeting, a licence, a document, a survey, a locker or a gift card, unless the mail says that the
  code ends within the hour. The code of a stay, a meeting, an exam or a class stays doubted even
  then, but not that of an account whose sender is only called so ("sign in to Webex Meetings"), nor
  a "verification code" when only the words behind it name a class ("Enter it to sign in to your
  class"). A
  paragraph below the code of an account that speaks of a discount is an advertisement, unless it
  names a till or says that the code brings the discount ("Show it and save"). A paragraph about a
  stay counts ("We look forward to welcoming you to our hotel"). Neither is a code
  that the mail only tells about: somebody used it, it has expired, it stands in a quotation, or you
  are asked to call and name it. An "access code" needs another word about signing in, because doors
  have one as well.
- **What is copied.** Digits alone, without spaces, hyphens and a single letter or a label (`FB`,
  `PIN`, `TAN`, `OTP`, `ID`, `No`, `Code`) in front, because fields often take only so many signs.
  Codes with letters are copied as they are written, `KX-90417` included.
- **How long.** Until the time that the mail names as the end of the code ("valid for", "expires
  in"), the shortest one if there are several, else for 15 minutes; never more than a day. After that there is no button, and the alert goes. C still copies the code of the mail
  you look at, and says that its time may be over.
- **From whom.** Only from a proven sender, and never in Spam. A code of somebody else may open
  your account to them. The alert and the opened mail name the domain of the sender, because the
  name beside it is whatever the sender likes.
- **Hidden content.** Alerts also stand on locked screens. With `notifications.hide-content`,
  which is the default, the alert says "One-time code" and its button "Copy code", without
  the digits. One press does the same, so nothing is lost but the sight of the code.
- **Clipboard.** Letter asks the system to keep the code out of the history of the clipboard
  and out of the cloud, and takes it away after three minutes if it is still there. Some Wayland
  desktops, such as GNOME, let only the window in front change the clipboard. There the
  history cannot be told, and the code goes when you come back to Letter; the notice says so.

"Confirm email" is offered when all of this is certain: the sender is proven and not at a public
provider, the mail is no newsletter and not in Spam, the words of the one link say in one of the 39 languages
that it confirms an e-mail address, the subject speaks of no delivery, order or payment, nothing threatens a loss
("Your mailbox will be closed", "Unusual activity"), and the link leads over HTTPS
to the domain of the sender and names no other one to go on to. The button shows the registered
domain, never the part in front that its owner can choose. A proven sender may still be a stranger
with a domain of his own, so for one who writes for the first time the button stands only in the
opened mail. Letter never opens such a
link by itself. Many shops send their links through a counting service; those have no button.

### What the systems can do

| | Windows | macOS | Linux |
|---|---|---|---|
| Copy, Done, In 1 hour | yes | yes | where the desktop shows buttons |
| Sound | yes | no | where the desktop plays one |
| Goes when it is settled | yes | yes | yes |
| Focus, do not disturb | codes wait in the notification centre; cases are reminders and stay | by the system | codes obey it, cases are critical and stay |
| Name and picture | from the registry and `letter.png` in the data folder, for a portable Letter too | of the app | of the installed package |

Windows 11 has a copy button of its own for codes that it recognises in a notification.
Microsoft publishes no rule for the text, so Letter writes "One-time code: 482913" when content is
shown, with the digits in one piece. Its own button does not depend on that.

## Safety nets

- **Balance.** Every hour the number of received messages is compared with the sum of the
  places, and cases with their messages. What does not fit is repaired, or Now says how many
  messages have no place.
- **Mailboxes.** "Nothing needs you" is said only when every mailbox was read. Otherwise the
  sentence names those that were not.
- **Kept copies.** The source of each message in Needs me, Unclear and Later is held in
  `work.sqlite3`, whatever the server does with it, and released 30 days after it was settled.
  Of messages above 25 MB the first megabyte is kept.
- **Spam folders** are read as well. A demand in one is placed like any other, with the note
  that it was found in spam.
- **Read, not answered.** Yesterday's mail of people you know that was read and not answered
  stands on Now for one day. A person is named once, with the number of their mails; a mail that
  belongs to an open case stands with the case.

## What can still be missed

- A demand that stands only in a picture or a file, from a sender you do not know. The text of
  PDF files reaches the rules as `file_texts`; no rule reads it yet.
- Honest mail of a stranger that has the signs of spam. It stands under Spam and rings not.
- Unconfirmed mail of an unknown person in the spam folder of the server.
- A code to sign in at a hotel, a pharmacy or a laboratory whose mail does not say that the code
  ends in minutes: it looks like the code of a stay or a prescription.
- The other way round, a "confirmation", "security" or "activation code" of something that the word
  lists do not name, such as a school trip, may still be offered as a code to sign in with.
- A bare number that a mail asks to type and that reads like a year ("Type 1927 in the app"), an
  example ("123456") or an amount ("5000").
- The other way round, a number that you type after signing in, in a wording that the lists do not
  have: a poll, a team, a serial number of six digits.
- The other way round, a mail of a school that asks to sign in and to type the code of a class,
  without a word such as "class", may be offered as a code.
- A one-time code in a wording that the word lists do not have. They were written for 39 languages, but
  no native speaker has read most of them.
- A loss without a date at night, from an organisation that may not wake you: it rings in the
  morning.
- Everything while the computer is off or Letter does not run. The next start tells it.

## Limits of this version

- Your servers and domains cannot be entered yet. The rules already know what to do with their
  names, but only the demo has some.
- Domains that belong to one organisation cannot be joined yet, and organisations cannot be
  marked as important. Letter finds out by itself which ones write about servers and domains.

## Trying the rules

`letter dry-run` runs them over your real mail and writes a report, without changing anything:
[a guide](../getting-started.md#dry-run). `measure_corpus` does it with
[collections of invented mail](../getting-started.md#checks).
