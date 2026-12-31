# Accounts and import

An account is an address with an IMAP and an SMTP endpoint. Its id is the
address in lowercase, so adding the same address again replaces it.

## Rules

- An account is saved only after its IMAP server accepted the password or token.
- The SMTP server is asked as well, within 10 seconds each for the connection and the login.
  If it refuses, the mailbox is connected all the same, and the Accounts page says that it
  cannot send. Microsoft accounts are not asked.
- A password never travels unencrypted, except to a server on this computer.
- `accounts.toml` holds no secrets. They live in Keychain on macOS, Credential
  Manager on Windows and the Secret Service on Linux.
- Removing an account deletes its local mail and password. Mail on the server
  stays.

## Mail services

Letter fills in the servers for these services. A company domain is recognised by its
MX record, for which Letter asks the DNS server of the computer.

| Service | Sign-in | Company domains |
|---|---|---|
| Gmail, Google Workspace | App password or Google's page | yes |
| Outlook.com, Microsoft 365 | Microsoft's page | yes |
| iCloud | App password | yes |
| Seznam Email, Email Profi, `@sreality.cz` | Password; app password with two-step sign-in | yes |
| Yandex, Mail.ru, Fastmail | App password | yes |
| Yahoo, AOL | App password | no |
| Centrum.cz, Atlas.cz, Volny.cz, GMX, WEB.DE, T-Online, o2.pl, Onet, Posteo, Libero | Password | no |

- For other domains Letter tries `imap.` and `smtp.` before the domain. Both can be changed
  under "Servers".
- When a service wants an app password, the form says so and opens the page that creates it.
- Seznam offers OAuth for mail only to selected partners, and Apple offers none, so these
  use passwords.
- Sreality itself has no mailboxes for its users: they sign in there with another address.

The list is in `crates/letter-accounts/src/domain/provider/known.rs`.

### User names

Most services take the whole address as the user name. The provider table holds the forms
that a service takes, the likeliest first:

| Service | IMAP | SMTP |
|---|---|---|
| iCloud ([Apple](https://support.apple.com/102525)) | the part before the @, then the address | the address |
| Yandex | the address, then the part before the @ | the same |
| All others | the address | the address |

- A name that the user typed, that another program brought along or that worked before goes first.
- The next name is tried only after the server refused the login, never after a broken
  connection, and never more than two names: services lock accounts. A server that asks for an
  app password gets no second try.
- The name that worked is saved. Both names can be changed under "Servers".
- iCloud lets users of an own domain in only with their address at `@icloud.com`. The form asks
  for it. The part before the @ of the own domain is never tried, because it may be the name of
  somebody else.

### Passwords

White space, line ends and invisible characters around a password are dropped. Spaces inside
are dropped only for Google, which shows its app passwords in groups.

### When a login is refused

The form shows under the password what to check for this service, in order, with its help page.
The words of the server stand behind "Details"; the password is removed from them, should the
server repeat it.

`MailProvider::guide` holds these checks and the steps to an app password, as keys of the texts
in `locales/<language>/services.<language>.yml`:

```rust
if let Some(guide) = MailProvider::of_address(address).and_then(|service| service.guide) {
    for step in guide.steps {
        show(t!(step.text), step.link);
    }
}
```

## Sign-in in the browser

Google and Microsoft ask for the password on their own page (OAuth 2.0 with PKCE), so
Letter never sees it. The browser returns to a port on this computer that is open only
during the sign-in.

- Letter asks for access to mail, and for the name and address.
- The lasting token is kept in the system keychain. The short one, valid for about an
  hour, stays in memory.
- After a password change the service may ask to sign in again: the button is next to the
  account on the Accounts page.
- Outlook.com: IMAP must be on under Settings, Mail, Forwarding and IMAP. In a work account
  the administrator decides, and may also have to approve Letter.
- Microsoft files sent mail itself, so it appears after the next synchronisation.

## Registering Letter

Both services give every program a client ID. It identifies the program, not the user, and
one registration serves all users of a build.

### Microsoft

1. Open <https://entra.microsoft.com>, then Entra ID, App registrations, New
   registration. Microsoft may require an Azure account for this.
2. Choose "Any Entra ID Tenant + Personal Microsoft accounts".
3. Under Redirect URI choose the platform "Public client/native (mobile & desktop)" and
   enter `http://localhost`. Letter needs no client secret.
4. Copy the "Application (client) ID".

### Google

1. Create a project at <https://console.cloud.google.com> and enable the Gmail API.
2. Set up the consent screen for external users and add the scope
   `https://mail.google.com/`.
3. Under Clients create one of the type "Desktop app". Copy its ID and secret. Google does
   not treat the secret of a desktop program as confidential.

While the project is in the "Testing" status, a sign-in lasts seven days. A public release
needs Google's verification for this scope. An app password has neither limit.

### Using the IDs

Enter them on the account page, or build them in for everyone:

```bash
LETTER_MICROSOFT_CLIENT_ID=<id> LETTER_GOOGLE_CLIENT_ID=<id> LETTER_GOOGLE_CLIENT_SECRET=<secret> cargo build --release
```

## Import

| Client | Read from | Imported |
|---|---|---|
| Thunderbird | `prefs.js` of the profile in use | Name, address, IMAP and SMTP servers |
| Mailspring | `config.json` | Name, address, IMAP and SMTP servers |

An empty Letter looks for them by itself. Every ticked mailbox is connected at once; one
whose sign-in fails does not keep the others, and one without a sign-in comes along and is
shown as not read. The first look follows, see `start` in
[configuration](../configuration.md).

Passwords are not imported: both clients encrypt them for themselves.
Accounts of other kinds, such as POP3, are listed as skipped.

The mailboxes stand in the order of the other program, whichever server answers first.
Accounts can be moved up and down on their page.

To support another client, implement `MailClientImporter` in `letter-import`
and add it to `ImportService`.
