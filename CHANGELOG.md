# Changelog

## Unreleased

- Updates are signed. Parcel checks the signature before it fetches a new version, and refuses a file that somebody else put into the release.
- Every release has one file with the hashes of all the others, `SHA256SUMS.txt`, to check a download by hand.

## 0.3.0 - 2027-01-01

- Parcel for macOS, in one app for Apple silicon and Intel. It has no certificate from Apple, so the first start needs a permission. [docs/DESKTOP.md](docs/DESKTOP.md) shows where.
- Parcel for Linux, as an AppImage that updates itself and as packages for Debian, Ubuntu, Fedora and openSUSE.
- Parcel for iPhone and iPad, with the same interface as on Android. The IPA of a release is unsigned, so that you can sideload it with AltStore, SideStore, Sideloadly or another tool. Passwords lie in the Keychain, or in an encrypted file when the sideload tool signs without it. The sign-in pages of Google and Microsoft open above Parcel. On an iPad, list and mail stand side by side, with larger text and buttons. New mail can arrive while Parcel is closed, whenever iOS gives it time, and a tap on a notification opens it. [docs/IOS.md](docs/IOS.md) shows how to install it.
- On a wide screen, the list takes the whole width while no mail is open. Before, an empty panel stood beside it.
- Tablets with Android get the larger text and buttons too.
- When Parcel cannot start its mail engine, the inbox says why and offers to try again. Before, it stayed empty after a short message.

## 0.2.3 - 2026-12-31

- In the apps for Windows and Android a PDF from a mail opens in the app of the system for PDFs: from the menu of the file, or from the message after saving it. Other kinds of files do not open this way, so that a program from a stranger is never one tap away.
- A new setting loads pictures from the web by themselves. Mail in spam still waits for a click, because a loaded picture tells the sender that the mail was opened.
- The message after saving a picture or a text file from a mail has a button that shows it.

## 0.2.2 - 2026-12-31

- Files that came with a mail open inside Parcel too: a tap on a picture or a text file shows it, with zoom and a button to save it, and pictures show a small preview in their tile. Other files are saved as before. The menu of a file offers to show it.
- On the website, attached pictures now show in the viewer and as previews. Its security rules had kept them out in 0.2.1.

## 0.2.1 - 2026-12-31

- A file attached to a new mail opens with a tap: pictures and text files show right in Parcel. Pictures zoom with two fingers, the wheel, a double tap, the buttons or `+` and `-`, and move when they are bigger than the window. Attached pictures show a small preview. Right click or a long press on a file offers to show, save, rename or remove it, and the viewer saves it too.
- After a few versions were skipped, "About Parcel" folds them away under "What you missed", below the notes of the newest, and each tells what it brought. This works from the next version on.
- With only one mailbox, a new mail on the phone no longer shows the row of mailboxes to send from.
- When you begin to write a new mail on the phone, everything above the text glides away in one go. Before, it went away one piece at a time with each key.
- A second press on "Cc, Bcc" folds the two fields away again, as long as nobody is in them.
- On the phone, the sheet for "Send later" and "Snooze" no longer scrolls into an empty space below its button, and what scrolls no longer shows above its bar.
- A release carries only the installer of its own version. 0.2.0 had those of 0.1.0 and 0.1.1 beside it for a few minutes, and Parcel for Windows could have fetched the old one.

## 0.2.0 - 2026-12-31

- Snooze mail: it goes out of sight and comes back to the top of the inbox, unread, when you want it. On the desktop press `Z` or the clock above the mail, on the phone use the clock, the menu or a pull to the side. Until then it is in the folder "Snoozed", where it can come back earlier or wait longer. Only this Parcel knows about it, other mail programs still show the mail.
- In the tab bar of the phone, "Snoozed" stands in the place of "Starred". Starred mail is in the folders behind the title.
- A change whose answer got lost on a bad connection stays the way you left it, also when you took it back meanwhile.
- With a mailbox that cannot move mail itself, no mail can get lost any more when the connection breaks in the middle of a move.
- In Gmail, a mail to yourself shows only once in the inbox, and it stays in the sent mail when you archive it.
- The Android app is made for ARM processors only, which nearly every phone and tablet has. This makes the download smaller and releases faster.

## 0.1.1 - 2026-12-31

- Every language in the settings shows the flag of its country. Parcel brings the flags along, because Windows draws them as two letters.
- After "Send", a mail waits 20 seconds instead of 6 before it leaves, and "Undo" stays on screen that long.
- While a sheet glides from one step to the next, as when adding a mailbox, no scroll bar flashes up at its side.
- While a new mailbox loads its first mail into an empty list, only the list says so, no longer also the line above it.
- Password fields on Windows show one eye instead of two: the one that Edge adds by itself is gone.
- In an open mail the sender and every recipient can be clicked: the menu writes to the address or copies it.
- The line about pictures from the web became a bar as wide as the mail, with "Load" at its end, so it belongs to the mail and no longer to the subject.
- The phone app starts with the mailboxes and the search field in sight. They were hidden above the edge until the list was pulled down.

## 0.1.0 - 2026-12-31

