# Releasing

1. Branch `release/<version>` from `main`. Set `version` in the `Cargo.toml` of the workspace, run
   `cargo update --workspace`, and turn "Unreleased" in `CHANGELOG.md` into
   `[<version>] - <date>` with its link at the foot and a new empty "Unreleased" above. Put the version into
   every link to a file in `README.md` and `README.ru.md`, buttons and "Download"; the links work
   once the release is published, so tag soon after the merge. Leave the website alone until step 5.
2. After a change of `Cargo.lock` renew the [notices of the libraries](getting-started.md#checks).
3. Push the branch. The workflow [Release](../.github/workflows/release.yml) builds all packages,
   tries them and keeps them as `letter-all`, without publishing anything. Look at the pictures it
   keeps as `picture-*`.
4. Merge into `main`. When CI and Release are green for that commit, tag it:

   ```bash
   git tag -a v<version> -m "Letter <version>"
   git push origin v<version>
   ```

   Or publish a [new release](https://github.com/redstone-md/letter/releases/new) with that tag on
   `main`; the workflow then adds the files and the notes to it.

5. When the release is published and its files can be downloaded, change `VERSION` in
   `site/features/release/release.ts` in a commit of its own on `main`. That publishes the
   [website](../site/README.md#publishing) at once, so before the release its buttons would lead nowhere.

The tag builds everything again and creates a prerelease on GitHub with the section of the
changelog and `SHA256SUMS`. The workflow stops when the tag and `Cargo.toml` disagree, when a
program lacks a part, or when the demo opens no window. On a Mac without Metal the window
cannot be tried, which stands as a warning in the run.

## How the packages are made

| Package | Tool |
|---|---|
| `.deb` | [cargo-deb](https://github.com/kornelski/cargo-deb), settings in `crates/letter-app/Cargo.toml` |
| `Letter.app` | [cargo-bundle](https://github.com/burtonageo/cargo-bundle), settings in the same file; `codesign` and `hdiutil` of macOS do the rest |
| `.zip`, `.tar.gz` | 7-Zip and tar |

[cargo-dist](https://github.com/axodotdev/cargo-dist) would write the whole workflow, but it makes
neither an `.app` nor a `.deb` and has no place for a test of the packed program before it
publishes. cargo-bundle also makes a `.deb`, but with one program only and without finding the
libraries it needs.

Linux packages come from the oldest Ubuntu that GitHub offers, since a program needs at least the
glibc of the system it was built on. macOS packages come from an image with Xcode 16, because the
compiler for Metal is a separate download from Xcode 26 on.
