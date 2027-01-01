# Word packs

One folder for each language, named by its ISO 639-1 code:

- `language.toml` says how the language is recognised and how far its pack is
  trusted. Letter reads all of these at the start.
- `words.toml` holds what the rules look for. Letter prepares it when the first
  mail needs it.

Three files and a folder belong to no pack. `spam/` holds what spam offers, one list for each
language: plain phrases, whose parts between ` + ` stand near each other and begin with a word. `states.toml` tells the start of a fault from its end, in
English, Russian, Ukrainian and Czech. `reader.toml` holds the words that address the
reader ("your", "du") in all 39 languages, for news in a newsletter. `accounts.toml` tells the
number of an account or a card from other numbers, in all 39 languages too.

No pack refers to another one, and none needs a change in Rust. German
(`de/`) is the example to follow; English (`en/`) has the longest lists.

## Check a pack

```sh
cargo build --release -p letter-attention --example check_pack
target/release/examples/check_pack crates/letter-attention/words de mails.jsonl
```

The program reads the files when it starts, so a change needs no new build. It
prints every mistake, then each mail that was read wrongly with the languages
heard, the words found and the reasons. `--all` shows every mail, `--id ID` one.

A mistake costs more than its phrase: no mail that this pack reads can be ordinary, and
with an unreadable `language.toml` no mail at all.

## `language.toml`

| Key | Meaning |
|---|---|
| `name` | English name of the language |
| `trust` | `full`: mail in which the pack finds nothing may be ordinary. `partial`: the pack only raises mail; the rest stays in Unclear unless its sender writes it all the time |
| `date_order` | `day_first` (the default), `month_or_day`, `year_first` ("2027. 01. 15.") |
| `twins` | languages that nothing tells apart (hr, sr, bs); their packs always run together |
| `relatives` | languages a short text is easily taken for; their packs run too when the text is short |
| `has_lookalikes` | `true` if a language outside the 39 looks like this one (Afrikaans like Dutch); a second opinion is then asked before mail may be ordinary |
| `capital_nouns` | `true` if nouns have a capital, as in "5. Januar" |
| `letters` | every letter outside a to z, small |
| `months`, `weekdays` | full and short forms as they stand in a date. They are masked when two notices are compared, in mail of every language: leave out a weekday that is also an ordinary word |
| `common` | about 200 most frequent words, the most frequent first. They recognise the language |
| `mail` | words that make up the subject or body of short business mail without any common word |
| `prefixes` | what mail programs put before the subject of an answer or a forwarded mail, without the colon: `aw`, `wg` |
| `[units]` | `second`, `minute`, `hour`, `day` in every form behind a number: "1 minute" and "9 minutes" are one wording when two notices are compared |
| `[code]` | how a one-time code is named, see below |
| `answers` | words of short answers. A mail under 25 letters that consists only of them is understood |

`[code]` recognises "Your sign-in code is 482913", which is worth nothing in a digest an hour later.
`code`, `your` and `is` are these words; `sign_in` makes it a code for signing in ("one-time",
"security"); `whole` holds both in one word ("passcode"); `password` is the word for a secret; `pin`
is "PIN" or "TAN", a code only where the mail speaks of signing in, because cards and doors have one
as well. `behind` holds the forms that stand behind the number, as in Turkish "482913 kodunu girin".
`other` names what codes of another kind belong to: a parcel, a prize, a door. `pickup` names the
place where a parcel waits, "locker" or "pick-up": it may stand up to 160 letters before the number,
and then only a word of `sign_in` beside the number makes it ring. Words for a branch or for taking
a thing are too common for it. `till` names where a voucher is shown, "checkout", and `discount`
what it brings, up to 160 letters before or behind the number; both work like `pickup`. A paragraph
below the code of an account that names a `discount` is an advertisement, unless a word of `redeem`
("show it", "with it") stands there too. `sent` is what happens to a code, "sent": the number behind
"sent to number:" is no code. `valid` says that a time is the end of the code: "valid", "expires".
`confirm_address` holds the whole words of a button that confirms an e-mail address and always names
the e-mail, `confirm` the same without it, and `purchase` what a subject with another meaning speaks
of: a delivery, an order, a payment. `access` is "access" alone, because a door has an access code
as well: such a code needs a word of `enter` in the mail or a life of minutes. `lasting` names what
has codes that are good for days: a hotel, a licence, a document, a survey. Near the number it
refuses the code, unless the mail says that it ends within the hour. `event` is the same for a stay,
a meeting, an exam, a class. In the sentence of the code it refuses even one that ends in minutes,
whatever language names the code, unless the word is part of a name ("Harbour Meeting Rooms"): leave
out what means something else in another language or stands in a greeting ("До встречи"). `told`
stands where a code is only told of: "somebody", "expired". `typing` is bringing a number to a page
("enter", "type"), `copy` the button beside a code, `card` the card whose PIN is no code. A number
that the mail only asks to type ("Type 7306 in the app") is a code when a word of `account`
("account", "e-mail") and one about signing in stand near it. `page` is where it is typed ("app",
"field"), `digits` and `number` how it is called ("digits", "number"), `filler` what may stand
between the verb and the number ("please", "now"), and `figure` what else is typed there: an amount,
a meter, a bus stop, the answer of a puzzle. `record` is what has a number by which it is found: a
request, a case, the name of a user. Right beside the number, wherever it stands in the mail, it
refuses it. Leave out "signing in" and the "user" of a greeting; "request to sign in" belongs into
`account`. `renew` says that a password is to be a new one ("new", "reset", "choose"): without such
a word a sentence that asks for a number and a password means the name of a user, so write no form
that means "the password you chose". `threat` is what a mail says that frightens its reader into a
click ("will be closed", "unusual activity"): it gets no button to confirm. `*` is any ending, and
`(confirm|verify) (email|e-mail)` holds a choice in each pair of brackets. Only in `threat`,
`purchase`, `confirm` and `confirm_address` may a `*` stand before another word.

