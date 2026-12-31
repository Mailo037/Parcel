import "./search.css";
import type { Feature } from "$lib/feature";
import { followPlace, search as state } from "./search.svelte";
import SearchBar from "./SearchBar.svelte";
import SearchButton from "./SearchButton.svelte";
import SearchField from "./SearchField.svelte";

/** Finds mail by its words in every folder but the bin. The results take the place of the list. */
export const search: Feature = {
  id: "search",
  start: followPlace,
  TopBar: SearchField,
  PhoneHead: SearchButton,
  PhoneAbove: SearchBar,
  keys: { "/": () => state.focus() },
};
