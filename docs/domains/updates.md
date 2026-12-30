# Updates

`letter-updates` finds out whether there is a newer Letter and brings its file. It installs
nothing. `packaging/release` holds `letter-release`, which describes and signs a release.

**State:** the crate and the tool are finished and tested against a server on the same computer.
`app/updates.rs` makes the one `Updates` of the window, but only when the program has a built-in
key and `updates.address` is set. No release was published and neither exists yet, so until then
Letter asks nobody and shows nothing about updates.

**In the window:** a question at the bottom of Now asks once whether Letter may look every day,
from the second start on and never right after another question. Until the answer is yes only
the button "Check now" asks. The settings name the address and what its server sees. A download
starts with a button and can be stopped. The complete file is shown in its folder; **nothing
installs it yet**, the user does.

## What is believed

A server only holds files. A file counts when an unbroken line leads to a public key built
into the program:

1. `letter-update.json` describes the newest version. `letter-update.json.minisig` is its
   [minisign](https://jedisct1.github.io/minisign/) signature, which is checked before the text
   is read.
2. The description names each file with its system, size and SHA-256.
3. The file has its name on the disk only when size and SHA-256 are right.

| Refused | Because |
|---|---|
| No signature, one of another key, a changed text | Only the owner of the key makes releases |
| A version or a publishing time below those seen before | A server could serve an old release with a known fault. The limit is kept in `updates/state.toml`; the running version is a limit too |
| An expired description | A server could hide newer versions by never changing |
| One from more than a day ahead | It would be the lower limit for all that follow |
| No file for this system and processor | Letter names the version and offers nothing |
| A description above 256 KiB, a file above 512 MiB or above its stated size | The download stops there |
| Another format or another product | The words may mean something else |
| A redirect to an address without encryption, or more than five | The files are safe by their signature, but what is fetched is nobody's business |

What lies on the disk is not believed either: `known` checks the signature again and `ready`
reads the whole file again.

## Asking

- `ask_daily` asks at most once in 24 hours, and only when `updates.daily` is `true`. The time
  is written down before the question, so a crash or a restart does not ask again. A question
  that failed counts as well.
- When no server could be reached at all, it tries again after an hour: computers wake up
  before their network does.
- `ask_now` is for the button. The daily question waits a day from then.
- `known` gives the last answer without a network.

## What leaves the computer

Nothing before the user agrees. Then, once a day, two requests go to the host of
`updates.address`, for `letter-update.json` and `letter-update.json.minisig`. When the user wants the
new version, a third one asks for its file. A request holds:

- the path of the file. That of the third one contains the version, the system and the processor;
- `user-agent: Letter`, without a version, and `accept: */*`.

No cookie, no identifier, no address of a mailbox. As with every connection, the server sees the
internet address of the computer. A server may redirect to a host of its own choice, as release
pages do; that one sees the same. A proxy set in the system is used.

## Interface for the program

```rust
let Some(keys) = TrustedKeys::built_in()? else { /* no updates in this build */ };
let Some(address) = settings.updates.address else { /* nobody to ask */ };
let updates = Updates::new(Setup {
    source: Arc::new(HttpSource::new(address.parse()?)?),
    clock: Arc::new(SystemClock),
    keys,
    running: Version::parse(env!("CARGO_PKG_VERSION"))?,
    platform: Platform::current(),
    folder: paths.updates_dir(),
});
```

| Call | Use |
|---|---|
| `tidy()` | At the start: removes the file of a version that runs by now |
| `ask_daily(settings.updates.daily)` | Now and then; `None` when it is not time |
| `ask_now()` | "Check now": `UpToDate` or `Newer(offer)` |
| `next_question()` | When to call `ask_daily` again |
| `known()` | The offer after a restart |
| `fetch(&offer, progress)` | Downloads. Dropping the future stops it |
| `ready()` | The file, checked right before it is installed. Never install while the outbox sends or a job runs |

Make one `Updates` for the program that holds `letter.lock`. All calls belong off the interface
thread; the asynchronous ones need Tokio. Everything in `updates_dir` belongs to the crate.

## The description

```json
{
  "format": 1,
  "product": "letter",
  "version": "1.2.0",
  "published": "2027-03-01T09:00:00Z",
  "expires": "2027-05-30T09:00:00Z",
  "notes": { "en": "Finds more.", "ru": "Находит больше." },
  "packages": [
    {
      "system": "windows",
      "architecture": "x86_64",
      "name": "letter-1.2.0-windows-x86_64.zip",
      "size": 48123456,
      "sha256": "64 hexadecimal digits"
    }
  ]
}
```

- Versions follow [SemVer](https://semver.org) without build metadata. `1.2.0-beta.1` is older than
  `1.2.0`. There is one line of releases: what is described as newest is offered to everybody.
- `system` and `architecture` are those of Rust: `windows`, `macos`, `linux`; `x86_64`, `aarch64`.
  One file for each pair.
- `name` is `letter-<version>-<system>-<architecture>.<ending>`. The file lies beside the
  description, so a description cannot send Letter to another server.
- New fields may be added. Programs that are out read only `format` 1, so a new format needs a
  description of the old one beside it until nobody has them.

## Making a release

Nothing here starts by itself: there is no workflow for it, and `letter-release` uploads nothing.

**Once, by the owner:**

1. Make the key on a computer of your own, outside every repository, and give it a password:

   ```bash
   cargo run --release -p letter-release -- new-key --key ~/letter-keys/release.key
   ```

   The tool refuses a place inside a Git repository. Keep a second copy and the password apart
   from each other. **Whoever has both can make every Letter install a program. Without
   them no installed Letter accepts a release again.**
2. Set the public key that it prints as `LETTER_UPDATE_KEYS` in every build that goes out. It is no
   secret.
3. Decide on the address, an `https` folder that always holds the newest release. For releases on
   GitHub that is `https://github.com/<owner>/<repository>/releases/latest/download/`. It becomes
   `updates.address`.

**For each version:**

1. Raise `version` in `Cargo.toml`, close the section in `CHANGELOG.md`, and commit.
2. Build for each system with `LETTER_UPDATE_KEYS` set. Collect the files in an empty folder, each
   named `letter-<version>-<system>-<architecture>.<ending>`. `packaging/windows/build.sh` names its zip
   otherwise, so rename it. Sign them for Windows and macOS before the next step: that changes them.
3. Write the notes as plain text, in English at least.
4. Describe and sign:

   ```bash
   cargo run --release -p letter-release -- describe --key ~/letter-keys/release.key \
       --folder upload --version 1.2.0 --notes en=notes.en.txt --notes ru=notes.ru.txt
   ```
5. Read it as Letter will, with the public key of the builds:

   ```bash
   cargo run --release -p letter-release -- check --folder upload --public-keys RWQ...
   ```
6. Upload the files first, and description and signature last, together. On GitHub, fill a draft and
   publish it: then all of it appears at once.
7. Install the version before, let it find the new one, and look.

**Every 90 days without a new version:** programs refuse an expired description. `renew` makes the same
release valid again; upload the two small files that it changes. `--days` sets another time, up to 365.

**A new key:** build with both public keys, `LETTER_UPDATE_KEYS=old,new`. Sign with the old key until
everybody has such a build, then with the new one.

**A bad release:** publish a higher version. Taking the old one back does nothing, because programs do
not go back.
