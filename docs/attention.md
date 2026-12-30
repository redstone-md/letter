# What needs you

Letter puts every incoming mail in one place: **Needs me**, **Unclear**,
**other mail**, **Quiet** or **Spam**. This page says how it decides, what the
second opinion is, and what Letter can miss. The rules are in `letter-attention`,
which knows neither the screen nor the network. Русская версия:
[attention.ru.md](attention.ru.md).

## The order

1. **Word lists and facts.** Lists in several languages find losses, dates,
   demands and questions. Facts need no words: an answer to your mail, a bounce,
   your own servers, whether the sender is confirmed.
2. **Habit.** A sender who always writes the same is known by it. What breaks the
   habit is news, and what repeats it is not.
3. **Unusual numbers and new addresses.** See below.
4. **Your decisions** about a text, a sender or a newsletter.
5. **The second opinion**, for mail that all of this would put into other mail.

Only the first two may open a case. Numbers, addresses and the second opinion can bring a
mail to Unclear and into the next digest. They never touch Needs me, Quiet, Spam or a
case.

In 35 languages the lists are too short to clear a mail, see
[below](#languages-with-a-partial-word-list).

There is one exception. When a person you have written to sends a mail in which only the second
opinion sees something, and it is very sure (weight 2.0 or more), the mail does not wait
for the digest: within ten minutes you see its sentence. It is still a guess, so this
happens at most twice a day, never for mail to many, and not on a day that already
had five notices.

A notice that a fault is over, from a monitor you know and in one of the four languages with
a full pack, is other mail and no news to decide on. A loss, a date or a request beside it
still counts.

"If this mail is not for you, delete it" asks nothing of you, in all languages. "Open from
7 to 9." is an opening hour and not the ninth of the month.

## Unusual numbers

"Stored: 0.1 GB" after two hundred nights of 212 GB says "OK" like the others.
Letter keeps the numbers of confirmed mail with a digest of the words beside each,
and compares a new one with the last 60 mails of the same sender that had any.
It is unusual when at least 5 values are known for its place and it is

- more than 4 times above or below all of them, or
- a leap: 3 times as far away as they ever differed, and at least a quarter of
  the value it leaves, or
- zero or below zero for the first time.

Values below zero, such as a freezer, are only compared by the leap. A time is
unusual when at least 5 earlier ones stood close together and it is more than an hour and
3 times their difference away: the train that leaves at 05:52 instead of 08:52.
Four digits between 1900 and 2100 are a year, unless a unit or a sign of money stands
beside them or they stand alone behind a colon, and never in the line of a copyright.

A monthly report has fewer values for a long time. Two to four are enough when the
greatest is at most twice the least: then a value is unusual that is more than 8 times
above them, or less than an eighth of at least 10.

After nothing but 0 and 1, a hundred or more is unusual from the second mail on: "Receipts
cancelled: 0", and then 214. A counter that begins comes to a dozen and says nothing.

From 12 values on, the smallest and the largest do not count, so one bad night
does not hide the next. Dates, addresses, years and references are no
values, and offers are not compared, since prices differ each time. The row says "unusual number" with the words
around it. "Stay visible" for the sender or the text does not hide such a mail,
because you said it about the usual ones. Neither does a text you made quiet; only a
quiet newsletter stays quiet, because its numbers are its content.

## Account numbers

"Paid to: account ending 0913" after "ending 5520" says that the money goes elsewhere. So the number of
an account, a card or an IBAN is compared for being the same, not by size: 4913 and 5521 count as much
as 0913.

- **What shows it.** A word beside the number in any of the 39 languages ("ending", "končící",
  "Konto Nr."), signs that hide the rest ("•••• 5520", "SK•• 5520"), or a line above it that ends with
  "Account number". The words stand in
  [`accounts.toml`](../crates/letter-attention/words/accounts.toml).
- **What it is compared with.** The accounts that this sender wrote beside the same word in his last 60
  mails with numbers or, if there are none, all he wrote. One earlier mail is enough.
- **What does not count.** The number of an invoice, an order, a parcel or a ticket, amounts and years.
  A sender who names another card in more than one of five mails, such as a terminal, shows nothing
  after five different ones.
- **Words with two meanings.** "Счёт", "račun" and "számla" are accounts and invoices. A plain number after
  them counts only where it was the same in at least five mails, as does a number further away from
  the word: "Account: Lipa, 5520".

Such a mail goes to Unclear and into the next digest, also after "Stay visible" for its sender.

## New addresses

"Good news, your mail now goes to two places." The words are friendly, and the
address is a stranger's. When a service you know names a mail address or a bank account
that is neither its own nor yours, and never did so before, the mail stands in Unclear
with "address or account new from them". After five different ones it no longer counts:
the form of a web page names somebody else each time. People and offers are not asked,
and a bank account must have the right check digits (IBAN). "Stay visible" and an
approved quiet text do not hide such a mail.

## The second opinion

No list has every way to say that the cellar is full of water. The second opinion
is a small table of numbers for 168,519 pieces of words in 39 languages, made so
that words with a similar meaning have similar numbers. A very small net adds them
up: first for each sentence, to see how much of it matters, then for the mail.

- It is part of the program: 2.4 MB, nothing is loaded, sent or learnt from your
  mail.
- It reads the subject and the new text, the first 45 and the last 15 sentences.
  Quotes and signatures do not count.
- A sentence that stood in two earlier mails of the same sender counts less.
  So the notice of a law firm under each mail is soon only a footer.
- One strong sentence is enough, however many kind ones stand around it.
- Mail to many needs a stronger sign, and a notice in which only names and values
  are new a much stronger one. A sender whose every notice is a new text shows no
  such habit. People and notices that break with the habit need less.
- "Stay visible" for an address does not switch it off, "Stay visible" for this
  text does. A newsletter you want to see is read again once it says what it did not
  say when you decided. Offers are not.
- A newsletter is read a second time for what it newly says to you: "Your garden plot goes
  to another family" between the fox and the baker. A weak sign is enough there. Such a
  mail shares the line of the newsletters in Unclear, with its sentence as the reason.

The row shows the sentence it found: "looks important: ...". The reader is often
wrong and is meant to be: it shows one mail too many rather than one too few.

## Languages with a partial word list

In all [languages](languages.md#what-a-pack-may-decide) but English, Russian, Ukrainian
and Czech the words alone never make a mail ordinary. It leaves Unclear only when they
found nothing, the sender is confirmed and known, no number or address is out of line, and
the mail is part of his routine. That takes all of this:

- **Each line came before.** At least three mails had it, the first two weeks ago or earlier,
  and one in four with the same subject. "Freezer: warm" is an exception among a hundred
  "Freezer: cold". A new name is news too: it may be your child's. A line that always stood
  there must not be missing, and the mail must not be shorter than three in four others.
- **The numbers are the usual ones.** Each lies between the least and the greatest that its
  place had, or counts on like the number of an order. With fewer than five earlier values it
  has to be the same. Amounts of money may differ.
- **No such mail ever mattered.** Once one was a case, or you said "Needs me" to it, the next
  ones stay. The sensor in the cellar says the same words the second time.
- **A pack understood the text**, and it is not a first mail.
- **The second reader has nothing against it.** It may object and never speaks for a mail: one
  sad sentence among kind ones is what it misses most.

**What "all newsletters are quiet" covers.** An issue in which the second reader notices something
stays in Unclear. Only a decision about this one newsletter makes that quiet too.

**What a decision covers.** "Stay visible" for an address, a group or a text speaks of the mail
you had seen by then. A mail with a line this sender had not written then goes back to Unclear.
In the four full languages that takes a sign as well: a loss in the words, or the second reader.
The usual mail of the sender stays decided.

**Lines in Unclear.** A mail has a line of its own when the words, a number, a new address, a
break of the habit or the first contact point to it, or when the second reader is rather sure
(1.0 above its bar). All other mail of senders you know shares one line a day, "nothing stood
out". The mail of people, and mail that the second reader weakly doubts, shares a second one,
"something in them may be important", which no single press settles. Newsletters share another. A
question that stands in every mail of its sender points to nothing. No mail is hidden by that.

Invented mailboxes with 60 mails a day, the last two of four weeks, lines a day in Unclear:

| | Before | Now | Now, with five decisions a day |
|---|---|---|---|
| 35 languages with a partial list, mean | 20.6 | 10.4 | 10.2 |
| Fewest and most of them | 15.5 to 26.3 | 7.1 to 13.0 | 7.1 to 12.6 |
| English, Russian, Ukrainian, Czech | 15.1 to 17.1 | 15.6 to 18.2 | 14.1 to 17.9 |

Twenty-one of the 35 have more than 10 lines, since the mail of people has a line of its own. The
price: an important mail that neither the words nor the reader notice stands in a shared line,
among ordinary ones.

So most ordinary mail in these languages stays in Unclear until you decide about it. Two months
of invented mail in 35 languages, with 488 important mails and 1,127 ordinary ones after the
14th day, and two sets that were written to make Letter lose something:

| What may leave Unclear, nobody decides | Ordinary mail in Unclear | Lost of 488 | Lost of 112 | Lost of 45 |
|---|---|---|---|---|
| Nothing | 1,028 | 0 | 0 | 10 |
| Known lines and names, or what the reader finds harmless | 851 | 0 | 58 | 23 |
| **The routine of a sender, as above** | **1,033** | **0** | **0** | **10** |

In this mail few senders write often enough for a routine, so two more mails leave than with
nothing; the first row is lower because seven more were cases by mistake then. The second row
is what Letter did for a while. None lost of 488 said little about it: only mail written
against it showed the price. The 45 are in English, Russian, Ukrainian and Czech, where the
words alone may clear a mail.

Where a user has a month of old mail from many machines, the routine helps a little. The daily
mail of four users, ordinary mail in Unclear when nobody decides:

| User, ordinary mail | In Unclear, nothing may leave -> now | With five decisions a day |
|---|---|---|
| German firm, 1,803 | 1,582 -> 1,556 | 1,091 -> 1,165 |
| French, 829 | 808 -> 606 | 444 -> 390 |
| Polish, 493 | 484 -> 353 | 121 -> 102 |
| Russian and Czech, 722 | 156 -> 107 | 52 -> 48 |

None of 121 important mails left sight. The German rows grew with five decisions
because 197 notices such as "56 lines removed" and "412 files deleted" are no longer cases, and
193 alerts are gone with them.

A [blind proof](languages.md#blind-proof-of-what-may-leave-unclear) in all 39 languages lost no more
important mail than before, 0 of 614 in these 35 when nobody decides and 4 with five decisions a
day. It says little about the routine: only one of its mails left Unclear by it.

## How good it is

Measured on invented mail, playing weeks to months of mailboxes. Each figure
comes from a table that was trained without that mail. The rules around it were
tuned on the same collections, and some training mail was written after seeing what
was lost there, so expect less from real mail.

| Invented mail | Important | Lost before | Lost now | Rows a day before | Rows a day now |
|---|---|---|---|---|---|
| Mails that no word list was made for | 160 | 41 | 6 | | |
| Streams of a family, an office, a server room and a quiet mailbox | 508 | 12 | 2 | 1.7, 3.8, 9.4, 6.9 | 2.3, 4.5, 9.1, 7.7 |
| Written against the reader | 82 | 45 | 0 | 1.7 | 2.2 |
| Friends and firms in many languages | 77 | 46 | 3 | 0.3 | 1.4 |
| Written against numbers and habits | 83 | 38 | 5 | 4.3 | 7.7 |
| **Written after the change before last, played once then** | 40 | 25 | 5 | | |

"Lost now" of all other rows is from one run. "Lost" is important mail that stood in other mail, Quiet or Spam. Rows are new
lines in Unclear for each day after two weeks with five decisions a day. The fair figure is the last row; there
16 of 40 ordinary mails stood in Unclear, before 10. The bar
was chosen so that the busiest mailbox stays under 10 rows; a lower bar finds
little more.

## What it can miss

- Four digits between 1900 and 2100 are read as a year, unless a unit, a sign of money
  or a label with a colon says otherwise.
- News in very plain words: "From January it will be 24,000." without the word
  rent, "The house is sold."
- News inside a newsletter, when it is one sentence among many and does not say "you".
- A number that moves slowly, or whose usual values already jump. After "Stay visible"
  a number is shown again when it leaves the usual range by more than that range is
  wide; in English, Russian, Ukrainian and Czech only when it is far away.
- Another account in a frame that names it with no word Letter knows, only in the subject, or
  from a sender nobody confirmed or who sends an offer. It is then a number like any other.
- A number in a sender's mail that has fewer than five earlier values, unless it is very far
  from them.
- Text in a picture or in a file that Letter does not read.
- Mail that still has the text you made quiet, when only a word or a number that
  is not unusual tells it apart.

The first mails of a sender with a long legal notice may stand in Unclear without
need.

## Making the table again

The training programs, the invented mail and the licences are in
[`crates/letter-attention/tools/second_opinion`](../crates/letter-attention/tools/second_opinion/README.md).
The word vectors come from potion-multilingual-128M by MinishLab, made from BGE-M3
by BAAI, both under the MIT licence.
