# Installing Letter

The [releases](https://github.com/redstone-md/letter/releases) hold these files:

| System | File |
|---|---|
| Windows 10 (1903 or newer) and 11, 64 bit | `letter-<version>-windows-x64-setup.exe` |
| The same, without installing | `letter-<version>-windows-x64.zip` |
| macOS 12 or newer, Apple silicon | `letter-<version>-macos-arm64.dmg` |
| macOS 12 or newer, Intel | `letter-<version>-macos-x64.dmg` |
| Debian 12 or newer, Ubuntu 22.04 or newer, x64 | `letter-<version>-linux-x64.deb` |
| Other Linux with glibc 2.35 or newer, x64 | `letter-<version>-linux-x64.tar.gz` |

Letter is an early version. On Windows and macOS an automatic test opens the demo of each
release, and on Windows it also installs, updates and removes it; if it does not start for you, please [tell
us](https://github.com/redstone-md/letter/issues).

**The programs are not signed.** A signature that Windows and macOS trust costs money each year,
and Letter has none. Both systems therefore warn, and cannot tell you who made the file. The
checksum tells whether you have the file that stands on the release page: download `SHA256SUMS`
as well and compare.

| System | Command in the folder of the downloads |
|---|---|
| Windows, PowerShell | `Get-FileHash .\letter-*-windows-x64*` |
| macOS | `shasum -a 256 letter-*.dmg` |
| Linux | `sha256sum --check --ignore-missing SHA256SUMS` |

## Windows

1. Open `letter-<version>-windows-x64-setup.exe`. When SmartScreen shows "Windows protected your
   PC", choose **More info** and **Run anyway**.
2. The first question is for whom to install. "For me only" needs no administrator and puts Letter
   into `%LOCALAPPDATA%\Programs\Letter`.
3. Go through the pages. An icon on the desktop and `letter-cli` in every terminal are boxes that
   you may tick.

The setup asks Letter to close first if it runs. Letter then sends what is on its way, which may
take a minute, and nothing stops it by force. 0.0.1 does not know this question, so the setup asks
you: right click on the icon beside the clock, **Quit**, then **Retry**. A setup for all users that
runs with the password of another administrator does not see your open Letter, so quit it before.

An AI program that reads mail through `letter mcp` loses that connection during an update; start
it again afterwards.

The setup speaks 23 languages: those that both Letter and Inno Setup, which makes it, know. In the
others it is in English.

Smart App Control in Windows 11, where it is on, lets no unsigned program run and has no
exception for a single one. Then Letter cannot be used there without switching it off for the
whole computer, which we do not advise for Letter alone.

**Links to addresses.** The setup offers Letter to Windows as a program for mail and changes
nothing by itself. To write in Letter when you press an address on a page, open the Windows
settings, **Apps**, **Default apps**, **Letter**, and choose it for `MAILTO`.

**Portable.** The zip holds the same programs. Open its properties, tick **Unblock** if it is
there, extract all of it and start `letter.exe`; keep both programs together. It uses the same
mail and settings as an installed Letter, unless
[`LETTER_HOME`](configuration.md#environment-variables) names another folder.

`letter-cli.exe` takes the same commands in a terminal, such as a [dry
run](getting-started.md#dry-run-on-windows).

### Installing without questions

```powershell
.\letter-<version>-windows-x64-setup.exe /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER
```

| Switch | Meaning |
|---|---|
| `/SILENT`, `/VERYSILENT` | Only a bar, or nothing at all |
| `/SUPPRESSMSGBOXES` | No boxes. If Letter does not close, the setup ends with a code other than 0 and changes nothing |
| `/CURRENTUSER`, `/ALLUSERS` | For whom. The second one needs an administrator. An update keeps the choice |
| `/DIR="C:\Letter"` | Another folder |
| `/TASKS="desktopicon,terminal"` | The icon on the desktop, and `letter-cli` in every terminal |
| `/LANG=de` | The language of the setup |
| `/LOG="setup.log"` | Writes down what it does |

After a silent update Letter opens again if it was open. The code is 0 when all went well.
`unins000.exe` in the folder of Letter removes it and takes the first two switches as well. It
leaves mail and settings, unless `/DELETEDATA=1` is there.

## macOS

1. Open the disk image and drag Letter along the arrow into **Applications**.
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

Letter then stands among the programs, and the desktop offers it for links to addresses. There is
no AppImage and no Flatpak: neither has been tried with the graphics driver, the icon beside the
clock and the passwords of a desktop yet.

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
Without `--demo` Letter greets you and helps to [set up your mail](domains/welcome.md). On Windows the
setup starts it at the end.

## Updating and removing

Letter looks once a day for a newer version and offers it at the lower edge of its window. On
Windows after the setup, and on macOS, one button does the rest; elsewhere it brings the file and
says what to do. [Updates](domains/updates.md) tells what GitHub sees and what is checked. By
hand: on Windows open the newer setup; elsewhere quit Letter, then replace the program or install
the newer package.

Copy its [folders](configuration.md) before, because an older Letter cannot read the data
of a newer one.

On Windows remove Letter in the settings, **Apps**, **Installed apps**. Mail, decisions, settings
and passwords stay on the computer unless you tick the box for them. An administrator who removes
a Letter of all users reaches only the data of their own account. Where `LETTER_HOME` names
another folder, the removal deletes no data and does not offer it: run `letter-cli
forget-passwords` and delete that folder yourself. For the portable version, and on
macOS and Linux, switch off its start with the computer in the settings, quit it, and delete the
program and the folders. Passwords stand as `md.redstone.letter` in the keychain of the system;
`letter-cli forget-passwords` deletes them, so run it before you delete the folders.
