# Spam filter

A naive Bayes classifier that runs and learns on this computer.

| It learns | From |
|---|---|
| Spam | **Spam** |
| Wanted mail | **Not spam**, answering, starring, archiving |

- It gives no verdict until it has seen five messages of each kind. Until then
  it relies on the flags that mail servers add, such as `X-Spam-Flag`.
- The user's training outranks the server's flag.
- A verdict names up to five words that it shares with earlier spam.
- New inbox messages that score `spam.threshold` or more are moved to the spam
  folder if `spam.move-automatically` is on.
- Delete `spam.toml` to start over.
