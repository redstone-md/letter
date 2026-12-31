# Releasing

1. Branch `release/<version>` from `main`. Set `version` in the `Cargo.toml` of the workspace, run
   `cargo update --workspace`, and turn "Unreleased" in `CHANGELOG.md` into
   `[<version>] - <date>` with its link at the foot and a new empty "Unreleased" above. Put the version into
   every link to a file in `README.md` and `README.ru.md`, buttons and "Download"; the links work
   once the release is published, about an hour after the merge. Leave the website alone until step 6.
2. After a change of `Cargo.lock` renew the [notices of the libraries](getting-started.md#checks).
3. Look at the project of Letter in the [Google console](https://console.cloud.google.com): its publishing
   status has to be "In production", or everybody who is to sign in has to be among the test
   users. Otherwise Google turns people away with `access_denied`, and this build offers them no other way.
   The ID and its secret are [settings of the repository](domains/accounts.md#using-the-ids).
4. Push the branch. The workflow [Release](../.github/workflows/release.yml) builds all packages,
   tries them and keeps them as `letter-all`, without publishing anything. Look at the pictures it
   keeps as `picture-*`.
5. Merge into `main`. The same workflow sees that the version in `Cargo.toml` has no release yet,
   builds and tries everything again and publishes it with the tag `v<version>` on that commit. So a
   new version number belongs on `main` only together with the wish to publish it. Pushing a tag
   `v<version>`, or a [new release](https://github.com/redstone-md/letter/releases/new) with that tag,
   does the same.
6. When the release is published and its files can be downloaded, change `VERSION` in
   `site/features/release/release.ts` in a commit of its own on `main`. That publishes the
   [website](../site/README.md#publishing) at once, so before the release its buttons would lead nowhere.
   Once, for 0.0.2, the same commit also gives Windows its setup: `FILES.windows` ends in
   `windows-x64-setup.exe`, the zip becomes a second file, and the steps and drawings for Windows
   (`download.json` in each language, `dialogs.tsx`) tell of the setup in place of **Extract All**.

What is published is a prerelease on GitHub with the section of the changelog and `SHA256SUMS`. The
workflow stops when the tag and `Cargo.toml` disagree, when only one of the ID and the secret for
Google is set or the ID is none of Google, when a program lacks a part, when a helper does not
translate, or when the demo opens no window. On a Mac without Metal the window
cannot be tried, which stands as a warning in the run.

Every Letter that runs [offers the new version](domains/updates.md) within a day, as soon as its
file and `SHA256SUMS` are there. It looks for the names that the workflow gives. Never exchange
the files of a published release; make a higher version.

## How the packages are made

| Package | Tool |
|---|---|
| `.deb` | [cargo-deb](https://github.com/kornelski/cargo-deb), settings in `crates/letter-app/Cargo.toml` |
| `Letter.app` | [cargo-bundle](https://github.com/burtonageo/cargo-bundle), settings in the same file; `codesign` of macOS signs it without a name |
| `.dmg` | [dmgbuild](https://github.com/dmgbuild/dmgbuild), with the window in `packaging/macos/window.py` |
| `-setup.exe` | [Inno Setup](https://jrsoftware.org/isinfo.php), with `packaging/windows/setup.iss` |
| `.zip`, `.tar.gz` | 7-Zip and tar |

The runners bring an older Inno Setup. `packaging/windows/setup.sh` fetches 7.1.1 and checks its
hash, because only 7 makes a 64-bit setup that follows the dark mode. `packaging/art/build.py` draws
the pictures of the setup and of the disk image; run it again after a change of the banner.

[cargo-dist](https://github.com/axodotdev/cargo-dist) would write the whole workflow, but it makes
neither an `.app` nor a `.deb` and has no place for a test of the packed program before it
publishes. cargo-bundle also makes a `.deb`, but with one program only and without finding the
libraries it needs.

Linux packages come from the oldest Ubuntu that GitHub offers, since a program needs at least the
glibc of the system it was built on. macOS packages come from an image with Xcode 16, because the
compiler for Metal is a separate download from Xcode 26 on.

## Signing

Nothing is signed with a name yet, so SmartScreen and Gatekeeper warn. Looked up in December 2026:

| Way | Price | What speaks for and against it |
|---|---|---|
| [SignPath Foundation](https://signpath.org/terms) | free for open source | The publisher in Windows is "SignPath Foundation". It decides whom it takes, and also looks at the reputation of the project |
| Microsoft Store, as MSIX | [free](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options) | Microsoft signs, and nobody sees a warning. It needs a package of another kind, which Letter does not have |
| [Certum Open Source](https://shop.certum.eu/code-signing.html) | about 49 euros a year in the cloud, before tax | For a person, whose own name becomes the publisher |
| [Azure Artifact Signing](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options) | about 10 dollars a month | Organisations in the USA, Canada, the EU and the United Kingdom; persons only in the USA and Canada |
| [Apple Developer Program](https://developer.apple.com/support/fee-waiver/) | 99 dollars a year | The only way past the warning of macOS. Apple waives the price for registered non-profits, schools and authorities, not for persons |

A signature does not end the warning of SmartScreen at once: since 2024 every kind of certificate
[earns its reputation](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)
with downloads. An unsigned file starts from nothing with each version, a signed one does not.

The way to begin with is SignPath Foundation. Letter has an accepted licence, public sources and a
build by GitHub from the sources. What only the owner can do:

1. Switch on two-factor sign-in on GitHub, for everybody who may write to the repository.
2. Add a section "Code signing policy" to `README.md`: "Free code signing provided by SignPath.io,
   certificate by SignPath Foundation", who writes, reviews and approves, and a link to a page
   about privacy. Write it only once the project is accepted, except for the privacy page.
3. Apply at [signpath.org/apply](https://signpath.org/apply) with the address of the repository and of
   a published release.
4. After the answer, create the project in SignPath, install its app for GitHub, and store the
   token as the secret `SIGNPATH_API_TOKEN`.
5. Then the workflow changes: `letter.exe`, `letter-cli.exe` and `letter-translator.exe` are signed
   between "Build the fast translator" and "Pack for Windows", and the setup after it. Each release
   waits until a person approves it in SignPath.
