# Icons

The icons are in `ui/src/lib/ui/icons.ts`. They are drawn for Parcel, no other set is mixed in.

- 24 x 24 grid with 3 px of air around the shape
- Lines are 1.75 px with round ends and corners
- Small parts such as dots are filled
- Icons that can be on have a second shape: a line when off, filled when on. The filling grows from the middle
- Icons that point sideways are in the list of mirrored icons at the end of the file, for right-to-left languages

Put a new icon next to the others and give it a motion, see below. Look at both in the gallery before you keep them. The app icon is `ui/public/icon.svg`.

Provider logos are the one exception: `ui/src/lib/ui/logos.ts` has one for every provider in `providers.json`, in one colour, with the brand's colour beside it. Most are paths from [Simple Icons](https://simpleicons.org) (CC0). Brands that Simple Icons does not have, or removed at the owner's request, are drawn for Parcel after the brand: a shape, or the word of the wordmark. `LogoMark` draws them: white on the brand's colour in the list of providers (dark on the few very light brands, marked `dark`), in the ink of the mailbox's colour on its stamp. A shape with a hole is drawn with the hole the other way round, because the paths fill by winding. The logos are trademarks of their owners and only name the provider. A new provider needs a logo too.

## How they move

Icons move when somebody points at their button, reaches it with the keyboard or presses it. A finger cannot point, so on a touch screen they move when it comes down on the button, unless the page starts to scroll within 60 ms. Where a finger reaches something without a click, `stir(place)` moves its icons: the tab below the mark of the tab bar, the sign behind a pulled row and the arrow above a list pulled down, once letting go would do it. The parts move, not the picture: the lid of the bin swings up on its hinge, a ball of paper flies in, the can shakes. A click on the star fills it and throws sparks. When a new mail arrives, a letter falls into the inbox.

- **`ui/src/lib/ui/motion/motions.ts`** holds the motion of every icon. The type check fails for an icon without one.
- **`path.ts`** turns the drawing into points and has the tools to move them: `move`, `turn`, `size`, `bend`, `cut`. The line is drawn along the moved points, so it keeps its thickness. No icon is scaled or skewed as a picture, only the one behind a pulled row and the one in the tab bar grow and shrink with their place.
- **`spring.ts`** makes time. `goals("bouncy", [0, -2], [60, 34], [380, 0])` is a spring that is asked to go to -2 at once, to 34 after 60 ms and back to 0 after 380 ms. It never stops in between, its speed carries over. `way("fall", 40, 330)` is for things that go somewhere once, such as a falling letter. `once(...)` marks a spring that ends at 1 because it tells how much is drawn. Nothing moves evenly.
- **`live.ts`** plays them on the screen: one listener and one clock for all icons, nothing runs while they rest. An icon that is pressed on its way is pushed again and stays whole. With reduced motion icons keep still, and a change only fades.

### A motion for a new icon

1. Think of what the thing does in real life, and which part of it moves. One idea is enough.
2. Let it pull back a little before it goes, and let the parts that hang on it follow 40 to 100 ms later.
3. Write it into `MOTIONS`. `play` names what changes over time, `draw` puts the parts in their places. All goals end where the icon rests: at 0, after a whole turn, or at another place where it looks the same.
4. Keep the main movement under 700 ms. Parts may leave the 24 x 24 grid by 5 px at most, that still fits into every button.
5. `npm test` checks that it starts and ends at rest and never jumps, also when it is pushed again on its way.

Two icons that stand for the two sides of one thing, such as the open and the closed eye, turn into each other. Such pairs are in `MORPHS`. All others blur into each other.

Small signs in a line of text (inside `.ico`) only tell something and keep still. `nudge("inbox")` moves the icon of a place in the navigation when something happens there. A warning or a check mark has `enter` and moves once when it shows up, in a sheet when the sheet opens (`greet`).

### The gallery

Run `npm run demo` and open <http://127.0.0.1:5173/icons.html>. It shows every icon large and in its real size, in slow motion, light and dark, and mirrored. It is only for development and not part of the app.
