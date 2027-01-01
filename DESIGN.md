# Design of Parcel

The tokens live in `ui/src/styles/tokens.css`, the base components in `ui/src/lib/ui`. `npm run lint` checks the rules that a script can check.

## Design language

- **Feel**: a friendly mail desk. Every mailbox is a stamp with its own colour.
- **Surface**: flat. On the desktop, light panels lie on a blue ground. On the phone, a light sheet with large round corners lies on a solid blue head. Things are kept apart by space and colour. Only the groups of a menu, and the folders and mailboxes of the folded sidebar, have a thin line between them.
- **Shape**: 16 px radius, 8 px for small things, 26 px for the sheets on the phone. Fully round only for the phone's tab bar, the unread dot, the switch knob and the postmark.
- **Colour**: blue-tinted neutrals, one text colour at 4 strengths, one accent. Red only for destructive actions, placed last and confirmed first or with Undo, and for what went wrong.
- **Type**: Figtree, 15 px body, weights 400 to 700, sentence case.
- **Icons**: own rounded set, 1.75 px line, outline when off and filled when on. Their parts move like the real things: lids swing, letters fall, the bell rings. See "Icons in motion".
- **Motion**: elastic. What comes swings in on a spring from the side where it lies, what goes is gone quickly. Nothing just pops up. See "How things move". Icons take up to 700 ms and never hold anybody up. Reduced motion is respected.
- **Never**: gradients, shadows, outlines (focus rings included), capitals, dead text, or pills anywhere but in the phone's tab bar.

## What ties desktop and phone together

- The same accent, font, icons and stamps.
- One colour per mailbox, out of twelve. It colours the stamp, the address label of an open mail and the head of a new mail. On the phone it also colours the initials and the mailbox tag in the list. Each colour is one hue in `tokens.css`, every shade of it is worked out in OKLCH, so all twelve look equally strong in light and dark. Under Appearance the person can turn this off: then stamp and paper take the colour of the stamp's picture.
- While only one mailbox is shown, the whole app takes its colour: head, ground, panels, accent and tab bar. The colours fade over in 240 ms. "All mailboxes" is blue again.
- A stamp is a picture, the logo of the provider, or the initials of the mailbox, drawn in the ink of the mailbox's colour. In the list of providers the logo is white on the brand's own colour. A new stamp fades in over the old one, so no picture ever shows in another one's colours.
- With one mailbox there is nothing to filter: no row of stamps on the phone, no "All mailboxes" in the sidebar.
- The postmark carries date and time on every size. No name and no address runs under it, long ones break.
- A mail to many people names the first three. The others wait behind a button with their number.
- Choosing another sender changes the stamp and the paper colour.

## Differences on purpose

|                | Desktop and web                                     | Phone                                                                                                                                                               |
| -------------- | --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Navigation     | Sidebar with folders and mailboxes, folds to a rail | Floating round bar with Inbox, Scheduled, Snoozed and Mailboxes, and a separate Write button with the same corners as the initials. All folders open from the title |
| Mailbox filter | In the sidebar                                      | Row of stamps in the head                                                                                                                                           |
| Sender         | Menu beside the address                             | One tap on a stamp                                                                                                                                                  |
| Send later     | List and calendar side by side                      | Tiles, with a calendar behind "Another time"                                                                                                                        |
| More actions   | Right-click                                         | Long press or the three dots                                                                                                                                        |
| Quick actions  | Buttons above the mail, and keys                    | Pull a row to the left or right                                                                                                                                     |
| New mail now   | Button above the list                               | Pull the list down                                                                                                                                                  |
| Several mails  | One after the other with the keys                   | "Select" in the menu or a tap on the initials. A bar with the actions takes the place of the tab bar                                                                |

## Pulling a mail aside

- The row follows the finger. Behind it stands what will happen, quiet at first. After about a third of the way it gets its colour and the phone ticks. Letting go before that does nothing.
- To the right archives and to the left deletes, until the settings say something else. The sides are the same in every language.
- Deleting this way does not ask first, because Undo brings the mail back. What cannot be undone still asks.
- Accent for moving, red for deleting, `--mark` for what changes back as easily. A side that makes no sense for a mail gives way a little and stays empty.

