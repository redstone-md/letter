# Languages of the interface

`letter-language` holds the languages of the interface: their texts, their
rules for numbers, dates, lists and order, and the choice between them. The
languages in which Letter reads mail are another matter: [languages of
mail](languages.md).

All 39 are complete. English and Russian are written with the code; the other 37
were translated from English and checked by the tests and on the screen, but
no native speaker has read them yet.

## Correcting a text

If you speak one of these languages and a text sounds wrong or strange, please
tell us: [open an issue](https://github.com/redstone-md/letter/issues/new) with
the language, the text as you see it and the words you would use, or change the
file in [`crates/letter-language/locales`](https://github.com/redstone-md/letter/tree/main/crates/letter-language/locales)
on GitHub and send a pull request. One word is welcome, too, and you need no
knowledge of programming.

## Adding a language

A language that the program knows needs only files:

1. Copy an area, such as `locales/en/sidebar.en.yml` to `locales/de/sidebar.de.yml`,
   and translate the texts. Nothing lists the files; the next build finds them.
2. `letter --demo --language de` shows the result with invented mail. What is
   not translated yet stands there in English.
3. `cargo test -p letter-language` names wrong places and missing plural forms,
   and says how many texts are left.
4. With 90 of 100 texts the settings offer the language by themselves.

Texts with a number need every form of the language, not those of English:
`cargo run -p letter-language --example rules -- pl` names them.

A language beyond the 39 also needs a line in `choice/language.rs`, at its place
in the alphabet, and the rules made again as [below](#rules).

## Texts

```
crates/letter-language/locales/<language>/<area>.<language>.yml
```

The language is the last part of the file name; the folder is for people.
A file in `crates/letter-app/locales` is read, too, as long as it is new; texts
in `letter-language` go before it.

- English and Russian are written together with the code and are complete.
- A text that another language lacks is shown in English.
- A language with 90 of 100 texts is offered in the settings. Before that,
  `appearance.language` in the settings file chooses it, and `--language` after
  `letter --demo` or `letter dry-run`.
- `sr-Latn` is made from `sr` letter by letter and has no files.
- `en-XA` is English with accents and longer words. It shows cut-off places,
  letters that the font lacks, and texts that stand in the code:
  `letter --demo --language en-XA`.

The build packs each language by itself. The program unpacks a language when it
is first spoken. The 37 translations made the program 1.0 MB larger and added
about 0.5 MB to its memory.

### Texts that go out

`reminder.<language>.yml` is a mail to somebody else. It follows the language of
the mail that it answers, not that of the interface, and exists in all 39
languages. It fits everybody: no gender of the writer or the reader, and the
polite form where the language has one. Where the language of the mail is not
clear, the text is English. Serbian, Croatian and Bosnian mail is hard to tell
apart, so who works in one of the three writes in it to all of them, and
Serbian keeps the script of the mail.

The heads above quoted and forwarded text are Russian in Russian mail and
English in all other mail; `session/writing/heads.rs` knows only these two.

### Rules for texts

- A text is whole. It is not put together from pieces; what changes has a named
  place: `%{date}`.
- A text with a number has one key for each form that the CLDR knows in that
  language: `one` and `other` in English, `one`, `few` and `many` in Russian.
  In the code it is `plural("key", number)`, or `plural_with` for more places.
- Colons come from `phrase::colon`, whole lists from `phrase::list`, because
  languages differ in both.
- Dates come from `DateLabel`, numbers from `grouped` and `Rules::decimal`.

`cargo test -p letter-language` compares keys, places and forms of all
languages, and looks for every plain key of the code. With
`LETTER_TEXTS=complete` a missing text fails, too.

`cargo run -p letter-language --example rules -- de` prints how a language
writes dates, numbers and lists, and which numbers take which form.

## Rules

They come from the CLDR through ICU4X. `data/cldr.blob` holds what our languages
need, 0.7 MB, 0.3 MB in the program. The data of the ICU crates would add
2.8 MB. English uses the dates of Great Britain, and every language 24 hours.
Irish, Luxembourgish and Maltese lack some patterns there and would get American
ones with the month first; `rules/dates.rs` puts their day first.

The blob belongs to the version of the ICU crates. After an update, or for a new
language, make it again with the same version of the tool, the sources that this
version names, and the languages of `Language::all`:

```sh
cargo install icu4x-datagen --version 2.4.0
icu4x-datagen --format blob --out crates/letter-language/data/cldr.blob \
  --deduplication none --overwrite \
  --cldr-tag 49.0.0 --icuexport-tag release-79.1rc \
  --markers CalendarWeekV1 CollationDiacriticsV1 CollationJamoV1 \
    CollationMetadataV1 CollationReorderingV1 CollationRootV1 \
    CollationSpecialPrimariesV1 CollationTailoringV1 \
    DatetimeNamesMonthGregorianV1 DatetimeNamesWeekdayV1 \
    DatetimeNamesYearGregorianV1 DatetimePatternsDateGregorianV1 \
    DatetimePatternsGlueV1 DatetimePatternsTimeV1 DecimalDigitsV1 \
    DecimalSymbolsV1 ListAndV1 NormalizerNfdDataV1 NormalizerNfdTablesV1 \
    PluralsCardinalV1 \
  --locales ^be ^bg ^bs ^ca ^cs ^cy ^da ^de ^el ^en-GB ^es ^et ^eu ^fi ^fr ^ga \
    ^gl ^hr ^hu ^is ^it ^lb ^lt ^lv ^mk ^mt ^nb ^nl ^pl ^pt ^ro ^ru ^sk ^sl ^sq \
    ^sr ^sr-Latn ^sv ^tr ^uk
```

## Which language

The choice in the settings, else the first language of the system that is
offered, else a near relative of it (Breton gives French), else English.
Norwegian Nynorsk gives Bokmål, Moldovan gives Romanian, `pt-BR` gives
Portuguese, and Serbian follows the script that the system names.

A change needs no restart: `rust_i18n::locale()` is asked whenever something is
drawn, told or shown beside the clock. Keep keys, not texts, in what lives
longer than a frame.

## Font

The bundled Onest has every letter of these languages. It comes without the
Greek ones; `scripts/extend_onest.py` adds them from Inter, scaled to the same
height, with ѝ and ѐ for Bulgarian and Macedonian and a few signs. This adds
8 KB to each weight, and no system has to find a second font.

## Search

`letter_core::fold` gives the index and every query one spelling, without
accents and capitals: `strasse` finds `Straße`, `αθηνα` finds `Αθήνα`, and
`ışık` finds `IŞIK`.