- Write every form that stands in a mail: Czech "kód", "kódem", "kódu". `code` takes no `*`, because
  "kod*" would also find "kodeks".
- `other`, `pickup`, `till`, `discount`, `lasting`, `told` and `access` are asked only in the
  languages that name the code. "Врати" is a door in Bulgarian and "go back" in Macedonian.
- `other` counts beside the name of the code ("order code"). Leave out a bank, which signs people in.
- Every language needs all of these lists: a missing word in `code` costs a button, a missing one in
  `other`, `pickup`, `till` or `discount` offers the number of an order as a code.
- A Turkish word that begins with "i" is written with "İ" as well.

These tables serve mail in every language, because a notice or a code may come
in one that nobody expected. Keep words out that mean something else elsewhere: "till" is
"to" in Swedish, "door" is "by" in Dutch, "god" is "good" in Danish. Take a phrase instead, such as
"at the till". The lists `common` of the other languages show what is frequent there.

`trust = "full"` needs a phrase list for every topic except `renews_itself`,
`called_off`, `takes_effect`, `granted`, `by_after`, `sign_in`, `not_you`, `was_you`, `if_not`,
`missing_goods` and `exposed`. The check names what is missing.

## Notation

| Sign | Meaning |
|---|---|
| `word` | this word |
| `word*` | words that begin so |
| `*word` | words that end so and are longer: `*konto` finds "Kundenkonto" and not "Konto" |
| `stem<name>` | the stem with each ending of the list `name` in `[endings]`; `""` is the stem alone |
| `a b` | two words side by side |
| `~` | up to four words between |
| `~~` | up to nine words between |
| `(a\|b c)` | one of them |
| `x?` | may be missing; `(a\|b)?` too |
| `{name}` | one entry of the list `name` in `[sets]` |
| `^` | the beginning of a sentence |
| `$` | the end of a sentence: Finnish "velkaa ei ole $" is not "velkaa ei ole maksettu" |

- A phrase never crosses the end of a sentence. In `not_needed`, `disclaimer`,
  `advice`, `offer` and `courtesy` a gap also stops at a comma. In `not_needed`,
  `offer` and `as_asked` it stops at a word of `no`, so that "the bill is *not*
  paid" is never "the bill ~ paid".
- A phrase of `request` or of a list that takes something back counts only in a
  sentence of its own language: "kod" is a code in Czech and "at" in Croatian.
- A phrase cannot begin with a gap. Sets may use other sets, but not in a circle.
- Hyphens and spaces are the same: write `ip adresse` for "IP-Adresse".
- Capitals, accents and apostrophes make no difference: "Können", "können" and
  "konnen" are one word. So are ß and ss, æ and ae, œ and oe, ø and o, ł and l,
  đ and d, þ and th, ı and i, ς and σ. **Always write the correct accents**, the
  tables below need them.
- "l'accès", "dell'account" and "qu'il" are two words, in a pack and in a mail:
  write `l'accès` or `(l|un) accès`.

### Other ways of writing

