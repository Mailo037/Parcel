# Icons

The icons are in `ui/src/lib/ui/icons.ts`. They are drawn for Parcel, no other set is mixed in.

- 24 x 24 grid with 3 px of air around the shape
- Lines are 1.75 px with round ends and corners
- Small parts such as dots are filled
- Icons that can be on have a second shape: a line when off, filled when on. They blend into each other
- Icons that point sideways are in the list of mirrored icons at the end of the file, for right-to-left languages

Put a new icon next to the others and look at them at 100 % and at 400 % before you keep it. The app icon is `ui/public/icon.svg`. After a change run `npx tauri icon ui/public/icon.svg -o native/icons`.
