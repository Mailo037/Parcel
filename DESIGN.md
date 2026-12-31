# Design of Parcel

The tokens live in `ui/src/styles/tokens.css`, the base components in `ui/src/lib/ui`. `npm run lint` checks the rules that a script can check.

## Design language

- **Feel**: a friendly mail desk. Every mailbox is a stamp with its own paper colour.
- **Surface**: flat. On the desktop, light panels lie on a blue ground. On the phone, a light sheet with large round corners lies on a solid blue head. Things are kept apart by space and colour. Only the groups of a menu, and the folders and mailboxes of the folded sidebar, have a thin line between them.
- **Shape**: 16 px radius, 8 px for small things, 26 px for the sheets on the phone. Fully round only for the phone's tab bar, the unread dot, the switch knob and the postmark.
- **Colour**: blue-tinted neutrals, one text colour at 4 strengths, one accent. Red only for destructive actions, placed last and confirmed first, and for what went wrong.
- **Type**: Figtree, 15 px body, weights 400 to 700, sentence case.
- **Icons**: own rounded set, 1.75 px line, outline when off and filled when on. Their parts move like the real things: lids swing, letters fall, the bell rings.
- **Motion**: 160 to 280 ms ease-out for the interface. Things fade, slide or fold out. Icons move on springs, up to 700 ms, and never hold anybody up. Reduced motion is respected.
- **Never**: gradients, shadows, outlines, capitals, dead text, or pills anywhere but in the phone's tab bar.

## What ties desktop and phone together

- The same accent, font, icons and stamps.
- One paper colour per mailbox. It colours the stamp, the address label of an open mail and the head of a new mail. On the phone it also colours the initials and the mailbox tag in the list.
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

## Icons in motion

- An icon moves when somebody points at its button, reaches it with the keyboard or presses it. After that it rests, nothing moves by itself. The only exceptions: a letter falls into the inbox when new mail arrives, and a warning or a check mark moves once when it shows up.
- The movement says what the button does. The picture as a whole is never scaled, stretched or skewed, and lines keep their thickness.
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

- Spacing: 4, 8, 12, 16, 24, 32 px.
- Sizes: touch targets at least 44 px, main buttons on the phone 56 px.
- Tab bar: 64 px high, `--radius-bar` 32 px, 14 px above the bottom edge or the system's safe area, 12 px from the sides, at most 460 px wide. Write is a 52 px square with `--radius`, 8 px beside it. The mark of the current tab glides to the next one in 280 ms. The list runs underneath and fades out before the edge.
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
| Phone sheet corners | 26 px                                    | 22 px                                    |

- Colours, icons, stamps and functions are the same in both. Only size and labels change.
- Icons without a name keep it for screen readers. On the desktop it also shows as a tooltip.
- Switch: on the phone at the bottom of the folder sheet behind the title, on the desktop with an icon in the head of the list.
- In Compact on the phone, the main targets stay at 44 px or more. The search filters, form fields and calendar days go down to 38 to 40 px. Check these on a real device.

- Switching the view and folding the sidebar move everything from its old place to the new one. Icons and mails never fade or hide on the way, because that flickers, and nothing loads again. `ui/src/lib/ui/recast.ts` does that.

## Menus

- Small in both views: 32 px for an entry on the desktop with 14 px text, 44 to 48 px on the phone. As wide as the longest entry, at most 280 px.
- A line separates the groups. What deletes something is always the last group, on its own.

## Settings

- One subject, one page: Appearance, Language, Mailboxes, Security. A feature adds a page of its own instead of rows on somebody else's.
- On the desktop one window with the list of pages on the side. It is 820 by 600 px on every page, or smaller when the app is. A page that is longer scrolls. Nothing in the settings opens a second window, only connecting a mailbox and questions do.
- On the phone a list of the pages with what is chosen right now. Each page slides in, and back leads out the same way.
- What changes the look shows itself: small flat drawings of the app in the colours of the theme they stand for.
- Every line lies on a flat block of its own. Parts of a page have a title and 24 px between them.

## Search

- Searches names, addresses, subjects, text and file names in every folder except the bin. Accents do not matter, and every word has to match.
- Before typing: recent searches and people. On the phone search is its own page, on the desktop a panel folds out below the field.
- Results are grouped by folder, newest first, with the match marked. The mail that opens keeps the marks.
- Filters: Unread, Starred, With files. The selected mailbox limits the search too.
- No match: one line, and a button that searches everywhere when a filter or mailbox was set.
- Desktop keys: `/` starts a search, the arrow keys step through the results, Escape ends it.

## Mail with its own look

- Mail without own colours lies on the panel and takes the text colour of the theme. Black on white counts as no colour, because mail programs write it by themselves.
- Designed mail keeps its colours on a sheet of its own, as wide as the address label. In the dark theme the mail menu turns any mail around.
- Mail that is wider than the window gets smaller, down to half its size. The words in its tables stay whole.
- The frame is as tall as the mail. Only a mail that never comes to rest, or one that is taller than a browser can draw, scrolls inside of its frame.
- Pictures from the web wait behind one quiet line. Until then their place shows their description.
- Earlier mails are folded behind a button with three dots.

## Exceptions

- The neutrals are blue instead of grey or black, because Parcel is meant to look bluish.
- The phone has a third radius of 26 px for its sheets.
- The phone's tab bar is a full pill. Nothing else is.
- Scroll areas fade at the edge with a mask. That is the only place a gradient is used.

## Languages

- Sideways values are logical (`inset-inline-start`, `margin-inline-end`), so right-to-left languages mirror by themselves. Movements multiply with `--dir`.
- Texts in other languages are up to 60 % longer. Labels may wrap or shrink, they never get cut without a way to read them.
- Figtree covers Latin letters. Other scripts use the font of the system.
- Dates, times, numbers and sizes come from `$lib/i18n` and follow the language.