## Things that hang on the finger

- What can be moved follows the finger without any delay. Something happens only when the finger lets go: after a flick, or about a third of the way. Otherwise it goes back.
- Menus, sheets and the folders have a bar at their edge and are pulled back to it: menus and sheets down, the folders up. Whole pages, such as an open mail, go back with their arrow. The dark ground gets lighter on the way. The finger may take hold anywhere, as long as nothing scrolls there. A question has no bar, because it wants an answer.
- The mark in the tab bar can be dragged from tab to tab. The tab below it lights up and the phone ticks. It opens when the finger lets go.
- The name of the folder on the phone is a wheel. Up brings the next folder, down the one before, in the order of the folder list, and after the last one comes the first again. A quick swipe is always one folder, and whoever stays on it goes on through all of them. The names beside it show a little, the line below already says what is in the folder, and it opens when the finger lets go.
- Pulling a list down at its start looks for new mail. On the desktop a button in the head of the list does that.
- A message at the bottom and the card with a code can be pushed away to either side.
- A side where nothing is gives way a little, less and less.
- The phone answers the finger with a short touch, through `feel` from `$lib/feel`: a light tap for every button, on and off for a switch, a tick for each new choice, each tab and folder the mark passes and each step of a page head that snaps away, a firmer snap when letting go would now do something and a softer one when it no longer would, a long one for a long press, and its own for a mail sent and for an error. Android chooses the strength and leaves it out when touch feedback is off. Parcel has its own switch for it in the settings under Appearance. A new gesture with a point of no return says so with `snap` and `release`.
- Nothing works only this way. There is always a button, a menu or a key too. With reduced motion things still follow the finger, only the way back is short.

## How things move

- There are three springs, and `tokens.css` has them as `--glide`, `--spring` and `--bounce`, each with its time and its curve. Nothing makes up its own, except the parts inside an icon ([docs/ICONS.md](docs/ICONS.md)). Only a change of the view has a calmer curve of 240 ms, because the whole window moves then (`lib/ui/recast.ts`).

  | Spring   | Time   | Over its goal | For                                                                     |
  | -------- | ------ | ------------- | ----------------------------------------------------------------------- |
  | `glide`  | 340 ms | not at all    | whole pages, because there would be a hole behind them                  |
  | `spring` | 510 ms | about 7 %     | sheets, rows, titles and everything else with weight                    |
  | `bounce` | 580 ms | about 16 %    | small things: marks, menus, switches, messages. It is there after 0.2 s |

- The direction says where something lies. Scheduled stands to the right of the inbox in the tab bar and below it in the folders, so its mail comes from there, and the inbox comes back from the other side. What counts is where the finger chose it: from the tab bar the list comes from the side, from the folder sheet or the turning title from above or below, and the title goes the same way. A mail further down comes from below.
- The old goes first, in 110 ms and out of the way, so that nobody has to read two things at once. The new comes in one row after the other, 10 ms apart, for the first 12 rows, so that the sheet is never empty. The list can be used from the first moment.
- The mark on the current folder, tab, mailbox or choice is one thing that moves. Its front edge is faster than its back edge, so it stretches on the way. It is squeezed at the ends of its row and never leaves it. It goes on smoothly while a slow phone builds the new list, because only its picture moves (`puts` in `marks.svelte`). When somebody goes through a list quickly, for example with `J` held down, it stays on the current one and does not swing.
- A list closes its gap with a swing when a mail leaves, and up to three new mails unfold in it. When more come at once, they are simply there.
- What swings over its goal needs something behind its edge: sheets go on below the edge of the screen.
- A row leaves without holding anybody up: the next one is chosen at once, also when several go one after the other.
- When the view or the theme changes, everything has its new look at once and glides from its old place to the new one. Text breaks its lines only once, and nothing fades (`lib/ui/recast.ts`).
- Closing takes 160 to 280 ms and never swings. Hover and focus take 160 ms.
- When only the size of the window changes, nothing moves. With reduced motion things fade and stay where they are. Only what lies under a finger moves.

## Codes

