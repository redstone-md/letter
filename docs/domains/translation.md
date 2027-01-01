# Translation

`letter-translate` shows mail in another language. The text never leaves the computer.
`letter-translator` is the program that does the arithmetic, in a process of its own.

## In the window

- **T**, "Translate" above the mail, its menu or Ctrl+K. In the messenger T means the last
  message of the other side. T again shows the original.
- A mail in a language that you do not read has one quiet line above its text that offers it.
  Letter takes the language of the interface and of the system for those you read. The settings
  change that list, the language you read translations in, and the languages that Letter never
  offers for. The line can add a language to the last list too.
- The language of a mail is found by the same word lists that look for cases. Of a mail that is
  too short nothing is offered, and T asks for its language.
- "Wrong language?" stands in the question for the download and above each finished translation.
  The answer counts for that mail until Letter is closed. Bosnian, Croatian and Serbian are hard to
  tell apart, so the offer only says "seems to be" for them.
- The first mail in a language names the size and the host of the download and waits for a yes.
  It can be stopped, and nothing of it is left then.
- The words come paragraph by paragraph. Above them stands "Translated from Czech by machine",
  with "Show original". Translated are the subject, and quotations once they are unfolded.
- After 60,000 bytes of a mail Letter asks before it translates the rest, also when that is one
  long paragraph.

What was translated is kept in memory until Letter is closed, so opening a mail again costs
nothing. It is written nowhere: not into a database, the search or a log.

## What always uses the original

Cases, places, spam, codes, dates, the search, answers and forwarded mail. Cards quote the words
of the sender, and the marks that lead from a card into the text are not drawn in a translation.
Doubts about a sender stay above the line of the translation. A link leads where it led, is asked
about in the same way, and the question names the words that the sender gave it.

## Languages

34 of the 39 European languages of Letter, in both directions. **Missing:** Irish, Luxembourgish,
Macedonian, Maltese and Welsh. There is one model for each direction, always from or into
English; Czech becomes Russian through English, which costs some precision, above all in names
and in the gender of who writes.

`crates/letter-translate/data/models.toml` lists the 66 models of Firefox Translations (MPL-2.0)
with address, version, sizes and SHA-256. Their notice is
`crates/letter-app/assets/licences/translation-models.txt`, in the settings and in every package. New models come only with a new Letter.

- A model is 12 to 30 MB to download. Czech to Russian needs two, 53 MB in all.
- Both the packed and the unpacked file must have the size and the sum of the list, or nothing
  gets its name on the disk. Later only the sizes are compared, because reading everything again
  would delay every translation.
- They lie in `translation/<from>-<to>/<version>` in the data folder. The settings show the size
  of each language and remove it.
- **The address is the one that Mozilla keeps for Firefox.** Before a release the files have to
  be copied to a server of Letter and `origin` in the list changed. The licence allows that, the
  sums stay the same.

The server learns the internet address of the computer and which language is wanted, nothing
about mail.

## What is not believed

The engine is not safe for mail by itself: in a trial it left a zero out of an account number.

1. Links, addresses, account numbers, telephone numbers, codes and words that mix alphabets go to
   it as marks like `X1`. A forged name is thus not cleaned by a translation.
2. So do sums, numbers with separators and days in figures (`domain/kept.rs`), because the engine
   writes them as in English on the way: "12.500 €" would become "12,500 евро", which is twelve
   and a half in Russian. `domain/numbers.rs` reads a number by the rules of the language of the
   mail and writes it by those of the reader: "12 500 €", in English "12,500 €". A number that can
   mean two things, such as "1,250 Kč", and a day stay as written.
3. Each mark must come back once, and sums and days in the order they had, so that no two people
   get the sum of each other.
4. Plain figures and times go to the engine, which finds better words around them. Afterwards the
   same ones must be there (`domain/figures.rs`). "19 Uhr" may become "7 p.m.", and people, hours,
   days and years may change places, but not two of one kind.
5. A sentence that fails stays as it was written, and the line above the mail counts it. Of 62
   sentences from invoices, parcels and appointments 2 stayed, in a trial with the real models from
   Czech, German and English.
6. A link whose words are not found again keeps its own words at the end of the paragraph.

A sum that stands alone, as in the cell of a table, is not translated and keeps the separators of
its sender.

HTML mail keeps its design: only the words of its paragraphs are replaced. Bold and italic words
inside of a paragraph may lose their look. Words that are struck out are a paragraph of their own, so
that an old price never mixes with the new one. A paragraph with a number in two looks, such as
"1 249" with small cents above the line, is not translated, and neither are `<pre>` and `<textarea>`.
When another width of the window shows other parts of a mail, those stay in its language.

## Mail that lost letters

A "?" inside a word ends no sentence. A mail whose sender
[lost letters](mail.md#alphabets) goes to the translator with the words that Letter knows and a guess
for the others from groups of letters, of which 73 to 95 of 100 are right. The line above the mail says that the
translation may be wrong. A sentence that stays untranslated shows its words as they came, without the
guess. One letter and a sign, such as "K?" after a sum, is not guessed.

## The helper process

The arithmetic cannot be stopped half way, breaks on a damaged model and needs about 140 MB. In a
process of its own it can be ended, harms nothing, and gives the memory back a minute after the
last sentence at the latest. It gets no environment, has no code for a network, and is ended at
512 MB or after 90 seconds for one sentence.

`letter` started with `--translate-lines` is this process, so that no package can lack it. That
form runs on every processor. `packaging/translator.sh` builds `letter-translator` for x86-64
processors since about 2013. The packages for Windows, Linux and Macs with Intel have it beside
`letter`, and Letter takes it when the processor can run it. 132 words from Czech to Russian took
about 3 seconds with it and about 8 without. `packaging/smoke/translator.sh` lets both forms in a
package translate a sentence.

One JSON line at a time, first the models, then the sentences:

```
{"load":["…/cs-en/3.0","…/en-ru/3.0"]}
{"id":1,"text":"…","ranges":[[4,9]]}
{"id":1,"text":"…","ranges":[[0,7]]}
```

## Another way to translate

`Translator` is a trait. Another way, such as the assistant, implements it and is put into
`Services::translation`; the window does not change. The checks of figures and marks are in
`translate_paragraph`, which such a way should use through the trait `Engine`.

## Tests

`cargo test -p letter-translate -p letter-translator`. The real translation runs only with
`LETTER_TEST_MODELS`, a folder like `translation` that holds Czech, German and Russian. The demo has
prepared translations of its Czech, German and Ukrainian mail, made with these models, and only
pretends to download.
