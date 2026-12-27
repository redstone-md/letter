# Accounts and import

An account is an address with an IMAP and an SMTP endpoint. Its id is the
address in lowercase, so adding the same address again replaces it.

## Rules

- An account is saved only after its IMAP server accepted the password.
- A password never travels unencrypted, except to a server on this computer.
- `accounts.toml` holds no secrets. They live in Keychain on macOS, Credential
  Manager on Windows and the Secret Service on Linux.
- Removing an account deletes its local mail and password. Mail on the server
  stays.

## Import

| Client | Read from | Imported |
|---|---|---|
| Thunderbird | `prefs.js` of the profile in use | Name, address, IMAP and SMTP servers |
| Mailspring | `config.json` | Name, address, IMAP and SMTP servers |

Passwords are not imported: both clients encrypt them for themselves.
Accounts of other kinds, such as POP3, are listed as skipped.

To support another client, implement `MailClientImporter` in `letter-import`
and add it to `ImportService`.