- A code from a mail is one tap away wherever it shows. One tap copies it, and the sign turns into a tick for two seconds.
- In a list it takes the place of the first words, for one day. In an open mail it stands above the text and the whole field is the button.
- When a code arrives, a card in the blue of the phone's head comes up at the bottom, whatever the person is doing. It goes when the code is copied, when the mail is read, archived or deleted anywhere, and after 5 minutes. It waits while a menu is open, lies below the question for a time, and leaves the buttons of a letter free.
- Six and eight digits are shown in two halves. The copy has no space.
- When Parcel is not sure, it shows no code: a wrong one is worse than none. Vouchers, order numbers, receipts, appointments and meetings are no codes, and neither is one that the mail calls expired.
- The code of older mail may only show up once the mail is opened, because lists load just the beginning of it.

## Icons in motion

- An icon moves when somebody points at its button, reaches it with the keyboard or presses it. After that it rests, nothing moves by itself. The only exceptions: a letter falls into the inbox when new mail arrives, and a warning or a check mark moves once when it shows up.
- The movement says what the button does. The picture as a whole is never scaled, stretched or skewed, and lines keep their thickness. Only the icon behind a pulled row and the one in the tab bar grow and shrink, together with their place.
- Nothing is even: things pull back, go too far, swing back, and their loose parts follow a little later.
- A button with only an icon keeps still when it is pressed and gets a stronger ground, because its icon already answers. Buttons with text give way a little.
- Waiting is a line that runs around a circle and gets longer and shorter on the way. The postmark is drawn when a mail opens, first the ring, then one wave after the other.
- [docs/ICONS.md](docs/ICONS.md) tells how to give a new icon its movement.

## Tokens

| Token                                         | Light                 | Dark                  |
| --------------------------------------------- | --------------------- | --------------------- |
| `--ground`                                    | `#c8d6ee`             | `#0b1220`             |
| `--panel`                                     | `#f6f9fe`             | `#141d30`             |
| `--raise` / `--raise2`                        | `#e0e8f7` / `#cfdbf1` | `#1f2b46` / `#2a3959` |
| `--ink` (100 %)                               | `rgb(13, 28, 62)`     | `rgb(228, 236, 252)`  |
| Text levels                                   | 82 / 70 / 22 %        | 80 / 62 / 22 %        |
| Text levels on a paper colour                 | 92 / 86 %             | 92 / 86 %             |
| `--accent`                                    | `#2350c8`             | `#82abff`             |
| `--head` (phone)                              | `#2350c8`             | `#1a2f66`             |
| `--nav` / `--nav-on` (tab bar, current tab)   | `#d9e4f8` / `#ffffff` | `#243353` / `#3b568f` |
| `--mark` (search match, active search filter) | `#c3d5fb`             | `#2f4577`             |
| `--danger`                                    | `#b0303a`             | `#f28d95`             |

| Paper colour | Light     | Dark      |
| ------------ | --------- | --------- |
| Home         | `#9cc8ff` | `#234377` |
| Private      | `#8adfe8` | `#17505f` |
| Studio       | `#c5bcff` | `#413a86` |
| Club         | `#c7d6ee` | `#35496e` |
| Other        | `#b4c6ff` | `#33457f` |
| Work         | `#a7dcc9` | `#1d4c41` |
| Family       | `#e3c4f2` | `#4f3168` |
| Travel       | `#a9e0ff` | `#1a4767` |
| Logo         | `#d4deef` | `#34405a` |
| Letter       | `#aebdf5` | `#2e3f7a` |

- Spacing: 4, 8, 12, 16, 24, 32 px.
- Sizes: touch targets at least 44 px, main buttons on the phone 56 px.
- Tab bar: 64 px high, `--radius-bar` 32 px, 14 px above the bottom edge or just above the system's safe area (`--dock`), 12 px from the sides, at most 460 px wide. Write is a 52 px square with `--radius`, 8 px beside it. The mark of the current tab swings to the next one. The list runs underneath and fades out before the edge.
- Text contrast: calculated at 4.5:1 or more for the text levels used for reading, on panels and on paper colours.

## Two views: Spacious and Compact

Spacious is the default. The app remembers the choice per device.

