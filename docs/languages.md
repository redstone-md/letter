# Languages

Letter reads mail in 39 languages with one word pack each. How to write a pack is
in [`words/README.md`](../crates/letter-attention/words/README.md).

## What a pack may decide

| `trust` | Languages | Effect |
|---|---|---|
| `full` | en, ru, uk, cs, de | mail in which the pack finds nothing may be ordinary |
| `partial` | the other 34 | the pack raises mail and reads dates; everything else stays in Unclear |

A mail counts as understood only when all that its sender wrote is in one language
with a full pack. One paragraph in another language, a text too short to tell, or a
language Letter does not know keeps the mail in sight. pl, sk, hu and ro have a
short list of words so far, 30 packs are still empty.

## Which packs read a mail

1. The mail is cut into its parts: subject, own text, quoted and forwarded text.
2. Each part is compared with the 200 most frequent words and the letters of
   every language. All languages close to the best one are kept, at most six.
3. Their packs read the mail together with English, which programs write
   everywhere. Languages that nothing tells apart (hr, sr, bs) always run together.
   Relatives such as cs and sk, da and nb, es and gl run together in short texts.
4. `whatlang` gives a second opinion before a mail may be ordinary.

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

Measured with `measure_corpus` on a machine shared with other builds (load 12 to 15),
before and after the packs of 39 languages.

| | Before | After |
|---|---|---|
| Mean time per mail, two halves of 591 and 594 mails | 2.6 to 2.8 ms | 1.5 to 2.7 ms |
| Longest mail | 9 to 20 ms | 9 to 22 ms |
| Program with the rules, stripped | 13.54 MB | 14.01 MB |
| Memory after 446 mails in all languages | 30.9 MB | 32.8 MB |

The longest time belongs to the first mail of a language, which prepares its pack
(about 40 million instructions for German). The patterns that every mail needs are
built when Letter starts; they used to be built by the first mail and caused
the peaks. A pack that no mail needs is never prepared; its text stays in the program.