```toml
# "ueberfaellig" for "überfällig". Each table is one way.
[spelling.without_umlauts]
"ä" = "ae"

# Serbian: the pack is written in Latin letters, this finds Cyrillic ones too.
[spelling.cyrillic]
"lj" = "љ"
"a" = "а"

# Irish and Welsh: what the first letters may turn into.
[initials]
"b" = ["bh", "mb"]
```

The longest key wins, everywhere in the word. `[initials]` looks only at the
first letters and never at `*word`.

### Endings

```toml
[endings]
case = ["", "n", "a", "ssa", "sta", "lla", "lta", "lle", "ksi"]

[sets]
thing = ["tili<case>", "palvelu<case>"]
```

Prefer this to `tili*` when other words begin with the same letters. The article
at the end (bg, mk, ro, sq, da, sv, nb, is) is an ending as well.

## `[words]`: what each list is for

Losses. Each phrase must name the loss and what is lost.

| List | Finds |
|---|---|
| `suspended` | an account, a server, a supply is or will be blocked, cut off, not reachable |
| `closed` | something is or will be deleted, cancelled, given to somebody else |
| `expires` | something runs out |
| `abuse` | complaints about what comes *from* the user: spam, phishing, copyright |
| `legal` | courts, debt collectors, fines, inspections |
| `overdue` | a reminder, an unpaid bill, "we still have not received" |
| `payment_failed` | a card or a debit was refused |

What the reader is asked for.

| List | Finds |
|---|---|
| `demand` | "you must", "we need from you", "otherwise", "is required", "I have to know by" |
| `request` | "please send", imperatives, "could you", also said to a friend |
| `now` | at once, as soon as possible |
| `answer_mail`, `answer_panel` | how to answer: by mail, or only in a form |
| `see_file` | the matter stands in the attachment |
| `points_elsewhere` | "a new document is in your mailbox" |

Whether it concerns the reader.

| List | Finds |
|---|---|
| `core` | the bare words of a loss. With a word of `no` before them they are denied: "was not blocked" |
| `service` | things whose loss matters: account, server, contract |
| `mine` | "your account", "your booking" |
| `other` | things whose blocking or closing is no loss: an attack, a road, a shop, a ticket |
| `locked` | words that are a loss right beside the name of one of the user's own servers |

What takes a warning back.

| List | Finds |
|---|---|
| `not_needed` | "you do not have to", "you need not", "no action required", "you can cancel any time". It takes back the demand behind it, up to the next comma |
| `offer` | help lines and advertising: "if you have questions, write to us", "buy now" |
| `service_question` | questions nobody answers: "Any questions?", "Forgot your password?" |
| `missing_goods` | "Something missing in your parcel?" The next sentence is then an offer. Without this list that sentence is read as a request, and the mail stays in sight |
| `sign_in` | the notice of a new sign-in. Without a word of `alarming` outside "if this was not you", and without money, it sets no date |
| `not_you` | "If this was not you", "if you did not create this key", "Not you?". "Immediately" in the sentence, or behind the question, then names no moment. A loss in it stays one |
| `was_you` | "If this was you, there is nothing to do". One of the next two sentences then asks as in `not_you` if it begins with `if_not` |
| `if_not` | "^ if not", "^ otherwise" |
| `disclaimer` | small print. Takes back the whole sentence |
| `advice` | articles about a danger. Takes back the whole sentence |
| `promise` | what the *sender* will do: "we reply within 24 hours" |
| `as_asked` | the user ordered it: "we confirm your cancellation" |
| `renews_itself` | "renews automatically" |
| `exposed` | a key, a password or data that strangers can read. The mail then asks for a look. A language without this list has no trust, so such mail stays in Unclear all the same |
| `no_action` | the mail says that nothing has to be done; its faults then do not alert |
| `delivery`, `sale` | where a date without a demand comes from |

Endings and answers of machines. In a partial pack these lists do nothing.

| List | Finds |
|---|---|
| `ended` | "the ticket has been closed" |
| `condition` | words that make an ending no fact: if, will, unless |
| `greeting`, `farewell`, `courtesy` | what may stand beside an ending without meaning anything |
| `receipt`, `receipt_promise` | "we have received your request", "we will reply soon" |
| `automatic_reply` | the title of an automatic answer |
| `automatic_note` | "this is an automatic reply" |
| `absence` | out of office |
| `case_label` | the word before a number: ticket, case, reference |
| `reply_prefix` | "Re", "AW", "Odp" without the colon |
| `in_quote` | "my answers are below in your mail" |

Time. The date itself is found without a list.

