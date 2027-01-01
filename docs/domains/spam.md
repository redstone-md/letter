# Spam

Letter knows spam by its signs from the first day, and learns on this computer from what you mark.
It moves nothing on the server by itself. Only **Spam** and **Not spam** do that.

## Signs

Each sign is weak alone. Mail stands under Spam when its points reach four and come from at least two
of the three families.

| Family | Sign | Points |
|---|---|---|
| Address | written to somebody else: no address of yours, of the sender or of a list in To and Cc | 2 |
| | no recipient named: "Recipients" with the address of the sender | 2 |
| | the sender's address is a row of chance letters ("uqlyvfxx"), at a domain of its own | 3 |
| | an odd row of letters, or chance letters of a firm with its name in the domain or of a relay | 1 |
| | answers go to another address; the sender uses your address or domain as a name | 1 each |
| | a business offer from a free mail provider | 2 |
| Build | almost only pictures with links; links lead to another site | 1 each |
| | any link, in mail from a row of chance letters | 1 |
| | words with a question mark for a letter; a crypto wallet; a file that opens a page or a program | 1 each |
| Content | what it offers or threatens: gifts of money, prizes, inheritances, blackmail, medicine, dates, gambling, a trap for your mailbox | 3 |
| | loans without checks, easy profit, places in search results | 2 |
| | parcel fees, bills, adverts | 1 |
| | the name or the subject of a mail that you marked | 3 |
| | words of earlier spam | 1 |

- Of the content only the strongest sign counts: many words prove no more than one.
- Without an offer, the mail has to be written to somebody else, come from a row of chance letters
  with a link, a picture or a wallet, or be written to nobody in letters that were lost.
- An advert with nothing worse than an address that is not yours stays in Unclear. You may have given
  that address up long ago.
- The offers are phrases in 39 languages, in `words/spam/` of `letter-attention`. Every list is looked
  up in every mail, whatever its language.
- Why a mail stands under Spam says which signs it has.

Signs never beat what you said or did. Mail stays in sight when you know the sender, when it answers
you, when you called the sender wanted, when it reports that a mail of yours came back, and when it
names a server or an address of yours. Spam rings never and opens no case. A case that older rules
opened for spam goes, if you never touched it.

An address counts as yours when you entered it, and also when somebody you know wrote to it alone and
the mail came here. That is how Letter learns of an old mailbox that sends everything on.

## Learning

| It learns | From |
|---|---|
| Spam | **Spam** |
| Wanted mail | **Not spam**, **Stay visible**, answering |

Archiving, deleting and starring teach nothing.

- **One mark catches the campaign.** The name of the sender (from eight letters) and the subject (from
  three words, numbers left out) of what you mark are remembered, the last 500. Such mail from any
  address needs only one sign of another family. What waits already is judged again at once.
- **Words** are weighed by a naive Bayes classifier. It gives no verdict until it has seen five messages
  of each kind, and names up to five words that it shares with earlier spam.
- Words alone put nothing under Spam, because honest mail about money and prizes has the same ones.
  A score of `spam.threshold` or more needs a sign of the address or the build beside it. It never
  outranks a stated loss, a date or a question.
- Flags of mail servers, such as `X-Spam-Flag`, count by themselves. Your training outranks them.
- Undo of **Spam** or **Not spam** also takes the lesson back, and the mail that followed it.
- Earlier versions moved suspected spam by themselves. Letter says once that it
  has stopped, and drops `spam.move-automatically` from the settings file.
- Delete `spam.toml` to start over.

## What it does not catch

- Fraud in the name of a bank, an office or your boss that looks like a real letter, and sales mail of
  real firms. Such mail stands in Unclear.
- An offer from an ordinary address, to you alone, with nothing else odd about it.
- The phrases of 27 languages were not read by native speakers.