- On the desktop the list of pages in the settings sits on its own card inside the window, without a seam down the middle.
- The settings on the desktop can be searched: type in the field above the list of pages to find a page or a single setting, and it lights up when its page opens.
- Every provider in the list shows its logo, white on the colour of its brand.
- Every mailbox has its own colour, out of twelve, chosen when it is added and changed with its stamp. Stamps, initials and labels wear it; under Appearance they can take the colour of their picture again. While only one mailbox is shown, the whole app fades into its colour.
- A mailbox can wear more stamps: a briefcase, a heart, a paper plane, the logo of its provider or its initials. Switching stamps no longer shows the new picture in the colours of the old one for a moment.
- With only one mailbox, the phone shows no row of stamps above the list and the sidebar no "All mailboxes": both would show the same mail.
- One inbox for all mailboxes, with folders for starred, drafts, sent, archive, spam and the bin. New mail shows up by itself.
- Read, star, archive, delete and mark mail. Everything happens at once, also without a connection, and reaches the provider in the background. The last step can be undone.
- Connect mailboxes: Gmail and iCloud with an app password, Outlook with a sign-in page, Proton Mail through its Bridge, every other mailbox with its password. Parcel finds the servers itself, and they can be entered by hand.
- Rename a mailbox, change its stamp, sign in again or remove it. Mailboxes that get no new mail say so.
- HTML mail with its own colours, also in the dark theme. Pictures from the web load only when you ask for them, and earlier mails are folded away. Very long mails show up to their end.
- Codes to sign in or to confirm something are found in every mail and are ready to be copied: in the list, above the text, on a card when they arrive, and in the notification.
- On the phone, pull a mail to the left or right to archive or delete it. The settings offer other actions for each side.
- Menus and sheets on the phone have a bar and can be pulled down. Their content no longer shifts aside for a scroll bar. The mark in the tab bar can be dragged from tab to tab, the name of the folder turns to the next one with a swipe up or down, and messages at the bottom can be pushed away.
- No focus outlines anywhere, on the desktop, the phone and the website.
- Everything moves on springs: folders, mails, menus, sheets, marks and rows come from the side where they lie. A folder chosen in the sheet behind the title on the phone comes from above or below, together with its name, because that is where it stands there. With reduced motion they only fade.
- The phone answers every touch with a short vibration: buttons, switches and choices, the tabs and folders the mark passes, every step of the page head as it snaps away, the point where letting go of a pulled list, row or sheet does something, a long press, a sent mail and an error. It follows the touch feedback setting of Android and can be turned off under Appearance.
- The stamps on the welcome page turn like a wheel when you swipe them: each one climbs the arc to the middle and snaps into place, with a tick on the phone.
- Look for new mail at any time: pull the list down on the phone, or use the button above the list.
- Long press on the phone: choose several mails at once, copy an address, open or copy a link, mark a whole folder as read from its tab.
- Every mail shows all of its recipients. With many of them, a button unfolds the rest.
- Every icon moves in its own way when you point at it or press it: the lid of the bin opens, the paper plane darts off, the bell rings. On the phone they move as soon as the finger touches them, when the mark of the tab bar reaches a tab, and when a pulled row or the list pulled down is far enough. With reduced motion they keep still.
- Settings for the language, the theme, the view and the mailboxes. On the phone they open from the gear at the top right; the folder sheet behind the title holds only folders.
- 35 languages, with a mirrored interface for Arabic, Hebrew and Persian. All except English were translated by a machine.
- Parcel for Windows, with an installer and notifications. The key to your passwords lies in the Windows Credential Manager.
- Parcel as a website on your own server: with a password, on every device in the browser. [docs/SERVER.md](docs/SERVER.md) shows how to set it up.
- The Android app: passwords protected by the Android Keystore, new mail and planned mail while Parcel is closed, notifications for each mailbox, the back button, and room for the bars and the keyboard.
- A widget for the Android home screen: the unread mail of all mailboxes with its count, a tap opens a mail, and a pen writes a new one. It can be as large as you like and follows the dark theme of the phone.
- Writing mail: choose the sender, people from earlier mail, Cc and Bcc, files, answers and forwards, and drafts that save themselves.
- On the phone, swiping up puts away what stands above a list or a new mail, step by step, until only the title is left.
- Sending later: suggestions and a calendar, the folder "Scheduled", "Undo" for every mail, new tries after a lost connection, and a reminder when nobody replies.
- Search all mail at once, on the desktop from the field in the title bar or with `/`, on the phone from the bar below the mailboxes. Parcel looks through names, addresses, subjects and the beginning of every mail, and through the whole text and the file names of mail it has loaded. Capitals and accents do not matter, and parts of words are found in every script. Results come by folder with the words marked, and can be narrowed down to unread, starred or mail with files, on the phone with the filter button beside the field. Recent searches and the people you write with most are one tap away.
- Parcel updates itself: the apps for Windows and Android look for a new version twice a day, fetch it in the background and check it, and install it after one tap, without a detour to a web page. A new page "About Parcel" in the settings shows the version, what is new, a button to look now and a switch for fetching by itself. Parcel waits as long as GitHub asks and only asks again when something changed, so it stays within the limits of GitHub.