|                     | Spacious                                 | Compact                                  |
| ------------------- | ---------------------------------------- | ---------------------------------------- |
| Phone tab bar       | Icon and name, 64 px high                | Icons only, 52 px high, centred          |
| Phone mailbox row   | Stamp and name                           | Stamps only                              |
| Phone list row      | 3 lines                                  | 2 lines, 56 px                           |
| Desktop sidebar     | Folders with names                       | Starts as a rail with icons and counts   |
| Desktop list row    | 3 lines                                  | 2 lines, 54 px                           |
| Text                | 15 px on the desktop, 16 px on the phone | 14 px on the desktop, 15 px on the phone |
| Tablet              | Text 17 px, rows 104 px                  | Text 16 px, rows 62 px                   |
| Phone sheet corners | 26 px                                    | 22 px                                    |

- Colours, icons, stamps and functions are the same in both. Only size and labels change.
- A tablet has the layout of the desktop. Its buttons and the entries of its menus are 44 px or more.
- While no mail is open, the list takes the room of the mail. The edge between them glides.
- Icons without a name keep it for screen readers. On the desktop it also shows as a tooltip.
- Switch: on the phone in Settings → Appearance, on the desktop with an icon in the head of the list.
- In Compact on the phone, the main targets stay at 44 px or more. The search filters, form fields and calendar days go down to 38 to 40 px. Check these on a real device.
- Switching the view and folding the sidebar move everything from its old place to the new one. Icons and mails never fade or hide on the way, because that flickers, and nothing loads again. `ui/src/lib/ui/recast.ts` does that.

## Menus

- Small in both views: 32 px for an entry on the desktop with 14 px text, 44 to 48 px on the phone. As wide as the longest entry, at most 280 px.
- A line separates the groups. What deletes something is always the last group, on its own.
- Every person in the head of an open mail is a button. Its menu opens below the name and lines up with its start.

## Settings

- One subject, one page: Appearance, Language, Mailboxes, Security, on the phone also Swiping and Notifications, and About Parcel at the end. A feature adds a page of its own instead of rows on somebody else's.
- On the desktop one window with the list of pages on the side. The list sits on its own tinted card, set in from the edges of the window, so no straight seam runs between list and page. At the top of the list a search finds pages and what stands on them; Enter or a click opens the page and lights up what was found for a moment. Escape first empties the search. It is 820 by 600 px on every page, or smaller when the app is. A page that is longer scrolls. Nothing in the settings opens a second window, only connecting a mailbox and questions do.
- On the phone a list of the pages with what is chosen right now. Each page slides in, and back leads out the same way.
- What changes the look shows itself: small flat drawings of the app in the colours of the theme they stand for.
- Every line lies on a flat block of its own. Parts of a page have a title and 24 px between them.

## Phone pages

- Swiping up puts away what stands on the head, step by step, and every step snaps. Only the title row stays. After that the sheet scrolls. Swiping down brings everything back in the same order.
- In a list the row of mailboxes goes away. In a new mail first the mailboxes go, then From, To and Subject. The address of the sender then stands below the title.
- Typing needs room: with the keyboard open, or with a text longer than the screen, the text moves up to the title by itself.
- Another folder or mailbox begins at the top. A tap on the tab that is open already leads there too.
- `SnapSheet` does this. Every page with more than a title on its head uses it.

## Writing

- The window has the paper colour and the stamp of the sender. On the desktop it is a sheet over the app, on the phone a page.
- The sender is the shown mailbox, or the one that got the mail when answering. It is always visible and never changes by itself.
- People turn into tags. A wrong address turns red and keeps the mail from leaving, Parcel never guesses. The message names it, and the keyboard goes there.
- There is no "Save". Drafts save themselves, closing says "Saved in drafts", and an empty mail leaves nothing behind.
- The window closes at once after "Send". When something goes wrong afterwards, the mail comes back with everything in it.
- A mail has one window only. Whoever opens it again while it is still being put away gets the same window back.
- In a window lower than 620 px the whole mail scrolls below its buttons, which stay in sight.
- Keys: `C` writes, `R` replies, `A` replies to all, `F` forwards, `Ctrl Enter` sends, Escape closes and keeps the draft. Outside of a text, `Ctrl Z` presses the "Undo" of the message at the bottom.

## Send later

