# The apps for macOS and Linux

They are the Windows app in the window frame of their system. `native/tauri.macos.conf.json` and `native/tauri.linux.conf.json` say what is built.

## macOS

One disk image for Macs with Apple silicon and with Intel, from macOS 12 on. Open it and drag Parcel into "Applications".

Parcel has no certificate from Apple, so macOS stops the first start. Open System Settings, Privacy & Security, and choose "Open Anyway" beside the line about Parcel. This is needed once.

The key of the passwords lies in the keychain. It knows an app by its signature, and without a certificate every version has another one. So after an update macOS may ask whether Parcel may use its entry `app.parcel.mail`. Choose "Always Allow". After a "Deny", Parcel cannot open its passwords and says so. Start it again to be asked once more.

"Install" for a new version ends Parcel and opens the disk image. Drag the new Parcel over the old one.

## Linux

| File        | For                                                                                   |
| ----------- | ------------------------------------------------------------------------------------- |
| `.AppImage` | Every system from about 2022 on. Make it executable and start it. It updates itself   |
| `.deb`      | Debian 12, Ubuntu 22.04 and what is made from them: `sudo apt install ./Parcel_*.deb` |
| `.rpm`      | Fedora and openSUSE: `sudo dnf install ./Parcel-*.rpm`                                |

All are for x86-64. A package that was installed with `.deb` or `.rpm` belongs to the system, so Parcel does not replace it: get the new one from the releases.

"Restart and update" puts the new AppImage in the place of the old one, under the same name. That folder has to be writable.

The key of the passwords lies in the Secret Service, such as GNOME Keyring or KWallet. Where there is none, it lies in `vault.key` beside the vault.

## Where Parcel keeps things

| What                                                     | macOS                                           | Linux                            |
| -------------------------------------------------------- | ----------------------------------------------- | -------------------------------- |
| Mail (`parcel.db`) and the encrypted passwords (`vault`) | `~/Library/Application Support/app.parcel.mail` | `~/.local/share/app.parcel.mail` |

## Building

On each system `npx tauri build` makes its files in `target/release/bundle`. For both kinds of Mac add `--target universal-apple-darwin`. Linux needs `libwebkit2gtk-4.1-dev`, `librsvg2-dev`, `patchelf` and `rpm`.

`desktop.yml` builds both for every pull request, starts them and keeps the files as `linux-packages` and `macos-image`, and a picture of each.