| List | Finds |
|---|---|
| `within` | before a span: "within", "in the next" |
| `left` | behind a span: "left", "from receipt" |
| `by` | before a date: "by", "no later than", "due on" |
| `by_after` | behind a date: Turkish `kadar`, Hungarian `előtt` |
| `ends` | before the date of an event: "expires on", "from" |
| `called_off` | days that are no deadline: "on 5 May has been cancelled", "since today", "as of this morning", "to this day" |
| `takes_effect` | "our new terms take effect on". A day beside it is no deadline in a text without a loss, a demand, money or a word of `costs`, if every request there has a word of `look` |
| `granted` | "you have at least 30 days". These days then count, and not the day on which the sender changes something |
| `today`, `tomorrow`, `after_tomorrow` | |
| `day_end`, `week_end`, `month_end`, `year_end` | "end of the month", "close of business" |

A list that must be there and has nothing to say in a language does not exist:
every topic can be said in every language.

## `[tokens]`: single words

One entry is one word; `word*`, `*word` and `stem<name>` work, gaps and spaces
do not. `a|b` belongs together in the lists with a fixed length.

| List | Meaning |
|---|---|
| `weekdays` | exactly 7, Monday first; all cases and short forms: `"montag*\|mo"` |
| `months` | exactly 12 |
| `numbers` | exactly 10, from one to ten, all forms |
| `more_numbers` | above ten: `{ 24 = "vierundzwanzig" }` |
| `tens` | words before a number in two words: "twenty four" |
| `minute`, `hour`, `day`, `week`, `month` | units with all their cases |
| `year` | the word behind a year: Russian "2027 года" |
| `working`, `filler` | what may stand between number and unit: working, calendar, full |
| `no` | words that deny what follows |
| `helper` | words that may stand between a `no` and what it denies: is, been, the |
| `joining` | "and", where the `no` stands late: in "wir brauchen Ersatz und ich komme nicht" it does not deny the need. Only languages whose `not_needed` has a gap before the `no` want it |
| `small` | words that say nothing by themselves |
| `counted` | what a program clears away by the dozen: files, lines, messages. "412 files deleted" is no loss, "your 412 files" is one, and so is any in a mail that asks for something or names a day. Applications are missing, because they may be the user's own |
| `subject` | words after which a verb tells and does not ask, where both look alike: French "il envoie". It may be missing |
| `purpose` | "so that ... is not blocked" is a warning in spite of the "not" |
| `cause` | because of, due to |
| `into` | to, on, from: "access to your account" |
| `at` | before a time: at, by, until |
| `this`, `next` | before a weekday |
| `end` | "end" in "end of January" |
| `ordinal` | what may stand between day and month: st, th, of, "de" |
| `day_mark` | behind a bare day, to say it is one: "the 5th" |
| `bare_day` | before a bare day: "zum 5.", "le 5" |
| `no_weekday` | an ordinary word that is a weekday in another language: French "mon". Before a word it is none |
| `half_to` | "half" where the hour named is still to come: "halb fünf" is 4:30 |
| `half_past` | "half" before the hour that has begun: "half past four" |
| `half_behind` | "half" behind the hour: "cinq heures et *demie*" |
| `hours` | exactly 12, only where a clock names the hours otherwise than `numbers`: Czech "půl *páté*" |
| `numbering` | what may stand between "ticket" and its number: no, nr, id |
| `through` | between two dates or times: to, bis |
| `ago` | behind a span in the past |
| `loose` | before a span that starts no deadline by itself: "in ten minutes" |
| `alarming` | words that say that a sign-in was not the reader, or that more has happened: suspicious, else, stolen, changed |
| `costs` | words that say that new terms may cost more or give less: price, fee, rise, paid, longer |
| `look` | words of a request that asks for no more than a look: review, read, check |
| `linking` | "and" between two halves of a sentence: "issued today *and* valid until 1 March", "failed in 3 hours *and* 12 minutes" |
| `lasted` | for something that is over, up to two words before a span or right behind minutes and hours: "failed *in* 3 minutes" says how long it took. Words that also stand in a threat are missing: "will be cancelled in 3 days" |
| `not_by` | before a span that is an amount: "overdue *by* 30 days" |
| `price` | before a unit that is a price: "500 Kč *za* hodinu" |
| `leads_to_day` | "do dne 5. 1." leads to a date and is no span of a day |
| `by_endings` | an ending glued to a date that means "by": Hungarian "15-ig" |
| `noon`, `before_noon`, `after_noon` | noon, am, pm |
| `abbreviations` | words whose full stop ends no sentence, without the last stop |
| `alarm` | the states of monitors, in capitals at the start of a line: "[KRITISCH]" |
