# Spam

Letter knows spam by its signs from the first day, and learns on this computer from what you mark.
Important mail comes first: when in doubt, mail stands in Unclear and not under Spam.
It moves nothing on the server by itself. Only **Spam** and **Not spam** do that.

## Signs

No sign is enough alone, because honest mail has every one of them. These together put the mail of a
sender you do not know under Spam:

| What stands together | Example |
|---|---|
| The sender's address is a row of chance letters ("uqlyvfxx"), and the mail is almost only pictures with links, or has a wallet, an offer, or words or the name of spam that you marked | a shop under a new domain every week |
| The same with any link, when the letters can be no abbreviation: they hold a Q or an X | "xkvzqw@…" |
| Written to somebody else, almost only pictures with links, and the name of the sender has nothing to do with the address | "Premium KnifeSet <info@some-panel.example>" |
| Written to somebody else or to nobody ("Recipients" with the address of the sender), a grave offer, and answers that go elsewhere, only pictures, or a wallet. To nobody: also from a free mail provider | an investor gives away a million |
| Written to nobody, a bill and an attached web page or program | |
| A gift of money or an inheritance, and answers that go elsewhere | |
| Your address or domain as the name of a stranger, and blackmail with a wallet, or a trap for your mailbox whose links lead elsewhere | "your mailbox support" |
| The name or the subject of spam that you marked, and almost only pictures with links | the next mail of the campaign |

- **Grave offers** are gifts of money, prizes, inheritances, loans without checks, easy profit, blackmail,
  medicine, dates, gambling, places in search results, and traps for your mailbox. Parcel fees, bills
  and adverts are not: they count only beside a row of chance letters.
- **Some signs decide nothing** and only help to explain: links to another site, lost letters, a free
  mailbox, an attached page. Clinics and hotels link to their booking service, old programs lose
  letters, and an aunt with a free mailbox may well write about an inheritance.
- Initials such as "khsjmk" are no chance letters. Odd addresses of firms that write under their
  name, and rare names with a Q or an X, count as such only for pictures written to somebody else.
- Who answers from home under his own name does not count as answering elsewhere.
- The offers are phrases in 39 languages, in `words/spam/` of `letter-attention`. Every list is looked
  up in every mail, whatever its language.
- Why a mail stands under Spam says which signs it has.

Signs never beat what you said or did. Mail stays in sight when you know the sender, when it answers
you, when you called the sender wanted, when it reports that a mail of yours came back, and when it
names a server or an address of yours. Spam rings never and opens no case. A case that older rules
opened for spam goes, if you never touched it and never decided about its sender or text.

Somebody you know whose mail threatens with a wallet or sets a trap for your mailbox keeps his case,
because his account may be in other hands. The case names these signs.

An address counts as yours when you entered it, and also when two people you know wrote to it alone
and the mail came here. That is how Letter learns of an old mailbox that sends everything on.

## Learning

| It learns | From |
|---|---|
| Spam | **Spam** |
| Wanted mail | **Not spam**, **Stay visible**, answering |

Archiving, deleting and starring teach nothing.

- **Not spam speaks for the sender.** The mail of this address stays in sight from then on, also what
  lay under Spam already. **Stay visible** does the same when the mail had a sign of spam. In the spam
  folder of the server this needs a confirmed sender. A later **Spam** takes it back.
- **One mark catches the campaign.** The name of the sender (from eight letters) and the subject (from
  three words, numbers left out) of what you mark are remembered, the last 500. They count only beside
  pictures with links or a row of chance letters, because strangers share names and subjects. What
  waits in Unclear is judged again at once.
- **A form on a web site** sends the words of everybody from one address. When answers go elsewhere,
  **Spam** reaches mail like this one and not the address.
- **Words** are weighed by a naive Bayes classifier. It gives no verdict until it has seen five messages
  of each kind, and names up to five words that it shares with earlier spam.
- Words alone put nothing under Spam, because honest mail of the same trade has them. A score of
  `spam.threshold` or more needs a row of chance letters, no named recipient, or almost only pictures
  beside it. It never outranks a stated loss, a date or a question.
- Flags of mail servers, such as `X-Spam-Flag`, count by themselves. Your training outranks them.
- Undo of **Spam** or **Not spam** also takes the lesson back, and the mail that followed it.
- Earlier versions moved suspected spam by themselves. Letter says once that it
  has stopped, and drops `spam.move-automatically` from the settings file.
- Delete `spam.toml` to start over.

## What it does not catch

All of this stands in Unclear and joins the digest.

- Spam to you alone from an address that looks like any other, whatever it offers.
- Fraud in the name of a bank, an office or your boss that looks like a real letter, and sales mail of
  real firms.
- Shop spam for somebody else under a name that stands in its domain too.
- Offers in quoted or forwarded text, behind 20,000 letters of other text, or in look-alike letters of
  another alphabet.
- The phrases of 27 languages were not read by native speakers.
