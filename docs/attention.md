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

From 12 values on, the smallest and the largest do not count, so one bad night
does not hide the next. Dates, addresses, years and references are no
values, and offers are not compared, since prices differ each time. The row says "unusual number" with the words
around it. "Stay visible" for the sender or the text does not hide such a mail,
because you said it about the usual ones. Neither does a text you made quiet; only a
quiet newsletter stays quiet, because its numbers are its content.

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
  text does. For newsletters both do.

The row shows the sentence it found: "looks important: ...". The reader is often
wrong and is meant to be: it shows one mail too many rather than one too few.

## Languages with a partial word list

In all [languages](languages.md#what-a-pack-may-decide) but English, Russian, Ukrainian
and Czech the words alone never make a mail ordinary. It leaves Unclear only when they
found nothing, the sender is confirmed and known, no number or address is out of line, and
one of these speaks for it:

- **The sender wrote the same before.** Every line stood in earlier mails of the sender but
  for numbers, or what is new is a name where each earlier mail had another one. A line that
  always stood there must not be missing. Services and people behind an address of a firm
  have this, in every language.
- **The second reader sees nothing in it.** Only for mail written by hand to you, only well
  below the bar from which it asks you to look, and not in Albanian, Estonian, Finnish,
  Icelandic, Irish, Latvian, Lithuanian, Luxembourgish, Maltese and Welsh. There it was the
  weakest when it was trained without the language.

New texts of services and newsletters stay in sight: bad news often has the form of the
good one, and the reader mistakes it too often. A first mail stays too.

Three out of four ordinary mails in these languages still stand in Unclear after two weeks.
The aim was one of three, and it cannot be had without losing mail. Two months of invented
mail in 35 languages show the price, with 488 important mails and 1,127 ordinary ones after
the 14th day, and nobody deciding. The last five rows were measured shortly before the last
corrections; these move them by a few mails.

| What may leave Unclear | Ordinary mail in Unclear | Important mail lost |
|---|---|---|
| Nothing, as before | 1,028 (91 %) | 0 |
| **What Letter does** | **851 (76 %)** | **0** |
| Also services, reader at -2 | 832 (74 %) | 1 |
| Also services, reader at -1 | 798 (71 %) | 2 |
| Also services, reader at 0 | 741 (66 %) | 8 |
| All that the reader does not raise | 686 (61 %) | 16 |
| The same in the ten weak languages too | 571 (51 %) | 29 |

The bars were chosen on this mail. With five decisions a day 850 instead of 878 stand in
Unclear, and 2 important mails are lost before and after.

## How good it is

Measured on invented mail, playing weeks to months of mailboxes. Each figure
comes from a table that was trained without that mail. The rules around it were
tuned on the same collections, and some training mail was written after seeing what
was lost there, so expect less from real mail.

| Invented mail | Important | Lost before | Lost now | Rows a day before | Rows a day now |
|---|---|---|---|---|---|
| Mails that no word list was made for | 160 | 41 | 8 | | |
| Streams of a family, an office, a server room and a quiet mailbox | 508 | 12 | 5 | 1.7, 3.8, 9.4, 6.9 | 2.0, 4.7, 9.7, 7.3 |
| Written against the reader | 82 | 45 | 8 | 1.7 | 3.0 |
| Friends and firms in many languages | 77 | 46 | 13 | 0.3 | 0.7 |
| Written against numbers and habits | 83 | 38 | 7 | 4.3 | 6.6 |
| **Written after the last change, played once** | 40 | 25 | 5 | | |

"Lost" is important mail that stood in other mail, Quiet or Spam. Rows are new
lines in Unclear for each day after two weeks with five decisions a day. The fair figure is the last row; there
16 of 40 ordinary mails stood in Unclear, before 10. The bar
was chosen so that the busiest mailbox stays under 10 rows; a lower bar finds
little more.

## What it can miss

- Four digits between 1900 and 2100 are read as a year, unless a unit, a sign of money
  or a label with a colon says otherwise.
- News in very plain words: "From January it will be 24,000." without the word
  rent, "The house is sold."
- News inside a newsletter, when it is one sentence among many.
- A number that moves slowly, or whose usual values already jump.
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
