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
| Gmail, Google Workspace | Google's page; app password in a build [without a registration](#registering-letter) | yes |
| Outlook.com, Microsoft 365 | Microsoft's page | yes |
| iCloud | App password | yes |
| Seznam Email, Email Profi, `@sreality.cz` | Password; app password with two-step sign-in | yes |
| Yandex, Mail.ru, Fastmail | App password | yes |
| Yahoo, AOL | App password | no |
| Centrum.cz, Atlas.cz, Volny.cz, GMX, WEB.DE, T-Online, o2.pl, Onet, Posteo, Libero | Password | no |

- For other domains Letter tries `imap.` and `smtp.` before the domain. Both can be changed
  under "Servers".
- A build that is registered with Google has one way to every Gmail and Google Workspace mailbox:
  the button "Sign in with Google". Mailboxes that work with an app password go on with it, and
  get the button once their password is refused.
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

- While Letter waits, the form offers "Open the page again", "Copy the link" and "Cancel". "Cancel"
  also works while the mail servers are asked after that.
- The usual errors of Google are told in plain words: `access_denied`, `invalid_client`,
  `admin_policy_enforced`, and access to mail that was not ticked. Google shows some of them only
  on its own page and never sends the browser back, so the form explains them while it waits.
- `access_denied` mostly means that the [project](#google) is in the "Testing" status and the address is
  none of its test users.
- Whoever signs in as another user than the mailbox belongs to is asked to choose again. For a mailbox
  on a company's domain that had an app password or comes from another program, only its user name
  is known, which may be a second address of the same user. Letter then names both, and the same
  user chosen once more is taken.
- Letter asks for access to mail, and for the name and address.
- The lasting token is kept in the system keychain. The short one, valid for about an
  hour, stays in memory.
- After a password change the service may ask to sign in again: the button is next to the
  account on the Accounts page.
- Outlook.com: IMAP must be on under Settings, Mail, Forwarding and IMAP. In a work account
  the administrator decides, and may also have to approve Letter.
- Microsoft files sent mail itself, so it appears after the next synchronisation.

### Opening the page

Every page goes through `shared/web_page.rs`. It takes `http`, `https` and `mailto` addresses only,
and hands them over as an argument of their own, never inside a command line. On Windows Letter
asks the system for the default browser and starts it directly; if that fails, and on the other
systems, the program that the system uses for addresses opens the page. A page that does not open
is told at the lower edge of the window, with its link to copy.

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
   not treat the secret of a desktop program as confidential. Quotes, spaces, `https://` and a
   slash around a pasted value are dropped. An ID that does not end in
   `.apps.googleusercontent.com` is refused; built into a program it counts as missing, and so does
   one without its secret.
4. Under Audience set the publishing status to "In production".

While the project is in the "Testing" status, only its test users get in, 100 at most, and a sign-in
lasts seven days. A public release
needs Google's verification for this scope. Until then Google warns that the app is not verified,
and lets in 100 people at most.

### Using the IDs

Enter them on the account page, or build them in for everyone:

```bash
LETTER_MICROSOFT_CLIENT_ID=<id> LETTER_GOOGLE_CLIENT_ID=<id> LETTER_GOOGLE_CLIENT_SECRET=<secret> cargo build --release
```

The [release workflow](../releasing.md) takes them for Google from the settings of the repository, **Secrets and
variables**, **Actions**: the variable `LETTER_GOOGLE_CLIENT_ID` and the secret
`LETTER_GOOGLE_CLIENT_SECRET`. With them the password fields for Gmail are gone, without them Letter
offers the app password. The workflow stops when only one of them is set or the ID is none of Google.

The built-in ID goes before one of your own in `settings.toml`. That one then only renews the sign-ins
that were made with it.

The password stays for a domain whose mail Google receives but another server keeps: open "Servers",
enter that server, then type the address.

## Import

| Client | Read from | Imported | Passwords |
|---|---|---|---|
| Thunderbird | `prefs.js` of the profile in use | Name, address, IMAP and SMTP servers | yes |
| Mailspring | `config.json` | Name, address, IMAP and SMTP servers | yes |

An empty Letter looks for them by itself during its [setup](welcome.md#the-setup), where a
password that can be read comes along at once. Every ticked mailbox is connected at once; one
whose sign-in fails does not keep the others, and one without a sign-in comes along and is
shown as not read. The first look follows, see `start` in
[configuration](../configuration.md).

Mailboxes that Letter cannot take, such as POP3 or a server without encryption, stand below the
list with the reason. Where both programs know a mailbox, Letter takes it from the one that also
gives its password.

Mailboxes that sign in on the page of their service come without a password, even when the other
program has saved one. One press leads through all of them, one page after another. "Skip"
goes on with the next one. After "Cancel", or ten minutes without an answer, no further page opens,
and the next press begins with the mailboxes that were not tried yet.

## Importing passwords

"Import with passwords" is a separate button. Only when it is pressed does Letter read the
saved passwords of the other program; the scan never touches them. A password that is read
is put straight into the system keychain, never written to a file, a log or a message, and
whatever cannot be read leaves the mailbox with its field open to type.

Mailspring (and other Electron apps) protect their passwords with Chromium's `os_crypt`,
which Letter reads like this:

- **Windows:** `config.json` holds the encrypted keyset; `Local State` next to it holds a
  32-byte key wrapped with DPAPI. Letter unwraps the key (same user and machine only) and
  decrypts the keyset with AES-256-GCM.
- **macOS:** the key is a PBKDF2-HMAC-SHA1 derivation (1003 rounds) of the keychain item
  "Mailspring Safe Storage"; the keyset is AES-128-CBC.
- **Linux:** the real key lives in the desktop keyring under attributes Letter cannot match,
  so only passwords written with Chromium's fallback key (`v10`, "peanuts") can be read.
- Mailspring 1.11 and earlier used keytar; Letter reads that entry on macOS only. Elsewhere such
  a password has to be typed.

Mailspring's OAuth refresh tokens belong to Mailspring's own client registration and are
never taken: such an account needs its own sign-in in Letter.

Thunderbird keeps its passwords in `logins.json` with the key in `key4.db` (NSS), on every
system alike. Letter opens both files read only. A profile with a primary password shows one
field for it; it is used once and not kept.

Both programs may hold another password for sending. Letter then stores two, and each server
only ever gets its own. A password that a server refused is not sent again until it is changed.

The mailboxes stand in the order of the other program, whichever server answers first.
Accounts can be moved up and down on their page.

To support another client, implement `MailClientImporter` in `letter-import`
and add it to `ImportService`. Override `read_secrets` to bring its passwords
over too; the default reads none.
