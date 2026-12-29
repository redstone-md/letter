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

Only the first two may open a case or interrupt you. Numbers, addresses and the second
opinion can bring a mail to Unclear and into the next digest, no further. They
never touch Needs me, Quiet, Spam or a case.

## Unusual numbers

"Stored: 0.1 GB" after two hundred nights of 212 GB says "OK" like the others.
Letter keeps the numbers of confirmed mail with a digest of the words beside each,
and compares a new one with the last 60 mails of the same sender that had any.
It is unusual when at least 5 values are known for its place and it is

- more than 4 times above or below all of them, or
- a leap: 3 times as far away as they ever differed, and at least a quarter of
  the value it leaves, or
- zero or below zero for the first time.

A monthly report has fewer values for a long time. Two to four are enough when the
greatest is at most twice the least: then a value is unusual that is more than 8 times
above them, or less than an eighth of at least 10.

From 12 values on, the smallest and the largest do not count, so one bad night
does not hide the next. Dates, times, addresses, years and references are no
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

- Four digits between 1900 and 2100 are read as a year, also before a unit, so a leap
  to 2,100 is seen only when it is written with a separator.
- Values below zero, such as a freezer that thaws, are not compared.
- News in very plain words: "From January it will be 24,000." without the word
  rent, "The house is sold."
- News inside a newsletter, when it is one sentence among many.
- A number that moves slowly, or whose usual values already jump.
- Text in a picture or in a file that Letter does not read.
- Mail that still has the text you made quiet, when only a word or a number that
  is not unusual tells it apart.

The first mails of a sender with a long legal notice may stand in Unclear without
need. A legal notice that asks to tell the sender "at once" is still taken for a
demand by the word lists.

## Making the table again

The training programs, the invented mail and the licences are in
[`crates/letter-attention/tools/second_opinion`](../crates/letter-attention/tools/second_opinion/README.md).
The word vectors come from potion-multilingual-128M by MinishLab, made from BGE-M3
by BAAI, both under the MIT licence.
