# Spam filter

A naive Bayes classifier that runs and learns on this computer.

| It learns | From |
|---|---|
| Spam | **Spam** |
| Wanted mail | **Not spam**, **Stay visible**, answering |

Archiving, deleting and starring teach nothing.

- It gives no verdict until it has seen five messages of each kind. Until then
  it relies on the flags that mail servers add, such as `X-Spam-Flag`.
- The user's training outranks the server's flag.
- A verdict names up to five words that it shares with earlier spam.
- A score of `spam.threshold` or more is one reason among others for the place of
  a message, see [attention](attention.md). It never outranks a stated loss, a date or a question, and it moves
  nothing on the server. Only **Spam** and **Not spam** do that.
- Undo of **Spam** or **Not spam** also takes the lesson back.
- Earlier versions moved suspected spam by themselves. Letter says once that it
  has stopped, and drops `spam.move-automatically` from the settings file.
- Delete `spam.toml` to start over.
