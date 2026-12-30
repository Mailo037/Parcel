import { CallError, type LoginAnswer, type LoginStatus } from "$lib/api";
import { t } from "$lib/i18n";
import { errorText } from "$lib/state/notices.svelte";

/** What the login page has to ask for. */
export const entry = $state<{ status: LoginStatus }>({ status: "open" });

/** The tries of one form that sends a password: whether one is running, what went wrong, how long to wait. */
export class Attempt {
  busy = $state(false);
  problem = $state("");
  /** Seconds until the next try. */
  wait = $state(0);
  #timer: ReturnType<typeof setInterval> | undefined;

  /** Returns true when it worked. `wrong` is the sentence for a wrong password or code. */
  async run(send: () => Promise<LoginAnswer>, wrong: string): Promise<boolean> {
    if (this.busy || this.wait > 0) return false;
    this.busy = true;
    try {
      const answer = await send();
      if (answer.kind === "done") {
        this.problem = "";
        return true;
      }
      this.problem = answer.kind === "wrong" ? wrong : t("login.too_early");
      this.#countDown(answer.wait);
    } catch (error) {
      this.problem = errorText(CallError.from(error));
    } finally {
      this.busy = false;
    }
    return false;
  }

  stop(): void {
    clearInterval(this.#timer);
  }

  #countDown(seconds: number): void {
    this.stop();
    const end = Date.now() + seconds * 1000;
    const update = () => {
      this.wait = Math.max(0, Math.ceil((end - Date.now()) / 1000));
      if (this.wait === 0) this.stop();
    };
    this.#timer = setInterval(update, 250);
    update();
  }
}

export const waitText = (seconds: number): string =>
  seconds > 60 ? t("login.wait_minutes", { n: Math.ceil(seconds / 60) }) : t("login.wait", { n: seconds });

/**
 * Reads the fields when the form is sent. A browser that fills in a saved password keeps it to itself
 * until the person does something, so a button that waits for a value would stay off.
 */
export function fields(form: HTMLFormElement): (name: string) => string {
  const data = new FormData(form);
  return (name) => String(data.get(name) ?? "");
}
