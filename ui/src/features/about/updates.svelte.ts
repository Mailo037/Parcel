import { host, type Updates } from "$lib/api";
import { t } from "$lib/i18n";
import { notices } from "$lib/state/notices.svelte";
import { checkUpdates, downloadUpdate, installUpdate, setAutoUpdate, updateState, watchUpdates } from "./api";

/** New versions of Parcel: what the engine knows about them, and installing the one it fetched. */
class UpdateState {
  /** Null until the engine answered. */
  now = $state.raw<Updates | null>(null);
  installing = $state(false);
  /** The version that the message at the bottom told about, so it comes once. */
  #told = "";

  start(): void {
    host().listen((event) => {
      if (event.kind === "feature" && event.name === "updates") void this.#ask(updateState);
    });
    void this.#ask(watchUpdates);
  }

  /** The name of the button that installs: Windows and Linux start Parcel again, the others ask first. */
  get installName(): string {
    return host().platform === "windows" || host().platform === "linux" ? t("about.restart") : t("about.install");
  }

  check = () => this.#ask(checkUpdates, true);
  download = () => this.#ask(downloadUpdate, true);
  setAuto = (on: boolean) => this.#ask(() => setAutoUpdate(on), true);

  async install(): Promise<void> {
    if (this.installing) return;
    this.installing = true;
    try {
      // Windows ends Parcel right away. Android shows its own question, or first its page to allow this.
      if (!(await installUpdate())) notices.say(t("about.allow_install"));
    } catch (error) {
      notices.fail(error);
    } finally {
      this.installing = false;
    }
  }

  async #ask(question: () => Promise<Updates>, loud = false): Promise<void> {
    try {
      this.#heard(await question());
    } catch (error) {
      if (loud) notices.fail(error);
    }
  }

  #heard(state: Updates): void {
    this.now = state;
    const version = state.newer?.version;
    if (state.phase.kind !== "ready" || !version || this.#told === version || !host().installUpdate) return;
    this.#told = version;
    notices.offer(t("about.ready_toast", { version }), this.installName, () => void this.install());
  }
}

export const updates = new UpdateState();
