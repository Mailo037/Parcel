# Parcel

All your mailboxes in one calm place.

- **One inbox for everything.** Connect Gmail, Outlook, iCloud, Proton Mail, GMX, your own domain and every other mailbox that speaks IMAP. Their mail arrives in one shared inbox.
- **Always clear where a mail belongs.** Every mailbox has its own stamp and colour. Pick one to see only its mail.
- **Write from every address.** Pick the mailbox that a mail leaves from, and see it by its stamp and colour. Answer, forward, attach files, and go on with a draft later.
- **Send it later.** Plan a mail for tomorrow morning or any other time, and change your mind until it leaves. Every mail waits a few seconds, so "Undo" really undoes it. Parcel can remind you when nobody replies.
- **Not now.** Snooze a mail, and it comes back to the top of your inbox when you have time for it.
- **Tidy up in one place.** Read, star, archive and delete, and it happens at your provider too.
- **Private.** Parcel talks directly to your mail providers. Passwords are stored encrypted, on your device or on your own server. Pictures from the web, which can tell a sender that you read the mail, load only when you ask for them, or by themselves if you choose so, but never in spam.
- **Your way.** Light or dark, spacious or compact, in many languages.

Parcel runs on Windows, macOS, Linux, Android, iPhone and iPad, and as a website on your own server. The [latest release](https://github.com/Mailo037/Parcel/releases/latest) has a file for each:

| System          | File                                                                                                                                              |
| --------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| Windows         | `_x64-setup.exe`                                                                                                                                  |
| macOS           | `_universal.dmg`, from macOS 12 on, for Apple silicon and Intel. The first start needs a permission, see [docs/DESKTOP.md](docs/DESKTOP.md#macos) |
| Linux           | `_amd64.AppImage` runs everywhere and updates itself, `.deb` and `.rpm` are packages, see [docs/DESKTOP.md](docs/DESKTOP.md#linux)                |
| Android         | `_universal.apk`                                                                                                                                  |
| iPhone and iPad | `.ipa`, for sideloading: [docs/IOS.md](docs/IOS.md) shows how                                                                                     |

Parcel is being built right now. [CHANGELOG.md](CHANGELOG.md) shows what works already.

## Proton Mail

Proton encrypts mail in a way that other apps cannot read. Parcel uses [Proton Mail Bridge](https://proton.me/mail/bridge) for it, a program by Proton that runs on your computer and needs a paid Proton plan. That is why Proton Mail cannot be connected on a phone.
