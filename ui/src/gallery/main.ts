import "@fontsource-variable/figtree";
import "../styles/reset.css";
import "../styles/tokens.css";
import "../styles/base.css";
import { mount } from "svelte";
import Gallery from "./Gallery.svelte";

mount(Gallery, { target: document.getElementById("icons")! });
