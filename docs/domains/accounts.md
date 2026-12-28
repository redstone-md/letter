# Accounts and import

An account is an address with an IMAP and an SMTP endpoint. Its id is the
address in lowercase, so adding the same address again replaces it.

## Rules

- An account is saved only after its IMAP server accepted the password or token.
- A password never travels unencrypted, except to a server on this computer.
- `accounts.toml` holds no secrets. They live in Keychain on macOS, Credential
  Manager on Windows and the Secret Service on Linux.
- Removing an account deletes its local mail and password. Mail on the server
  stays.

## Microsoft

Outlook.com, Hotmail and Microsoft 365 refuse passwords. Letter opens Microsoft's
page in the browser instead (OAuth 2.0 with PKCE) and never sees the password. The
browser returns to a port on this computer that is open only during the sign-in.

- For known addresses, such as `@outlook.com`, the form offers this on its own. For a
  work address, press "Microsoft 365".
- Letter asks for IMAP and SMTP access to mail, and for the name and address.
- The lasting token is kept in the system keychain and changes with every use. The
  short one, valid for about an hour, stays in memory.
- After a password change Microsoft may ask to sign in again: the button is next to
  the account in the settings.
- IMAP must be on. In Outlook.com it is under Settings, Mail, Forwarding and IMAP. In a
  work account the administrator decides, and may also have to approve Letter.
- The servers file sent mail themselves, so it appears after the next synchronisation.

### Registering Letter

Microsoft gives every program an application ID. It is public and identifies the
program, not the user. One registration serves all users of a build.

1. Open <https://entra.microsoft.com>, then Entra ID, App registrations, New
   registration. Microsoft may require an Azure account for this.
2. Choose "Any Entra ID Tenant + Personal Microsoft accounts".
3. Under Redirect URI choose the platform "Public client/native (mobile & desktop)" and
   enter `http://localhost`. Letter needs no client secret.
4. Copy the "Application (client) ID".

Enter the ID on the account page, or build it in for everyone:

```bash
LETTER_MICROSOFT_CLIENT_ID=<id> cargo build --release
```

## Import

| Client | Read from | Imported |
|---|---|---|
| Thunderbird | `prefs.js` of the profile in use | Name, address, IMAP and SMTP servers |
| Mailspring | `config.json` | Name, address, IMAP and SMTP servers |

Passwords are not imported: both clients encrypt them for themselves.
Accounts of other kinds, such as POP3, are listed as skipped.

To support another client, implement `MailClientImporter` in `letter-import`
and add it to `ImportService`.
