# Updates

`letter-updates` finds out whether there is a newer Letter, brings its file and puts it in place.
It asks the public [releases](https://github.com/redstone-md/letter/releases) of the repository;
nobody has to sign in for that. `packaging/release` holds `letter-release`, which can sign a release.

## What the user sees

- Letter asks once a day, for the first time three minutes after the start. "Look for a new version
  every day" in the settings switches that off. "Check now" beside it always asks.
- A line at the lower edge of the window names a newer version, with "What is new", "Later" and
  "Update". It never takes the focus. "Later" is quiet about this version for three days; the settings go
  on showing it. When nobody looks at the window, one notification tells of a version, once and
  not in quiet hours.
- The download shows how far it is and can be stopped. What comes then depends on how Letter came
  onto the computer:

| Installation | What Letter does |
|---|---|
| Setup of Windows | Starts the new setup without a window. The setup asks Letter to end, replaces it and starts it again |
| `Letter.app` | Checks the application in the image, exchanges it for the old one and starts again. Where it may not write, it opens the image and says what to do |
| `.deb` | Opens the package with the installer of the system, which asks for the password |
| `.zip`, `.tar.gz` | Shows the file and says what to do with it |

- Letter does not end for an update while a letter goes out, mails are being changed, or data is
  exported, imported or copied. It says what has to be finished. Drafts are saved before.
- While a version is put in place, Letter takes no other offer. A newer one that comes during a
  download is fetched in its place; when the release was withdrawn, Letter says that it stopped.
- Whoever stays in `Letter.app` because of a letter that cannot be saved finds a "Restart" button. A
  later end is then only an end.
- The first start of the new version says so in one line. When Letter had ended for a version and
  the old one starts again, a line says that the new one could not be put in place.
- `letter --demo` asks nobody.

A daily question that failed is only in the log. A fault is shown to whoever pressed a button.

## What is believed

1. The list of releases comes over HTTPS from `api.github.com`. Drafts do not count, and all others do,
   also prereleases. The highest [SemVer](https://semver.org) whose files are all there is the
   offer. Files arrive over up to an hour; until then Letter names the version and offers nothing.
2. The list gives a size and a SHA-256 for each file, which GitHub measured itself. `SHA256SUMS` of
   the release gives another, which the workflow wrote. Both have to agree.
3. The file has its name on the disk only when size and SHA-256 are right. Right before the
   installation all of it is read again. On Windows the file is held from then on until Letter has
   ended, and nobody can write to it, rename it or delete it.
4. A Letter that was built with `LETTER_UPDATE_KEYS` also wants `SHA256SUMS.minisig`, a
   [minisign](https://jedisct1.github.io/minisign/) signature of `SHA256SUMS` by one of these keys.

| Refused | Because |
|---|---|
| Checksums that disagree, a file that differs | Something was exchanged or broke on the way |
| A version below one that was offered before | It could have a known fault. The limit is kept in `updates/state.toml`; the running version is a limit too |
| A redirect to any host but those of GitHub, one without encryption, more than five | Files come from GitHub or not at all |
| A list above 4 MiB, a file above 512 MiB or above its stated size | The download stops there |
| On macOS: another application, another version, a broken seal | The old one stays |

### What this protects from, and what not

It protects from a broken or a changed download, from a network that listens or changes what it
carries, from a file that was exchanged after its release was made, and from a way back to an old
version.

**It does not protect from somebody who controls the repository on GitHub**, for example with the
stolen account of a maintainer. Whoever can make a release writes the file and both checksums, and
every Letter offers it. Such a person can also hide newer versions, which nobody would notice.
Installing always takes a click, but the click looks the same.

On macOS a program that already runs as the same user could exchange the image between the check and
its use. It gains nothing by that: Letter replaces only what this user may write, so such a program
could change `Letter.app` itself.

A key that lies outside GitHub closes the first gap: with `LETTER_UPDATE_KEYS` in the build a
release without its signature is refused. The published programs have **no** such key today.

## What GitHub learns

Once a day a request for the list goes to `api.github.com`. When there is a newer version, one more
fetches `SHA256SUMS`, and "Update" fetches the file; these go to `github.com`, which leads to
`objects.githubusercontent.com` or `release-assets.githubusercontent.com`. GitHub sees:

- the internet address of the computer and the time, as with every connection;
- `user-agent: Letter`, without a version. The name of the file tells the system and the processor;
- the mark (`ETag`) of the last list, so that it can answer "unchanged".

No account, no cookie, no address of a mailbox. A proxy set in the system is used.

## Asking

- `ask_daily` asks at most once in 24 hours, also over restarts: the time is written down before
  the question. When nobody could be reached, it tries again after an hour, because computers wake
  up before their network does. While a fresh release still lacks files, it asks after two hours.
- GitHub answers 60 questions an hour for one internet address without an account. When it takes no
  more, Letter waits as long as GitHub says, at least an hour.
- `ask_now` is for the button; the daily question waits a day from then.
- `known` gives the last answer without a network.

## Interface for the program

`app/updates.rs` makes the one `Updates` of the window; `session/updates` holds what the window
knows; `updates` draws it.

| Call | Use |
|---|---|
| `note_start()` | First of all: tells once that this version took the place of another, or that a version did not come although Letter had ended for it |
| `tidy()` | At the start: removes the file of a version that runs by now |
| `ask_daily(settings.updates.daily)` | Now and then; `None` when it is not time |
| `ask_now()` | "Check now": `UpToDate` or `Newer(offer)` |
| `known()` | The offer after a restart, and until when it was put off |
| `put_off(version)`, `may_announce(version)` | "Later", and the one notification |
| `fetch(&offer, progress)` | Downloads. Dropping the future stops it |
| `ready()` | The file that waits, checked |
| `hold()` | The same file, checked and held for the installation. Writes down that Letter may end for it |
| `install(&held, installation)` | Blocks. Says whether to end, to start again, or to open or show the file |
| `give_up_placing()` | It failed while Letter still ran, so the next start tells nothing |

All calls belong off the interface thread; the asynchronous ones need Tokio. `install` needs a thread
outside Tokio (`Updater::place`): the setup waits for the end of Letter, and Letter ends only after the
threads of Tokio. Everything in
`updates_dir` belongs to the crate.

The setup is started with `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS`. It calls
`letter quit` and starts Letter again only when it was running, so Letter waits to be asked. A setup that
fails after that has nobody to tell, so the next start of Letter tells it. A folder with `unins000.exe` beside the program counts as installed by the setup.

## Trying it

`LETTER_UPDATE_SERVER=http://127.0.0.1:8000/owner/name` names a server on the same computer that
speaks like GitHub. No other address is taken. It answers three paths:

- `/repos/owner/name/releases` with the JSON of the
  [releases API](https://docs.github.com/en/rest/releases/releases#list-releases);
- `/owner/name/releases/download/v<version>/SHA256SUMS`, and the same with the name of the file.

## Making a release

[Releasing](../releasing.md) is all it takes: Letter reads the names that the workflow gives its files.
**Never exchange the files of a published release.** A bad one is answered with a higher version;
taking it back does nothing, because programs do not go back.

### Signing, when there is a key

1. Make the key on a computer of your own, outside every repository, and give it a password. Keep
   a second copy and the password apart from each other.

   ```bash
   cargo run --release -p letter-release -- new-key --key ~/letter-keys/release.key
   ```
2. Set the public key that it prints as `LETTER_UPDATE_KEYS` in every build that goes out. **From then
   on these programs accept no release without a signature**, so this cannot be forgotten.
3. For each version, download the files of the release into an empty folder, sign, check, and upload
   `SHA256SUMS.minisig` to the release:

   ```bash
   cargo run --release -p letter-release -- sign --key ~/letter-keys/release.key --folder upload
   cargo run --release -p letter-release -- check --folder upload --public-keys RWQ...
   ```

   Compare the files with your own build before: a signature says that they are yours. Until it is
   there Letter offers nothing.

**A new key:** build with both public keys, `LETTER_UPDATE_KEYS=old,new`. Sign with the old key until
everybody has such a build, then with the new one.
