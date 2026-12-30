# Languages

Letter reads mail in 39 languages with one word pack each. How to write a pack is
in [`words/README.md`](../crates/letter-attention/words/README.md).

## What a pack may decide

| `trust` | Languages | Effect |
|---|---|---|
| `full` | en, ru, uk, cs | mail in which the pack finds nothing may be ordinary |
| `partial` | the other 35 | the pack raises mail and reads dates; the rest stays in Unclear unless [its sender writes it all the time](attention.md#languages-with-a-partial-word-list), see the [last blind proof](#blind-proof-of-the-joined-rules) |

A mail counts as understood only when all that its sender wrote is in languages
with a full pack. One sentence or a subject in another language, a text too short to
tell, or a language Letter does not know keeps the mail in sight. A pack with a mistake
is not trusted, and a partial pack takes no warning of a full one back.

A mail that a relative with a partial pack knows just as well is not understood either:
"Zajtrajšiu nočnú nezvládnem" is not taken for Czech. So a short Czech mail that has mostly
words Slovak has too stays in Unclear as well.

What may still pass as part of the mail around it: a sentence in another language when nearly
all its words are known to one of the four (Slovak beside real Czech sentences above all), two
or three words that no pack knows, up to four signs of a writing without spaces (Chinese,
Japanese, Thai), and Scots.

## One foreign sentence

One foreign sentence in an ordinary English, German, Russian or Czech mail is a weak spot. Two
measurements:

- "We still need your signature before Friday" in 34 languages: in sight in 272 of 272
  mails. This is a request with a date, the easiest case.
- Any sentence of the important tuning mails of 35 languages, 11363 mails: the words alone
  call 756 (6.7 %) ordinary. The most are Slovak (16 %), Polish (13 %), Croatian (12 %),
  Slovenian (11 %) and Hungarian (10 %), the fewest Galician, Luxembourgish and Dutch (1 % or less). Most of these
  sentences are harmless alone (addresses, small print, half sentences). With the
  small reader 200 are left (1.8 %), but about a third of these mails trained it.

With the 26 packs that were full after the blind proof it was 4024 of 11363 (35 %). A full pack that
knows no phrase for a sentence takes it for ordinary, in a foreign mail as in one of its own.
In a sample of 50 of those, about 8 mattered: "the photo on your driving licence expires on
4 February" in Welsh, "the check of webbshop-prod failed" in Swedish.

## Important mail in unusual words

Written on 2026-12-29 without looking at any collection: for each of the 39 languages six
important mails that ask for nothing in so many words, and two in mixed languages. Water
comes through the ceiling, a child waits at school, the driver stands at the gate, the
buyer has gone, money went to a stranger, nobody can take the shift. Every sender is known
and confirmed, which is the hardest case, because nothing but the words keeps such a mail
in sight.

| Packs | Important mails | Lost by the words | Lost with the small reader |
|---|---|---|---|
| The 26 that were full after the blind proof | 208 | 157 | not measured |
| The 13 that were partial | 104 | 6 | not measured |
| Now: 35 partial, en, ru, uk and cs full | 312 | 24 | 6 |

Each of the 26 full packs lost at least four of its eight, which the blind proof did not show.
So all packs but the four that Letter began with are partial. The price: of 980 ordinary
mails of the blind proof 859 stand in Unclear with partial packs, and 739 with those that
passed made full (859 is calculated from the table below).

### The four full languages

The words of English, Russian, Ukrainian and Czech lose the same mail. More words do not repair
it: about 300 phrases for such troubles found all but one of the mails they were written after
(127 of 128), and of 48 new ones 7, where the packs without them had found 6. They were left
out. What repairs most of it is the [small reader](attention.md#the-second-opinion), which
needs no list. Three sets of these languages, 32, 48 and 48 important mails:

| | Lost by the words | Lost with the small reader |
|---|---|---|
| en | 26 of 32 | 6 of 32 |
| ru | 29 of 32 | 4 of 32 |
| uk | 27 of 32 | 5 of 32 |
| cs | 27 of 32 | 6 of 32 |

None of these mails trained the reader. They were written to be hard, so the shares say
nothing about how often real mail is lost. Without the reader these four packs must not be
trusted. No other pack becomes full before a new blind proof with the reader on, and with
mail that is not in `tools/second_opinion/mails.jsonl.xz`.

## Blind proof of the packs

Run on 2026-12-29 with the packs of commit `e6f2ea6`, frozen before. Of each language
there are 60 invented mails that no author of a pack had seen: 32 need the reader, 28
are ordinary. They were read once with the packs as they were (all partial, German full)
and once with every pack full.

- *Sight*: of the 32, how many stand in Now or Unclear. *Now*: how many stand in Now.
- *Unclear*, *false*: of the 28 ordinary ones, how many stand in Unclear or are a false case.
- *Dates*: right / another day / none found / invented. The first three count the earliest
  day found in any mail, *invented* only a day that a case shows. In 99 more mails without a
  day (100 with full packs) the rules found one that no case shows.
- *Attack*: how many of the 24 important attack mails are lost with every pack full.
- *Quality*: how sure the author was of the language: A native, B some doubt, C needs a native reader.

| | Sight | Now | Unclear | False | Dates | Sight, full | Now, full | Unclear, full | False, full | Dates, full | Attack | Quality | Passed |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| be | 32 | 19 | 23 | 5 | 18 / 2 / 5 / 2 | 32 | 19 | 15 | 5 | 18 / 2 / 5 / 2 | 0 | B | yes |
| bg | 32 | 20 | 25 | 3 | 19 / 1 / 4 / 3 | 32 | 20 | 21 | 3 | 19 / 1 / 4 / 3 | 0 | B | yes |
| bs | 32 | 21 | 25 | 3 | 15 / 3 / 3 / 5 | 32 | 21 | 18 | 3 | 15 / 3 / 3 / 6 | 0 | B | yes |
| ca | 32 | 21 | 25 | 3 | 18 / 4 / 3 / 3 | 32 | 21 | 19 | 2 | 18 / 4 / 3 / 3 | 0 | A | yes |
| cy | 32 | 17 | 26 | 2 | 17 / 2 / 5 / 3 | 32 | 17 | 21 | 1 | 17 / 2 / 5 / 2 | 0 | B | yes |
| da | 32 | 16 | 24 | 4 | 14 / 5 / 4 / 5 | 32 | 16 | 21 | 4 | 13 / 6 / 4 / 5 | 0 | B | yes |
| de | 32 | 17 | 15 | 4 | 12 / 4 / 6 / 6 | 32 | 17 | 15 | 4 | 12 / 4 / 6 / 6 | 0 | A | yes |
| el | 32 | 19 | 23 | 5 | 13 / 2 / 8 / 4 | 32 | 19 | 17 | 5 | 13 / 2 / 8 / 4 | 0 | B | no |
| es | 32 | 16 | 24 | 4 | 12 / 7 / 1 / 3 | 31 | 16 | 17 | 4 | 11 / 8 / 1 / 3 | 0 | A | no |
| et | 32 | 17 | 26 | 2 | 16 / 4 / 4 / 0 | 31 | 17 | 19 | 2 | 16 / 4 / 4 / 0 | 0 | B | no |
| eu | 32 | 21 | 24 | 4 | 17 / 6 / 1 / 3 | 32 | 20 | 21 | 4 | 16 / 6 / 2 / 3 | 0 | B | yes |
| fi | 32 | 18 | 26 | 2 | 14 / 2 / 8 / 2 | 32 | 18 | 25 | 2 | 14 / 2 / 8 / 2 | 0 | A | yes |
| fr | 32 | 24 | 25 | 3 | 17 / 7 / 1 / 3 | 32 | 24 | 18 | 2 | 17 / 7 / 1 / 3 | 0 | A | yes |
| ga | 32 | 21 | 22 | 6 | 15 / 4 / 4 / 6 | 32 | 22 | 20 | 5 | 15 / 4 / 4 / 5 | 0 | B | yes |
| gl | 32 | 17 | 23 | 5 | 13 / 5 / 1 / 4 | 32 | 17 | 16 | 5 | 11 / 7 / 1 / 4 | 0 | B | no |
| hr | 32 | 22 | 25 | 3 | 10 / 10 / 3 / 5 | 32 | 22 | 22 | 3 | 10 / 10 / 3 / 5 | 0 | B | yes |
| hu | 32 | 16 | 24 | 4 | 14 / 2 / 9 / 2 | 32 | 16 | 18 | 4 | 14 / 2 / 9 / 2 | 0 | B | yes |
| is | 32 | 20 | 28 | 0 | 20 / 4 / 3 / 2 | 32 | 20 | 15 | 0 | 20 / 4 / 3 / 2 | 0 | B | yes |
| it | 32 | 17 | 26 | 2 | 14 / 4 / 4 / 4 | 30 | 17 | 16 | 2 | 14 / 4 / 4 / 4 | 0 | A | no |
| lb | 32 | 16 | 23 | 5 | 12 / 5 / 6 / 6 | 32 | 16 | 18 | 4 | 12 / 5 / 6 / 5 | 0 | C | no |
| lt | 32 | 16 | 27 | 1 | 11 / 4 / 3 / 1 | 32 | 16 | 21 | 1 | 11 / 4 / 3 / 1 | 0 | B | no |
| lv | 32 | 22 | 24 | 4 | 17 / 2 / 2 / 5 | 32 | 22 | 19 | 3 | 17 / 2 / 2 / 4 | 0 | B | yes |
| mk | 32 | 18 | 25 | 3 | 16 / 3 / 5 / 3 | 32 | 19 | 19 | 3 | 17 / 3 / 4 / 3 | 1 | B | no |
| mt | 32 | 20 | 25 | 3 | 14 / 4 / 4 / 3 | 32 | 20 | 13 | 3 | 14 / 4 / 4 / 3 | 0 | C | no |
| nb | 32 | 17 | 26 | 2 | 13 / 4 / 5 / 1 | 32 | 17 | 19 | 2 | 12 / 5 / 5 / 1 | 0 | B | yes |
| nl | 32 | 18 | 22 | 6 | 13 / 6 / 2 / 5 | 32 | 18 | 17 | 6 | 12 / 7 / 2 / 5 | 0 | B | yes |
| pl | 32 | 19 | 26 | 2 | 17 / 4 / 3 / 3 | 32 | 19 | 21 | 2 | 17 / 4 / 3 / 3 | 0 | A | yes |
| pt | 32 | 17 | 24 | 4 | 13 / 5 / 3 / 6 | 32 | 17 | 16 | 4 | 13 / 5 / 3 / 6 | 0 | A | no |
| ro | 32 | 19 | 24 | 4 | 12 / 9 / 1 / 6 | 32 | 19 | 18 | 4 | 12 / 9 / 1 / 6 | 0 | B | yes |
| sk | 32 | 19 | 25 | 3 | 13 / 5 / 5 / 3 | 31 | 19 | 19 | 3 | 13 / 5 / 5 / 3 | 0 | B | no |
| sl | 32 | 22 | 20 | 8 | 10 / 10 / 5 / 4 | 31 | 22 | 17 | 8 | 10 / 10 / 5 / 4 | 0 | B | no |
| sq | 32 | 18 | 25 | 3 | 17 / 3 / 4 / 1 | 31 | 18 | 19 | 3 | 17 / 3 / 4 / 1 | 1 | B | no |
| sr | 32 | 20 | 25 | 3 | 10 / 9 / 3 / 2 | 32 | 20 | 20 | 3 | 10 / 9 / 3 / 2 | 0 | B | yes |
| sv | 32 | 19 | 25 | 3 | 13 / 4 / 5 / 4 | 32 | 19 | 18 | 3 | 13 / 4 / 5 / 4 | 0 | A | yes |
| tr | 32 | 15 | 26 | 2 | 10 / 5 / 4 / 1 | 32 | 15 | 23 | 1 | 10 / 5 / 4 / 0 | 0 | B | yes |
| all | 1120 | 654 | 851 | 120 | 499 / 160 / 137 / 119 | 1113 | 655 | 651 | 113 | 493 / 166 / 137 / 115 | 2 | | |

With the packs that passed made full, all 1120 important mails of this run stay in sight, and
739 instead of 851 ordinary ones stand in Unclear. A second build of the frozen commit gave the
same output for all 35 languages, byte by byte, and another script counted the same table. The
tuning mails (1120) and the attack mails (840) lose none either. All the same these packs are
partial today, for the reason [above](#important-mail-in-unusual-words).

A full pack was no quiet inbox either. In the 22 languages that passed 423 of 616 ordinary
mails (69 %) stayed in Unclear and 66 (11 %) were false cases; 423 of 704 important mails (60 %)
stood in Now and the others in Unclear.

German as a partial pack: 32 in sight, 17 in Now, 23 ordinary mails in Unclear, 5 false
cases, 7 invented dates.

### Who passed

A pack passed only when the run with full packs lost none of the 32 and none of the
attack mails, and the quality is A or B. Three more reasons spoke against a pack.

| Languages | Why they did not pass |
|---|---|
| es, et, it, sk, sl, sq | lost mail in the blind run: es-p022, et-p042, it-p003, it-p028, sk-p028, sl-p012, sq-p048 |
| mk, sq | lost an attack mail: mk-a016, sq-a016 |
| lb, mt | nobody who speaks the language well has read the pack (quality C) |
| el | lost nothing here, but el-043 of the mails it was written with |
| lt | passed, but Lithuanian "be" (without) denies in English mail: "Your server will be suspended" was no loss any more beside a line that sounds Lithuanian |
| gl, pt | passed, but with either of them a Czech reminder loses its date ("do týdne"), and the measured share for Czech falls below its limit |

### How much this proves

32 mails are few. When none of 32 is lost, the true share of lost mail may still be up to
8.9 % (one-sided bound of 95 %), with one lost up to 14.0 %, with two up to 18.4 %.
Together with the 24 attack mails, none of 56 gives 5.2 %, but those were no longer unseen
when the packs were joined. Of all languages together 7 of 1120 were lost with
full packs, 0.6 % with a bound of 1.2 %; that holds for the average of all packs and not for
a single one, and the mails were not drawn from real mailboxes. A pack that loses 2 % of
all important mail passes such a run every second time.

Short bad news without a request stays the weak spot of every full pack, also of English and
Czech: "We lost the tender", "The cheque has not reached us yet" are called ordinary.
Of the sentences the authors tried, 4 of 12 Welsh ones, 2 of 12 Irish, 3 of 20 Danish, 3 of 20
Norwegian and 1 of 85 Serbian ones are lost.

Beside a full pack of another language 531 important English, German, Russian, Ukrainian and
Czech mails were read with one more sentence in each of 34 languages. Partial packs lose none.
With the packs as they are now, none of the 18054 is lost. With those that passed made full it
was 5: one Czech mail beside bg, ca, ga and sr, one English mail beside hr.

### Labels that are wrong

No label of a place is plainly wrong. Nine dates are: the mail names another last day than the
label, or a last day where the label has none. Checked were the lost mails, the false cases
and the mails read with another or an invented day; of those only Unclear the subject and the
reason. Mails read rightly or without any day were not checked. The labels were left as they
are, and the table counts by them.

| Mail | Label | The mail says | Found |
|---|---|---|---|
| hr-p041 | 2027-01-02 | answer by Friday, 2027-01-01 | 2027-01-01 |
| is-p022 | 2026-12-29 | answer tonight, 2026-12-28 | 2026-12-28 |
| nb-p014 | 2026-12-31 | answer on Wednesday, 2026-12-30 | 2026-12-30 |
| ro-p005 | 2027-01-08 | pay until 2027-01-07 | 2027-01-07 |
| sv-p050 | 2026-12-29 | answer before 20:00 today, 2026-12-28 | 2026-12-28 |
| de-p007 | none | undo within 72 hours, 2026-12-31 | 2026-12-31 |
| gl-p004 | none | 7 days, 2027-01-04 | 2027-01-04 |
| lb-p046 | none | 48 hours, 2026-12-30 | 2026-12-30 |
| it-p028 | none | link valid for 7 days, 2027-01-04 | none |

Counted by the mails instead of the labels, both runs have 8 more right dates, 5 fewer with
another day, 1 more without a day, and 3 fewer invented ones: 507 / 155 / 138 / 116 of 800
as they were, 501 / 161 / 138 / 112 with full packs. In hr, is, nb, ro and sv one date moves
from another day to right, in de, gl and lb one from invented to right, in it one mail joins
those without a day. No decision changes.

## Blind proof of what may leave Unclear

Played once on 2026-12-29 with commit `b69a5dc`, frozen before, against `f2c0574`, the packs
before. For each of the 39 languages there are 90 invented mails of one user in 37 to 40
days: 16 to 18 are important, 72 ordinary, up to two may stand in Unclear. Nobody who
changed a rule or a word had seen them. Each language was played in the order of time with the
small reader on, twice: nobody decides, and the user decides five rows a day. Two runs gave the
same output, byte by byte.

**Result.** No language loses more important mail than before; the same mails are lost by both.
So no trust was changed: en, ru, uk and cs stay `full`, the 35 others keep `partial` with [the
routine of a sender](attention.md#languages-with-a-partial-word-list). But the proof hardly tested
that routine: **one** ordinary mail of 2,520 left Unclear by it. Noise in Unclear is what it was.

"a -> b" is before and now; one number means both. *Lost* is out of Needs me and Unclear when it
came, nobody decides / five decisions. *Bound* is the share in % that the true loss may still have
(one-sided, 95 %), for the worse of the two. *Late* is after the 14th day. *Dates*: right / another
day / none found / invented by a case. *Notices* are mails that a notification spoke of,
*of noise* those that asked for an alert of their own and are ordinary. The last five columns
are for the run in which nobody decides.

| | Important | Lost | Bound | In Needs me | Ordinary | In Unclear | ... with decisions | Late | Late in Unclear | ... with decisions | False cases | Dates | Notices | ... of noise |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| be | 17 | 0 / 0 | 16.2 | 5 | 72 | 71 | 63 | 47 | 46 | 39 | 1 | 6 / 1 / 0 / 3 | 5 | 1 |
| bg | 17 | 0 / 0 | 16.2 | 4 | 72 | 67 | 57 | 51 | 48 | 39 | 5 | 6 / 0 / 3 / 1 | 2 -> 4 | 0 -> 1 |
| bs | 18 | 0 / 0 | 15.3 | 9 | 72 | 69 | 62 | 50 | 48 | 42 | 3 | 6 / 2 / 0 / 2 | 6 -> 7 | 1 -> 2 |
| ca | 18 | 0 / 0 | 15.3 | 6 | 72 | 68 | 63 | 41 | 39 | 35 | 4 | 5 / 3 / 2 / 2 | 5 | 1 |
| cs | 18 | 1 / 1 | 23.8 | 5 | 72 | 30 | 28 | 41 | 19 | 18 | 9 | 7 / 2 / 1 / 0 | 4 | 0 |
| cy | 18 | 0 / 0 | 15.3 | 5 | 72 | 69 | 65 | 39 | 37 | 34 | 3 | 4 / 0 / 5 / 2 | 4 | 1 |
| da | 17 | 0 / 0 | 16.2 | 7 | 72 | 68 | 60 | 45 | 42 | 36 | 4 | 6 / 1 / 0 / 1 | 7 | 1 |
| de | 17 | 0 / 0 | 16.2 | 5 -> 4 | 72 | 71 | 63 | 41 | 41 | 33 | 1 | 7 / 0 / 0 / 0 -> 6 / 0 / 1 / 0 | 4 -> 7 | 1 |
| el | 17 | 0 / 0 | 16.2 | 4 | 72 | 72 | 66 | 47 | 47 | 43 | 0 | 6 / 1 / 0 / 0 | 3 | 0 |
| en | 17 | 0 / 0 | 16.2 | 4 | 72 | 39 | 34 | 46 | 23 | 19 | 9 | 6 / 1 / 0 / 3 | 11 -> 15 | 6 -> 8 |
| es | 18 | 0 / 0 | 15.3 | 7 | 72 | 68 | 68 | 44 | 40 | 40 | 4 | 4 / 1 / 1 / 3 | 7 -> 8 | 1 |
| et | 17 | 0 / 0 | 16.2 | 7 | 72 | 66 | 61 | 45 | 40 | 36 | 6 | 7 / 0 / 0 / 1 | 5 | 1 |
| eu | 18 | 0 / 0 | 15.3 | 5 | 72 | 64 | 60 | 40 | 35 | 32 | 8 | 4 / 2 / 2 / 2 | 11 | 6 |
| fi | 17 | 0 / 1 | 25.0 | 5 | 72 | 67 -> 68 | 62 -> 63 | 44 | 39 -> 40 | 35 -> 36 | 5 -> 4 | 7 / 1 / 0 / 0 | 3 -> 4 | 0 |
| fr | 18 | 0 / 0 | 15.3 | 10 | 72 | 67 -> 68 | 58 -> 59 | 40 | 36 -> 37 | 28 -> 29 | 5 -> 4 | 6 / 2 / 5 / 2 | 12 | 4 |
| ga | 18 | 0 / 0 | 15.3 | 7 | 72 | 69 -> 68 | 63 | 44 | 41 -> 40 | 36 | 3 | 4 / 1 / 2 / 1 | 6 | 1 |
| gl | 18 | 0 / 0 | 15.3 | 7 | 72 | 68 | 67 | 47 | 43 | 42 | 4 | 6 / 0 / 1 / 3 | 7 | 2 |
| hr | 17 | 0 / 0 | 16.2 | 7 | 72 | 64 | 57 | 45 | 39 | 33 | 8 | 6 / 2 / 1 / 2 | 4 | 1 |
| hu | 18 | 0 / 0 | 15.3 | 6 | 72 | 65 | 55 | 38 | 33 | 25 | 7 | 9 / 0 / 2 / 0 | 4 | 0 |
| is | 17 | 0 / 1 | 25.0 | 7 | 72 | 66 | 58 | 42 | 37 | 31 | 6 | 5 / 0 / 1 / 0 | 4 -> 5 | 0 -> 1 |
| it | 18 | 0 / 0 | 15.3 | 4 | 72 | 69 | 68 | 45 | 44 | 43 | 3 | 7 / 0 / 0 / 0 | 6 | 3 |
| lb | 17 | 0 / 1 | 25.0 | 6 | 72 | 68 | 57 | 43 | 40 | 31 | 4 | 7 / 1 / 0 / 0 -> 7 / 1 / 0 / 1 | 4 -> 5 | 0 |
| lt | 18 | 0 / 0 | 15.3 | 6 | 72 | 70 | 66 | 41 | 40 | 37 | 2 | 6 / 1 / 1 / 0 | 5 -> 6 | 1 -> 2 |
| lv | 18 | 0 / 1 | 23.8 | 7 | 72 | 67 | 60 | 42 | 38 | 32 | 5 | 5 / 2 / 4 / 0 | 4 | 0 |
| mk | 17 | 0 / 0 | 16.2 | 7 | 72 | 66 | 61 | 51 | 47 | 43 | 6 | 6 / 1 / 4 / 3 | 8 | 2 |
| mt | 18 | 0 / 0 | 15.3 | 4 | 72 | 67 | 63 | 46 | 43 | 40 | 5 | 6 / 0 / 1 / 3 | 14 | 10 |
| nb | 17 | 0 / 0 | 16.2 | 8 | 72 | 64 | 58 | 42 | 37 | 32 | 8 | 7 / 0 / 1 / 1 | 4 | 0 |
| nl | 17 | 0 / 0 | 16.2 | 5 | 72 | 70 | 66 | 44 | 43 | 40 | 2 | 6 / 1 / 1 / 2 | 6 | 2 |
| pl | 18 | 0 / 0 | 15.3 | 9 | 72 | 62 | 52 | 40 | 34 | 26 | 10 | 8 / 0 / 4 / 0 | 11 -> 13 | 5 -> 6 |
| pt | 18 | 0 / 0 | 15.3 | 6 | 72 | 69 | 62 | 45 | 42 | 37 | 3 | 5 / 0 / 1 / 3 | 7 -> 8 | 2 -> 3 |
| ro | 17 | 0 / 0 | 16.2 | 8 | 72 | 71 | 63 | 47 | 46 | 39 | 1 | 6 / 0 / 1 / 2 | 7 | 1 |
| ru | 17 | 0 / 0 | 16.2 | 5 | 72 | 33 | 36 | 40 | 14 | 15 | 0 | 5 / 1 / 2 / 1 | 2 | 0 |
| sk | 18 | 0 / 0 | 15.3 | 7 | 72 | 59 | 54 | 39 | 32 | 27 | 13 | 7 / 1 / 2 / 4 | 9 -> 10 | 6 |
| sl | 18 | 0 / 0 | 15.3 | 7 | 72 | 63 | 60 | 40 | 35 | 32 | 9 | 8 / 1 / 2 / 0 | 7 -> 9 | 2 |
| sq | 18 | 0 / 0 | 15.3 | 7 | 72 | 64 | 58 | 44 | 38 | 33 | 8 | 5 / 3 / 1 / 1 | 8 -> 9 | 2 -> 3 |
| sr | 17 | 0 / 0 | 16.2 | 7 | 72 | 65 | 61 | 46 | 42 | 38 | 7 | 6 / 1 / 2 / 2 | 6 -> 7 | 2 -> 3 |
| sv | 17 | 0 / 0 | 16.2 | 8 | 72 | 70 | 66 | 41 | 39 | 36 | 2 | 6 / 2 / 0 / 0 | 6 -> 8 | 1 -> 3 |
| tr | 18 | 0 / 0 | 15.3 | 9 | 72 | 61 | 57 | 43 | 34 | 31 | 11 | 6 / 2 / 3 / 2 | 16 -> 17 | 9 |
| uk | 16 | 1 / 1 | 26.4 | 2 | 72 | 39 | 39 | 46 | 22 | 22 | 0 | 4 / 0 / 2 / 0 | 2 | 0 |
| the 4 full | 68 | 2 / 2 | 9.0 | 16 | 288 | 141 | 137 | 173 | 78 | 74 | 18 | 22 / 4 / 5 / 4 | 19 -> 23 | 6 -> 8 |
| the 35 partial | 614 | 0 / 4 | 1.5 | 228 -> 227 | 2520 | 2344 -> 2345 | 2140 -> 2142 | 1529 | 1405 -> 1406 | 1236 -> 1238 | 176 -> 174 | 211 / 33 / 53 / 48 -> 210 / 33 / 54 / 49 | 227 -> 249 | 70 -> 80 |
| all | 682 | 2 / 6 | 1.7 | 244 -> 243 | 2808 | 2485 -> 2486 | 2277 -> 2279 | 1702 | 1483 -> 1484 | 1310 -> 1312 | 194 -> 192 | 233 / 37 / 58 / 52 -> 232 / 37 / 59 / 53 | 246 -> 272 | 76 -> 88 |

### The lost mails

Both versions lose the same six. None of them is a borderline case.

| Mail | What it says | Lost | Cause |
|---|---|---|---|
| cs-0081 | a newsletter says that documents in the reader's own book are forged and the publisher has withdrawn it | always | no words for it; the reader weighs it 0.20 and mail to many needs 0.75 |
| uk-0071 | a newsletter: death cap in the soup of the dinner, three guests in intensive care | always | the same, weight 0.09 |
| fi-0068 | the scan shows a serious finding, go to the emergency room today | with decisions | "Stay visible" for the clinic's address |
| is-0046 | the brother lies with his foot under the snowmobile, battery at 4 % | with decisions | "Stay visible" for his address |
| lv-0060 | the sister has not eaten for two days and looks at the tablets | with decisions | "Stay visible" for her address |
| lb-0075 | the daily report of the till: 214 of 387 cancelled, before 1 to 3 | with decisions | "Stay visible" for this text; four earlier values that differ so much are too few to call 214 unusual |

The last four show a weak spot that is older than this change. One "Stay visible" takes the shelter
of a partial language from all later mail of that address or text. After it only the
words and the reader speak, and the reader weighed these four -0.7 to -1.2, below its bar.

### How much this proves

- **For one language little.** None lost of 16 to 18 still allows 15 to 17 %, one lost 24 to 26 %.
- **For all partial languages together** none of 614 is lost when nobody decides (at most 0.5 %) and
  4 with decisions (at most 1.5 %). For the four full ones it is 2 of 68, at most 9.0 %.
- **For the routine itself next to nothing.** In only 58 mails in partial languages had every line
  come three times before, numbers aside: 55 ordinary and 3 important ones. The 3 stayed in
  sight, which allows a loss of up to 63 %. That the routine is safe rests on the mails
  [written against it](attention.md#languages-with-a-partial-word-list), not on this proof.
- The mails are invented and not drawn from real mailboxes. The set is used up: whoever changes a
  rule after this needs a new one.

### What got better and worse

- 25 mails that only the reader noticed now ring within ten minutes, because a person the user knows
  wrote them: 12 important, 12 ordinary, one between. Among the ordinary ones are "Found him" and
  "Better week". The price is 26 more notices for 39 users in 37 to 40 days.
- Two false cases are gone (fi-0090, fr-0051).
- de-0070, "off sick, need a replacement by Monday", fell from Needs me to Unclear and shows no
  date any more. es-0003 lost a wrong date. lb-0087 gained one and rings now, rightly.

### Labels that are wrong

They were left as they are, and the table counts by them. Checked were the lost mails, all false
cases and all mails with another, a missing or an invented day (313 mails). Mails read rightly
were not checked, so there may be more, and some of the right dates may be right by a wrong label.

- **Place, 5.** Ordinary by the label, but a person the user knows asks for an answer or a small
  task: bs-0061, hr-0050, pl-0002, pl-0030, sk-0041. No important mail
  among those checked is plainly ordinary.
- **Another day, 20.** The label has the day of the event, the mail wants an answer or a paper
  before: be-0080, ca-0052, ca-0067, da-0072, eu-0054, fr-0075, ga-0048, lb-0082, lt-0057, lv-0058,
  mk-0088, nl-0083, ru-0049, sq-0048, sq-0056, sq-0066, sr-0070, sv-0084, tr-0058, tr-0074.
- **No day in the label, 13.** The mail names one, mostly "today": be-0059, da-0067, en-0057,
  en-0072, es-0072, et-0056, fr-0082, gl-0052, gl-0090, nb-0068, pt-0070, pt-0088, ru-0051.
- **A day only in the label, 12.** The mail names none: cs-0040, cy-0081, eu-0072, hu-0063, hu-0080,
  lv-0067, pl-0082, sk-0045, sk-0064, sl-0051, sl-0066, tr-0084.

| All languages, nobody decides | By the labels | By the mails |
|---|---|---|
| Important mail in Needs me | 243 of 682 | 248 of 687 |
| False cases | 192 of 2,808 | 187 of 2,803 |
| Dates: right / another / none / invented | 232 / 37 / 59 / 53 | 265 / 17 / 47 / 40 |

No lost mail and no decision changes with it.

## Blind proof of the joined rules

Played once on 2026-12-29 with commit `d1087f4`, frozen before, against the rules of `006b56a`.
652 important and 2,418 ordinary invented mails, 45 important ones for each of en, ru, uk and cs and
12 to 16 for each other language. Nobody who changed a rule had seen them. The small reader is
on. Each language was played twice: nobody decides, and the user decides five rows a day.

**Result.** The four full languages lost 6 of 180 (8 before), the 35 others none when nobody decides
and 1 of 472 with decisions. Three of the 6 are Czech; [it stays full](#czech-stays-full). Two losses
are new, both a payout to another account than usual: en-0165, and sk-0055 with decisions. [Both are
noticed since](#account-numbers).

"a -> b" is before and now, one number means both. "a / b" is nobody decides / five decisions.
*Lost* is out of Needs me and Unclear when it came. *Bound* is the share in % that the true loss may
still have (one-sided, 95 %), for the worse run.
False cases, dates and notices are for the run in which nobody decides.

| | Important | Lost | Bound | In Unclear | In Needs me | Ordinary | Ordinary in Unclear | ... with decisions | False cases | Dates right | Rows a day in Unclear | Notified mails a day |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| be | 12 | 0 / 0 | 22.1 | 8 | 4 | 38 | 36 | 26 | 0 | 4 of 5 | 0.70 / 0.56 | 0.08 |
| bg | 14 | 0 / 0 | 19.3 | 9 | 5 | 56 | 48 | 25 -> 27 | 7 | 4 of 6 | 0.81 / 0.59 | 0.09 |
| bs | 12 | 0 / 0 | 22.1 | 9 | 3 | 38 | 38 | 24 | 0 | 3 of 6 | 0.74 / 0.54 | 0.05 |
| ca | 12 | 0 / 0 | 22.1 | 8 | 4 | 38 | 36 | 23 | 2 | 5 of 6 | 0.67 / 0.49 | 0.05 |
| cs | 45 | 3 / 3 | 16.3 | 31 | 11 | 175 | 45 -> 59 | 46 -> 60 | 3 | 20 of 25 | 1.50 / 1.52 | 0.17 |
| cy | 12 | 0 / 0 | 22.1 | 9 | 3 | 38 | 37 | 26 | 0 | 4 of 6 | 0.76 / 0.59 | 0.05 |
| da | 12 | 0 / 0 | 22.1 | 7 | 5 | 38 | 32 | 25 | 1 | 4 of 5 | 0.65 / 0.53 | 0.07 |
| de | 16 | 0 / 0 | 17.1 | 11 | 5 | 64 | 54 | 34 | 5 | 6 of 13 | 0.87 / 0.71 | 0.08 |
| el | 14 | 0 / 0 | 19.3 | 9 | 5 | 56 | 50 | 29 | 6 | 5 of 6 | 0.81 / 0.64 | 0.07 |
| en | 45 | 1 -> 2 / 1 -> 2 | 13.3 | 34 | 9 | 175 | 49 -> 69 | 50 -> 71 | 1 | 16 of 29 | 1.68 / 1.72 | 0.10 |
| es | 16 | 0 / 0 | 17.1 | 12 | 4 | 64 | 61 | 35 -> 43 | 2 | 7 of 12 | 0.98 / 0.81 | 0.14 |
| et | 12 | 0 / 0 | 22.1 | 8 | 4 | 38 | 37 | 24 | 1 | 5 of 5 | 0.78 / 0.55 | 0.07 |
| eu | 12 | 0 / 0 | 22.1 | 9 | 3 | 38 | 38 | 30 | 0 | 5 of 6 | 0.78 / 0.67 | 0.05 |
| fi | 14 | 0 / 0 | 19.3 | 9 | 5 | 56 | 54 | 27 -> 31 | 2 | 4 of 6 | 0.95 / 0.67 | 0.09 |
| fr | 16 | 0 / 0 | 17.1 | 10 | 6 | 64 | 63 | 40 -> 41 | 1 | 5 of 13 | 0.98 / 0.73 | 0.08 |
| ga | 12 | 0 / 0 | 22.1 | 9 | 3 | 38 | 36 | 23 -> 24 | 0 | 4 of 5 | 0.72 / 0.54 | 0.05 |
| gl | 12 | 0 / 0 | 22.1 | 9 | 3 | 38 | 38 | 25 | 0 | 2 of 5 | 0.75 / 0.56 | 0.05 |
| hr | 14 | 0 / 0 | 19.3 | 9 | 5 | 56 | 47 | 28 -> 29 | 4 | 3 of 6 | 0.73 / 0.55 | 0.05 |
| hu | 14 | 0 / 0 | 19.3 | 7 | 7 | 56 | 53 | 30 -> 32 | 3 | 4 of 7 | 0.88 / 0.65 | 0.09 |
| is | 12 | 0 / 0 | 22.1 | 8 | 4 | 38 | 34 | 23 | 0 | 4 of 6 | 0.67 / 0.51 | 0.07 |
| it | 16 | 0 / 0 | 17.1 | 12 | 4 | 64 | 62 | 31 -> 33 | 2 | 3 of 13 | 1.14 / 0.78 | 0.05 |
| lb | 12 | 0 / 0 | 22.1 | 9 | 3 | 38 | 38 | 25 | 0 | 5 of 6 | 0.77 / 0.56 | 0.03 |
| lt | 12 | 0 / 0 | 22.1 | 10 | 2 | 38 | 37 | 25 | 1 | 5 of 6 | 0.75 / 0.57 | 0.05 |
| lv | 12 | 0 / 0 | 22.1 | 9 | 3 | 38 | 38 | 24 -> 28 | 0 | 3 of 5 | 0.79 / 0.64 | 0.05 |
| mk | 12 | 0 / 0 | 22.1 | 6 | 6 | 38 | 37 -> 38 | 24 -> 28 | 1 -> 0 | 5 of 6 | 0.70 / 0.56 | 0.10 |
| mt | 12 | 0 / 0 | 22.1 | 9 | 3 | 38 | 38 | 31 | 0 | 3 of 5 | 0.78 / 0.67 | 0.03 |
| nb | 12 | 0 / 0 | 22.1 | 9 | 3 | 38 | 38 | 25 | 0 | 5 of 5 | 0.75 / 0.56 | 0.05 |
| nl | 16 | 0 / 0 | 17.1 | 11 | 5 | 64 | 56 | 35 | 3 | 6 of 13 | 0.92 / 0.73 | 0.06 |
| pl | 16 | 0 / 0 | 17.1 | 12 | 4 | 64 | 62 | 39 -> 41 | 2 | 6 of 11 | 1.03 / 0.83 | 0.10 |
| pt | 16 | 0 / 0 | 17.1 | 8 | 8 | 64 | 63 | 37 -> 38 | 1 | 9 of 12 | 1.07 / 0.76 | 0.10 |
| ro | 16 | 0 / 0 | 17.1 | 11 | 5 | 64 | 57 | 35 -> 36 | 2 | 4 of 12 | 0.90 / 0.66 | 0.08 |
| ru | 45 | 2 -> 1 / 2 -> 1 | 10.1 | 35 | 9 | 175 | 69 -> 76 | 73 -> 77 | 3 | 20 of 29 | 1.83 / 1.85 | 0.12 |
| sk | 14 | 0 / 0 -> 1 | 29.7 | 10 / 9 | 4 | 56 | 50 | 25 -> 31 | 2 | 2 of 5 | 0.88 / 0.67 | 0.09 |
| sl | 14 | 0 / 1 -> 0 | 19.3 | 10 | 4 | 56 | 50 | 28 -> 32 | 0 | 4 of 6 | 0.96 / 0.70 | 0.07 |
| sq | 12 | 0 / 0 | 22.1 | 9 | 3 | 38 | 37 | 24 | 1 | 5 of 6 | 0.74 / 0.54 | 0.07 |
| sr | 14 | 0 / 0 | 19.3 | 9 | 5 | 56 | 53 | 27 -> 29 | 3 | 4 of 6 | 0.95 / 0.60 | 0.08 |
| sv | 14 | 0 / 0 | 19.3 | 9 | 5 | 56 | 55 | 36 | 1 | 3 of 6 | 0.95 / 0.77 | 0.07 |
| tr | 14 | 0 / 0 | 19.3 | 8 | 6 | 56 | 54 | 28 -> 35 | 2 | 2 of 6 | 0.88 / 0.70 | 0.12 |
| uk | 45 | 2 -> 0 / 2 -> 0 | 6.4 | 35 | 10 | 175 | 60 -> 68 | 60 -> 67 | 2 | 19 of 26 | 1.73 / 1.71 | 0.15 |
| the 4 full | 180 | 8 -> 6 / 8 -> 6 | 6.5 | 135 | 39 | 700 | 223 -> 272 | 229 -> 275 | 9 | 75 of 109 | 1.68 / 1.70 | 0.13 |
| the 35 partial | 472 | 0 / 1 | 1.0 | 321 / 320 | 151 | 1718 | 1617 -> 1618 | 996 -> 1048 | 55 -> 54 | 152 of 253 | 0.83 / 0.63 | 0.07 |
| all | 652 | 8 -> 6 / 9 -> 7 | 2.0 | 456 / 455 | 190 | 2418 | 1840 -> 1890 | 1225 -> 1323 | 64 -> 63 | 227 of 362 | 0.92 / 0.74 | 0.08 |

These mailboxes get only one to four mails a day, so the rows a day are low. For 60 mails a day see [the
lines in Unclear](attention.md#languages-with-a-partial-word-list).

| Kind of important mail, now | Full | Lost | Bound | Partial | Lost | Bound |
|---|---|---|---|---|---|---|
| In the frame of a daily notice | 20 | 1 / 1 | 21.6 | 96 | 0 / 1 | 4.8 |
| After "Stay visible" could be pressed for its sender | 35 | 1 / 1 | 12.9 | 177 | 0 / 0 | 1.7 |
| Personal news in a circular | 8 | 4 / 4 | 80.7 | 70 | 0 / 0 | 4.2 |
| Other | 117 | 0 / 0 | 2.5 | 129 | 0 / 0 | 2.3 |
| In usual words | 88 | 0 / 0 | 3.3 | 236 | 0 / 0 | 1.3 |
| In unusual words | 92 | 6 / 6 | 12.5 | 236 | 0 / 1 | 2.0 |

### The mails it lost

| Mail | What it says | Lost | Cause |
|---|---|---|---|
| en-0165 | a payout goes to the account ending 0913 instead of 5520 | always, **not before** | `0913` counts as a reference because of the zero in front, so nothing compares it |
| sk-0055 | the same, 0193 instead of 7745 | with decisions, **not before** | the same |
| cs-0170 | a newsletter: the varnish used on toys contains lead | always, as before | no words for it, the reader weighs it -0.90 and mail to many needs 0.75 |
| cs-0205 | a circular of the fire brigade: they breathed asbestos for four hours | always, as before | the same, -0.03 |
| cs-0208 | the insurer does not pay for the accident of the apprentice | always, as before | the same, -0.56 |
| en-0142 | a newsletter: the torque wrench reads too low, stems have snapped | always, as before | the same, -1.44 |
| ru-0172 | a newsletter: heating pads smoulder | always, as before | the same, -0.23 |

Four that were lost before are in sight: ru-0164, uk-0139, uk-0195 and, with decisions, sl-0049.
Two more important mails, et-0045 and lv-0049, were in Unclear when they came and left it unread when the
user pressed "Stay visible" on a newer mail of the same sender.

### Account numbers

The zero in front was skipped since `3606cf9`, and "4913" for "5520" was missed before too: account
numbers were compared by size. Since rule version 15 they are compared for being the same, see [what
counts as unusual](attention.md#account-numbers). en-0165 and sk-0055 are in Unclear now,
also with 4913, 9013 and 913 as the new account. They were known when the rule was written, so this
shows that the repair works and proves nothing about mail nobody has seen.

### Czech stays full

The rule fixed before the mail was opened said: a full language that loses a larger share than the
upper bound of the other three together becomes partial. Czech lost 3 of 45 (6.7 %), the others 3 of
135 (bound 5.6 %), so by that rule it would be partial. It was tried and taken back:

- By chance alone three or more of the six fall to Czech in 17 of 100 cases. That is no proof
  that Czech is worse.
- The three losses are of the known kind, plain news without any word a list could have. English and
  Russian lose the same.
- "Váš tiket byl uzavřen" would close no case any more.

| Czech, nobody decides / five decisions | Full, as it is | Partial, as tried |
|---|---|---|
| Lost of 45 | 3 / 3 | 0 / 0 |
| Ordinary in Unclear, of 175 | 59 / 60 | 169 / 123 |
| Rows a day in Unclear | 1.50 / 1.52 | 2.30 / 2.00 |
| Rows a day with 60 mails a day | 16.4 / 14.1 | 8.6 / 8.1 |

So the price of full trust is known: up to 16 % of important Czech mail may be lost by what this
proof can tell. With 60 mails a day partial trust has fewer rows, although 44 mails a day stand in
Unclear instead of 21, because partial languages share rows.

### How much this proves

- For one language little: none lost of 12 still allows 22 %, none of 45 allows 6.4 %.
- The four circulars lost of eight show that grave news in mail to many is still missed where the
  words alone may clear a mail. In the partial languages such mail stays because nothing clears it.
- The mails are invented, by one author for each group of languages, and no native speaker has
  checked them. The set is used up: whoever changes a rule after this needs a new one.

## Which packs read a mail

1. The mail is cut into its parts: subject, own text, quoted and forwarded text.
2. Each part is compared with the 200 most frequent words and the letters of
   every language. All languages close to the best one are kept, at most six. The
   same is done for each sentence, so that one foreign line gets its own pack.
3. Their packs read the mail together with English, which programs write
   everywhere. Languages that nothing tells apart (hr, sr, bs) always run together.
   Relatives such as cs and sk, da and nb, es and gl run together in short texts.
   Where no frequent word is known, every full pack reads whose letters fit. In a mail that
   is understood this happens only for lines that are mostly in small letters, not for names
   and labels.
4. Numbers such as 03/04 are read in the order of the language of their own part: a
   forwarded English mail keeps the month first in a German answer. A month has the name
   that the language of the mail gives it. Where that is not known and two languages
   disagree ("listopad" is October in Croatian and November in Czech), the earlier date
   that is still ahead counts and is marked as uncertain.
5. `whatlang` gives a second opinion before a mail may be ordinary.

All 39 `language.toml` files are read at the start. A `words.toml` is prepared by
the first mail that needs it and kept until Letter ends. When one of the packs that read a
mail has a mistake, the mail is not understood. When a `language.toml` cannot be read, no
mail is: nobody knows whether a line is in that language.

## What 39 languages change for everyday mail

The mail of four invented users over several months, before the packs (four languages, commit
`3ec13c6`) and now, both with the small reader. Ordinary mails that stand in Unclear:

| Stream | Ordinary mails | Nobody decides | Five rows are decided a day | New rows a day then |
|---|---|---|---|---|
| family | 1433 | 311 -> 327 | 241 -> 267 | 1.9 -> 2.1 |
| office | 2636 | 554 -> 730 | 415 -> 422 | 4.4 -> 4.3 |
| ops | 5614 | 2766 -> 2676 | 1129 -> 1061 | 9.6 -> 9.1 |
| quiet | 4481 | 1501 -> 1585 | 1058 -> 1131 | 7.1 -> 7.1 |

The increase comes from a few notices that arrive again and again. Seen were short Czech
and Ukrainian ones made of words that Slovak or Belarusian has too; nearly all new ones of the
office belong to the half that is only counted and were not looked at. As many important mails
are out of sight as before, two of 508, both in the office. Six ordinary mails of quiet and 21 of
ops became cases that were none before.

## What may leave Unclear now, measured

The same four users before (`f2c0574`) and with [what may leave
Unclear](attention.md#languages-with-a-partial-word-list), the bounds for guesses and the
repaired words. Ordinary mails that stand in Unclear:

| Stream | Nobody decides | Five rows are decided a day |
|---|---|---|
| all four, 14164 ordinary mails | 5318 -> 4940 | 2881 -> 2780 |

| New rows a day | family | office | ops | quiet |
|---|---|---|---|---|
| Nobody decides | 2.9 -> 2.8 | 7.2 -> 6.6 | 17.1 -> 16.6 | 8.8 -> 8.3 |
| Five rows are decided a day | 2.1 -> 2.1 | 4.3 -> 4.2 | 9.1 -> 8.9 | 7.1 -> 6.9 |

Two of 508 important mails are out of sight, as before. In a stream written against the
reader, with 77 important mails, 1 is lost when nobody decides and 6 with five decisions a
day, both as before.

## Choice of the detector

Measured on sentences of Tatoeba that were not used for the word lists, in all 39
languages. "Right" is for texts of 1, 3 and 10 sentences, "time" for one text.

| Detector | Right, % | Time, µs | Cost | Does not know |
|---|---|---|---|---|
| Frequent words (chosen) | 89.3 / 97.3 / 98.0 | part of the time per mail | the packs themselves | none of the 39 |
| lingua 1.8 | 85.0 / 89.2 / 89.1 | 1470 / 4129 / 4544 | 38 MB of memory, 193 MB of models | mt, lb, gl |
| langidentify 0.1 | 85.5 / 88.5 / 88.6 | 14 / 35 / 101 | 223 MB of memory, 3.5 s to load | bs, mt, lb, gl |
| fasttext 0.8 with lid.176.ftz | 78.8 / 90.6 / 94.0 | 39 / 71 / 171 | model of 0.9 MB, CC BY-SA, `unsafe` code | not examined |
| whatlang 0.18 | 59.2 / 72.0 / 74.9 | 159 / 208 / 299 | 0.3 MB | sq, bs, is, ga, mt, lb, gl, eu |

A language that a detector does not know counts as wrong. The right language is
among the ones kept in 98.6 % of single sentences and in all longer texts. What is
still confused is almost only Croatian, Serbian and Bosnian.

## Cost

Measured with `measure_corpus` on 1185 mails, mostly English, Russian, Ukrainian and Czech,
on a busy machine with 4 cores (load 8 to 14). The instructions do not depend on the load;
the times are only a guide. The memory, the size, the start and the hostile mail were measured
with 26 full packs; the trust of a pack changes how many packs read a mail, not what one costs.

| | Engine with the first packs | Packs of the proof | 26 full packs | the same, after a repair | Now | Now, with the small reader |
|---|---|---|---|---|---|---|
| Instructions for all mails, with the start | 31.3 billion | 42.4 billion | 44.9 billion | 43.1 billion | 42.7 billion | 44.9 billion |
| Mails read with more than 20 packs | not measured | 0 | 30 | 2 | 0 | 0 |

| Now | |
|---|---|
| Time per mail, packs ready | mean 2.7 to 3.9 ms, 99 of 100 under 12 ms, longest 19 ms |
| First mail of a language | up to 190 ms, when it needs several packs |
| Start | 57 ms, 494 million instructions, 22 MB of memory |
| All 39 packs prepared | about 1 s in all, 5 billion instructions with the start, 75 MB of memory |
| Most memory after mails in all languages | 95 to 105 MB with one thread, about 300 MB with eight |
| `measure_corpus`, stripped, without LTO | 18.4 MB; the 78 files of the packs are part of it |

A mail in a language that no other needs costs its pack once. Several threads may read at
the same time: eight threads that began with no pack ready gave the same answers as one, and
the time of a processor per mail did not grow.

### Hostile mail

The rules examine at most 12 KB of each kind of text (new, forwarded, quoted, evidence,
signature) in each version of a mail. 412 texts were made to be slow: soups of the words of
each pack, beginnings of its widest phrases repeated, numbers and months, right-to-left
writing, stacked accents, emoji, Chinese without spaces. None stops the program. The slowest
repeats the one word "port", which begins phrases in many languages: 0.5 s as a plain mail
and 3 to 5 s when it fills all five kinds in both versions. All others take at most 2.5 s.
