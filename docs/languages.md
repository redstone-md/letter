# Languages

Letter reads mail in 39 languages with one word pack each. How to write a pack is
in [`words/README.md`](../crates/letter-attention/words/README.md).

## What a pack may decide

| `trust` | Languages | Effect |
|---|---|---|
| `full` | en, ru, uk, cs | mail in which the pack finds nothing may be ordinary |
| `partial` | the other 35 | the pack raises mail and reads dates; everything else stays in Unclear |

A mail counts as understood only when all that its sender wrote is in languages
with a full pack. One sentence or a subject in another language, a text too short to
tell, or a language Letter does not know keeps the mail in sight. A pack with a mistake
is not trusted, and a partial pack takes no warning of a full one back.

A mail that a relative with a partial pack knows just as well is not understood either:
"Zajtrajšiu nočnú nezvládnem" is not taken for Czech. What may still pass: a Slovak
sentence of common words beside real Czech ones, two or three words that no pack knows, and
Scots.

## Important mail in unusual words

Written on 2026-12-29 without looking at any collection: for each of the 39 languages six
important mails that ask for nothing in so many words, and two in mixed languages. Water
comes through the ceiling, a child waits at school, the driver stands at the gate, the
buyer has gone, money went to a stranger, nobody can take the shift. Every sender is known
and confirmed, which is the hardest case, because nothing but the words keeps such a mail
in sight.

| Packs | Important mails | Lost |
|---|---|---|
| The 26 that were full after the blind proof | 208 | 157 |
| The 13 that were partial | 104 | 6 |
| 35 partial, en, ru, uk and cs full | 312 | 24: 23 in the four full languages, 1 Slovak one with a Czech sentence |

Each of the 26 full packs lost at least four of its eight, which the blind proof did not show.
So all packs but the four that Letter began with are partial. The price: of 980 ordinary
mails of the blind proof 859 stand in Unclear with partial packs, and 739 with those that
passed made full.

**English, Russian, Ukrainian and Czech lose the same mail.** They stay full, or almost
no mail would be ordinary. More words do not repair it. About 300 phrases for such troubles found
all but one of the mails they were written after (127 of 128), and of 48 new ones 7, where
the packs without them had found 6. They were left out. The trained reader on the branch
`recall/all`, which needs no list, notices 119 of the 163 lost mails of the first test and
32 of the 42 of the last one, measured by itself at its usual bar. Until it is joined, the four
languages lose such mail. After that the packs of other languages can be looked at again, with new mail.

## Blind proof of the packs

Run on 2026-12-29 with the packs of commit `e6f2ea6`, frozen before. Of each language
there are 60 invented mails that no author of a pack had seen: 32 need the reader, 28
are ordinary. They were read once with the packs as they were (all partial, German full)
and once with every pack full.

- *Sight*: of the 32, how many stand in Now or Unclear. *Now*: how many stand in Now.
- *Unclear*, *false*: of the 28 ordinary ones, how many stand in Unclear or are a false case.
- *Dates*: right / another day / none found / invented.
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
739 instead of 851 ordinary ones stand in Unclear. The tuning mails (1120) and the attack
mails (840) lose none either. All the same they are partial today, for the reason
[above](#important-mail-in-unusual-words).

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
With the packs that passed made full, 5 of 18054 are lost: one Czech mail beside bg, ca, ga and sr,
one English mail beside hr.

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

## Which packs read a mail

1. The mail is cut into its parts: subject, own text, quoted and forwarded text.
2. Each part is compared with the 200 most frequent words and the letters of
   every language. All languages close to the best one are kept, at most six. The
   same is done for each sentence, so that one foreign line gets its own pack.
3. Their packs read the mail together with English, which programs write
   everywhere. Languages that nothing tells apart (hr, sr, bs) always run together.
   Relatives such as cs and sk, da and nb, es and gl run together in short texts.
4. Numbers such as 03/04 are read in the order of the language of their own part: a
   forwarded English mail keeps the month first in a German answer.
5. `whatlang` gives a second opinion before a mail may be ordinary.

All 39 `language.toml` files are read at the start. A `words.toml` is prepared by
the first mail that needs it and kept until Letter ends.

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

Measured with `measure_corpus` on two halves of 591 and 594 mails, before and after the
packs of 39 languages. The machine was busy with other builds (load 11 to 17), so the
times say only that neither is slower; the instructions do not depend on the load.

| | Before | After |
|---|---|---|
| Instructions for all mails, with the start | 33.2 billion | 31.3 billion |
| Mean time per mail, five runs of each in turn | 3.7 to 5.7 ms | 3.3 to 5.7 ms |
| Longest mail | 12 to 44 ms | 13 to 30 ms |
| Most memory | 37.4 MB | 40.2 MB |
| Program with the rules, stripped, both without LTO | 13.54 MB | 14.15 MB |

The longest time belongs to the first mail of a language, which prepares its pack
(about 40 million instructions for German). The patterns that every mail needs are
built when Letter starts; they used to be built by the first mail and caused
the peaks. A pack that no mail needs is never prepared; its text stays in the program.