- Suggestions come first: in one hour, this afternoon, this evening, tomorrow morning, Monday morning. Only the ones that make sense now are shown.
- The button always says what happens: "Choose tomorrow, 8:00" while writing, because "Schedule" beside it sends the mail on its way, and "Schedule for tomorrow, 8:00" for a mail that is planned already.
- A chosen time that passes while the mail is still open is forgotten with a message. The mail never leaves right away by itself.
- A typed time with a word that Parcel does not know counts as wrong. In German "halb 8" is 7:30, so Parcel must not read an 8 there.
- The folder "Scheduled" has groups by day. Above them stand "Needs you", for mail that could not leave, and "No reply yet".
- An open mail shows the first three people of each line. "Show all 14 people" unfolds the rest.
- A mail that cannot leave says why in one sentence, with what to do. Red only when it does not leave without the person.

## Search

- Searches names, addresses, subjects, text and file names in every folder except the bin. Accents do not matter, parts of words count, and every word has to match. The text and the file names are known once a mail was loaded: the newest mails, and every mail that was opened. Of the others only the first words are known.
- On the phone a bar below the mailboxes opens it. It looks like an empty field in the colour of the head buttons, with their 16 px corners and height, and a swipe up puts it away after the mailboxes. Search is then its own page: the field takes the head, with back before it and the filter button after it. Back ends it, and an open mail goes back to the results. On the desktop the field sits in the title bar, and a panel folds out below it.
- Before typing: recent searches and people.
- Results are grouped by folder, newest first, with the match marked in the list. The open mail does not mark it yet.
- Filters: Unread, Starred, With files. On the desktop they stand above the results, on the phone they are ticked in the menu of the filter button, which stays open and lights up while one is on. The selected mailbox limits the search too.
- Everything that can be done with a mail works on a result. An archived or snoozed one goes to its new group, a deleted one leaves.
- No match: one line, and a button that searches everywhere when a filter or mailbox was set.
- Desktop keys: `/` starts a search, the arrow keys step through the results, Escape ends it.

## Snooze

- Snoozed mail goes out of sight and comes back to the top of the inbox at its time, unread, with a small clock in its row. Until then it is in the folder "Snoozed", sorted by what comes back next.
- The times are those of "Send later" without "in one hour": this afternoon, this evening, tomorrow morning, Monday morning, and a calendar behind them. The button says when: "Snooze until tomorrow, 8:00".
- An open mail that waits says in one line when it comes back, with "Bring back now" beside it. The clock becomes "Snooze longer".
- `Z` snoozes on the desktop. On the phone it is in the head of the mail and in its menu, and a pull to the side can do it when the settings say so.
- Moving a snoozed mail ends the waiting. Undo gives it back its time.
- Only this Parcel knows about it. The mail stays where it is at the provider, so other mail programs still show it.

## Mail with its own look

- Mail without own colours lies on the panel and takes the text colour of the theme. Black on white counts as no colour, because mail programs write it by themselves.
- Designed mail keeps its colours on a sheet of its own, as wide as the address label. In the dark theme the mail menu turns any mail around.
- Mail that is wider than the window gets smaller, down to half its size. The words in its tables stay whole.
- The frame is as tall as the mail. Only a mail that never comes to rest, or one that is taller than a browser can draw, scrolls inside of its frame.
- Pictures from the web wait behind a quiet bar on the mail, as wide as the mail, with "Load" at its end. Until then their place shows their description. When the settings load them by themselves, the bar shows only in spam.
- Earlier mails are folded behind a button with three dots.

## Exceptions

- The neutrals are blue instead of grey or black, because Parcel is meant to look bluish.
- The phone has a third radius of 26 px for its sheets.
- The phone's tab bar is a full pill. Nothing else is.
- Scroll areas fade at the edge with a mask. That is the only place a gradient is used.

## Languages

- Sideways values are logical (`inset-inline-start`, `margin-inline-end`), so right-to-left languages mirror by themselves. Movements multiply with `--dir`.
- Texts in other languages are up to 60 % longer. Labels may wrap or shrink, they never get cut without a way to read them. The name of a folder on the phone gets smaller when it is too long, and a tab keeps the room for its longest word.
- Figtree covers Latin letters. Other scripts use the font of the system.
- Dates, times, numbers and sizes come from `$lib/i18n` and follow the language.
