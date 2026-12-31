# Installing Letter

The [releases](https://github.com/redstone-md/letter/releases) hold these files:

| System | File |
|---|---|
| Windows 10 (1903 or newer) and 11, 64 bit | `letter-<version>-windows-x64.zip` |
| macOS 12 or newer, Apple silicon | `letter-<version>-macos-arm64.dmg` |
| macOS 12 or newer, Intel | `letter-<version>-macos-x64.dmg` |
| Debian 12 or newer, Ubuntu 22.04 or newer, x64 | `letter-<version>-linux-x64.deb` |
| Other Linux with glibc 2.35 or newer, x64 | `letter-<version>-linux-x64.tar.gz` |

Letter is an early version. On Windows and macOS an automatic test opens the demo of each
release; if it does not start for you, please [tell
us](https://github.com/redstone-md/letter/issues).

**The programs are not signed.** A signature that Windows and macOS trust costs money each year,
and Letter has none. Both systems therefore warn, and cannot tell you who made the file. The
checksum tells whether you have the file that stands on the release page: download `SHA256SUMS`
as well and compare.

| System | Command in the folder of the downloads |
|---|---|
| Windows, PowerShell | `Get-FileHash .\letter-*-windows-x64.zip` |
| macOS | `shasum -a 256 letter-*.dmg` |
| Linux | `sha256sum --check --ignore-missing SHA256SUMS` |

## Windows

1. Open the properties of the zip, tick **Unblock** if it is there, and extract all of it to a
   folder such as `C:\Letter`. Keep both programs together.
2. Start `letter.exe`. When SmartScreen shows "Windows protected your PC", choose **More info**
   and **Run anyway**.

Smart App Control in Windows 11, where it is on, lets no unsigned program run and has no
exception for a single one. Then Letter cannot be used there without switching it off for the
whole computer, which we do not advise for Letter alone.

`letter-cli.exe` takes the same commands in a terminal, such as a [dry
run](getting-started.md#dry-run-on-windows).

## macOS

1. Open the disk image and drag Letter into **Applications**.
2. Open Letter. macOS says that it could not verify the program. Press **Done**, not **Move to
   Trash**.
3. Open **System Settings**, **Privacy & Security**, scroll down to the line about Letter and
   press **Open Anyway**. The button is there for about an hour after step 2. On macOS 14 and
   older a right click on Letter and **Open** does the same.

The signature inside is "ad hoc": it shows that the file is whole, and names nobody. After an
update macOS may ask again whether Letter may use its passwords in the keychain, because it takes
the new program for another one.

The commands are in `/Applications/Letter.app/Contents/MacOS`, for example
`/Applications/Letter.app/Contents/MacOS/letter dry-run`.

## Linux

Debian and Ubuntu:

```bash
sudo apt install ./letter-*-linux-x64.deb
```

Elsewhere extract the archive; `README.txt` in it names the libraries it needs and where to put
the files for the menu of the desktop. Drawing needs a Vulkan or OpenGL driver, and passwords
need a Secret Service such as GNOME Keyring or KWallet.

Ubuntu 22.04 without a graphics card, for example in a virtual machine, shows an empty window:
its software driver for Vulkan is too old. Letter works there through OpenGL:

```bash
VK_ICD_FILENAMES=/nonexistent VK_DRIVER_FILES=/nonexistent letter
```

## First steps

`letter --demo` opens invented mail and writes no mail to disk. A [dry
run](getting-started.md#dry-run) tries the rules on your real mail and only reads.
[Connecting a mailbox](getting-started.md#connecting-a-mailbox) comes after that.

## Updating and removing

Letter looks once a day for a newer version and offers it at the lower edge of its window. On
Windows after the setup, and on macOS, one button does the rest; elsewhere it brings the file and
says what to do. [Updates](domains/updates.md) tells what GitHub sees and what is checked. By
hand: close Letter, then replace the programs or install the newer package.

Copy its [folders](configuration.md) before, because an older Letter cannot read the data
of a newer one.

To remove Letter, switch off its start with the computer in the settings, quit it, and delete the
program and these folders. Passwords stand as `md.redstone.letter` in the keychain of the system.
