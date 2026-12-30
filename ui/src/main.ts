import "@fontsource-variable/figtree";
import "./styles/reset.css";
import "./styles/tokens.css";
import "./styles/base.css";
import "./shell/shell.css";
import { mount } from "svelte";
import { gate } from "$features";
import { connect } from "$lib/api";
import { startLanguage } from "$lib/i18n";
import App from "./App.svelte";

await Promise.all([connect(), startLanguage()]);
mount(App, { target: document.getElementById("app")!, props: { Gate: await gate() } });
