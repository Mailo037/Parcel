import type { ChangeLogin, EnterLogin, LoginAnswer, LoginStatus, SetUpLogin } from "$lib/api";
import type { Demo } from "$lib/api/demo";

/** `?login` and `?setup` show the login page. A password with fewer than 10 letters is wrong. */
const asked = new URLSearchParams(location.search);
let status: LoginStatus = asked.has("setup") ? "setup" : asked.has("login") ? "closed" : "open";
let wrong = 0;

function check(fits: boolean): LoginAnswer {
  wrong = fits ? 0 : wrong + 1;
  if (fits) status = "open";
  return fits ? { kind: "done" } : { kind: "wrong", wait: wrong < 3 ? 0 : 5 * 2 ** (wrong - 3) };
}

/** The settings load the page again after that. */
const leave = () => history.replaceState(null, "", "?login");

export const demo: Demo = {
  calls: {
    "login.status": () => status,
    "login.setup": ({ code }: SetUpLogin) => check(code.replace(/\W/g, "").length === 12),
    "login.enter": ({ password }: EnterLogin) => check(password.length >= 10),
    "login.change": ({ old }: ChangeLogin) => check(old.length >= 10),
    "login.leave": leave,
    "login.leave_everywhere": leave,
  },
};
