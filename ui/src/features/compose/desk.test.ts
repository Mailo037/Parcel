import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { CallError, use, type Account, type Draft, type ErrorCode, type OriginalMail } from "$lib/api";
import { mailboxes } from "$lib/state/mailboxes.svelte";
import { notices } from "$lib/state/notices.svelte";
import { place } from "$lib/state/place.svelte";
import { desk } from "./desk.svelte";
import { FILES_LIMIT, saveCopy } from "./uploads.svelte";

const addMailbox = vi.hoisted(() => vi.fn());
vi.mock("$features/mailboxes", () => ({ addMailbox }));
vi.mock("$features/schedule", () => ({ whenInText: () => "soon" }));

const calls: [string, any][] = [];
/** Calls that fail, and answers that are not empty. */
let refuse: Record<string, ErrorCode> = {};
let answers: Record<string, unknown> = {};
/** Calls that wait until they are released. */
let held: Record<string, Promise<void>> = {};

const draft = (more: Partial<Draft> = {}): Draft => ({
  id: 7,
  account: "home",
  to: [],
  cc: [],
  bcc: [],
  subject: "",
  text: "",
  files: [],
  ...more,
});
const saved: [string, string][] = [];
const names = () => calls.map(([method]) => method);
const settle = () => vi.advanceTimersByTimeAsync(50);
const hold = (method: string) => {
  let release = () => {};
  held[method] = new Promise((done) => (release = done));
  return release;
};
const letter = () => desk.letter!;
const later = () => Date.now() + 3_600_000;

async function open(more: Partial<Draft> = {}) {
  answers["compose.start"] = draft(more);
  desk.write({});
  await settle();
  calls.length = 0;
}

beforeEach(() => {
  vi.useFakeTimers();
  mailboxes.loaded = true;
  mailboxes.all = [{ id: "home", name: "Personal" } as Account];
  answers = { "compose.close": { kept: true }, "compose.get": draft({ text: "Saved" }) };
  use({
    platform: "web",
    async call(method, params) {
      calls.push([method, JSON.parse(JSON.stringify(params))]);
      await held[method];
      if (refuse[method]) throw new CallError({ code: refuse[method] });
      return structuredClone(answers[method]);
    },
    listen: () => () => {},
    openLink: () => Promise.resolve(),
    saveFile: () => Promise.resolve(true),
    readFile: () => Promise.resolve(new Blob()),
    async saveData(name, data) {
      saved.push([name, await data.text()]);
      return true;
    },
  });
});

afterEach(async () => {
  refuse = {};
  held = {};
  desk.open = false;
  desk.letter = null;
  place.account = null;
  notices.toast = { text: "", undo: null };
  notices.questionOpen = false;
  if (vi.isFakeTimers()) await vi.runAllTimersAsync();
  vi.useRealTimers();
  calls.length = 0;
});

describe("opening", () => {
  it("writes from the selected mailbox, but answers from the one that got the mail", async () => {
    answers["compose.start"] = draft();
    place.account = "studio";
    desk.write({});
    await settle();
    desk.write({ answer: { mail: 1, how: "reply" } });
    await settle();
    const starts = calls.filter(([method]) => method === "compose.start").map(([, params]) => params);
    expect(starts).toEqual([{ account: "studio" }, { answer: { mail: 1, how: "reply" } }]);
  });

  it("offers to add a mailbox when there is none", () => {
    mailboxes.all = [];
    desk.write({});
    expect(addMailbox).toHaveBeenCalled();
    expect(calls).toEqual([]);
  });

  it("puts the first mail away when a second one is opened", async () => {
    await open();
    letter().text = "One";
    answers["compose.open"] = draft({ id: 8 });
    desk.goOn({ id: 3 } as never);
    await settle();
    expect(names()).toEqual(["compose.open", "compose.save", "compose.close"]);
    expect([desk.open, letter().id]).toEqual([true, 8]);
  });
});

describe("what is on its way to the window", () => {
  it("comes once, however often somebody presses", async () => {
    answers["compose.start"] = draft();
    const release = hold("compose.start");
    desk.write({});
    desk.write({});
    release();
    await settle();
    expect(names()).toEqual(["compose.start"]);
  });

  it("does not replace the same mail while somebody writes it", async () => {
    await open();
    letter().text = "Newer than what the engine has";
    const same = letter();
    desk.resume(7, null);
    await settle();
    expect([desk.open, letter()]).toEqual([true, same]);
    expect(names()).toEqual(["schedule.pause", "compose.get"]);
  });

  it("writes the lines above the original with the first save", async () => {
    const ana = { name: "Ana", address: "ana@x.example" };
    const original: OriginalMail = { how: "reply", from: ana, to: [], subject: "Hi", date: 0, text: "Hello" };
    await open({ original });
    expect(letter().intro).toBeTruthy();
    letter().saver.soon();
    await vi.advanceTimersByTimeAsync(900);
    expect(calls.map(([method, params]) => [method, params.original_intro])).toEqual([["compose.save", letter().intro]]);
  });
});

describe("saving", () => {
  it("waits for a pause, never runs twice at once, and ends with the newest text", async () => {
    await open();
    const release = hold("compose.save");
    letter().text = "a";
    letter().saver.soon();
    await vi.advanceTimersByTimeAsync(700);
    letter().text = "ab";
    letter().saver.soon();
    await vi.advanceTimersByTimeAsync(700);
    expect(calls).toEqual([]);
    await vi.advanceTimersByTimeAsync(200);
    letter().text = "abc";
    void letter().saver.now();
    await settle();
    expect(calls.map(([, params]) => params.text)).toEqual(["ab"]);
    release();
    await settle();
    expect(calls.map(([, params]) => params.text)).toEqual(["ab", "abc"]);
    await letter().saver.now();
    expect(calls.length).toBe(2);
  });

  it("complains once until it works again", async () => {
    await open();
    const fail = vi.spyOn(notices, "fail");
    const change = async (text: string) => {
      letter().text = text;
      letter().saver.soon();
      await vi.advanceTimersByTimeAsync(900);
    };
    refuse["compose.save"] = "storage";
    await change("a");
    await change("ab");
    expect(fail).toHaveBeenCalledTimes(1);
    refuse = {};
    await change("abc");
    refuse["compose.save"] = "storage";
    await change("abcd");
    expect(fail).toHaveBeenCalledTimes(2);
    fail.mockRestore();
  });
});

describe("closing", () => {
  it("throws an empty mail away without a word", async () => {
    await open();
    answers["compose.close"] = { kept: false };
    desk.close();
    expect(desk.open).toBe(false);
    await settle();
    expect([names(), notices.toast.text]).toEqual([["compose.close"], ""]);
  });

  it("saves, also people who are still typed, and opens again on undo", async () => {
    await open();
    const at = later();
    letter().at = at;
    letter().typed.to = "Jonas <jonas@x.example>, half";
    desk.close();
    await settle();
    expect(names()).toEqual(["compose.save", "compose.close"]);
    expect(calls[0]![1].to).toEqual([
      { name: "Jonas", address: "jonas@x.example" },
      { name: "", address: "half" },
    ]);
    // The time is only in the window. Whoever chose one must know that nothing will leave.
    expect(notices.toast.text).toBe("Saved in drafts, not scheduled");
    notices.undo();
    await settle();
    expect([desk.open, letter().text, letter().at]).toEqual([true, "Saved", at]);
  });

  it("comes back when it fails, and offers a way out the second time", async () => {
    await open();
    letter().text = "Precious";
    refuse["compose.save"] = "offline";
    desk.close();
    await settle();
    expect([desk.open, letter().text, notices.toast.text, notices.questionOpen]).toEqual([
      true,
      "Precious",
      "No connection. Check your internet",
      false,
    ]);
    desk.close();
    await settle();
    expect([desk.open, notices.questionOpen]).toEqual([true, true]);
    notices.answer(true);
    expect(desk.open).toBe(false);
  });

  it("does not push another mail aside when it fails later", async () => {
    await open();
    letter().text = "First";
    const first = letter();
    const release = hold("compose.save");
    refuse["compose.save"] = "offline";
    desk.close();
    answers["compose.start"] = draft({ id: 8 });
    desk.write({});
    await settle();
    release();
    await settle();
    expect([letter().id, desk.unfinished]).toEqual([8, true]);
    expect(notices.toast.text).toBe("“No subject” is not saved yet. No connection. Check your internet");
    refuse = {};
    notices.undo();
    await settle();
    expect([letter(), desk.unfinished]).toEqual([first, false]);
  });

  it("shows a mail that could not be put away as soon as the window is free", async () => {
    await open();
    const first = letter();
    first.text = "First";
    const release = hold("compose.save");
    refuse["compose.save"] = "offline";
    desk.close();
    answers["compose.start"] = draft({ id: 8 });
    desk.write({});
    await settle();
    release();
    await settle();
    refuse = {};
    desk.close();
    await settle();
    expect([desk.open, letter()]).toEqual([true, first]);
  });

  it("plans a planned mail again while its time is still ahead", async () => {
    const at = later();
    desk.resume(7, at);
    await settle();
    desk.close();
    await settle();
    expect(calls.slice(2)).toEqual([["schedule.add", { id: 7, at }]]);
    expect([notices.toast.text, notices.toast.undo]).toEqual(["Leaves soon", null]);
  });

  it("makes a planned mail a draft when its time has passed", async () => {
    desk.resume(7, later());
    await settle();
    vi.setSystemTime(Date.now() + 7_200_000);
    desk.close();
    await settle();
    expect(names()).toEqual(["schedule.pause", "compose.get", "schedule.take_back", "compose.close"]);
    expect(notices.toast.text).toBe("Saved in drafts, not scheduled");
  });

  it("brings the same window back while its mail is still being put away", async () => {
    vi.useRealTimers();
    const rest = () => new Promise((done) => setTimeout(done, 30));
    answers["compose.attach"] = { id: 70 };
    const [friday, monday] = [later(), later() + 1000];
    desk.resume(7, friday);
    await rest();
    const same = letter();
    const release = hold("compose.upload");
    same.files.add([new File(["x"], "plan.pdf")]);
    desk.close();
    await rest();
    desk.resume(7, friday);
    await rest();
    expect([desk.open, letter()]).toEqual([true, same]);
    same.at = monday;
    release();
    await rest();
    expect([same.files.failed, names().includes("schedule.add")]).toEqual([[], false]);
    desk.close();
    await rest();
    // The first time that it closed does not count any more.
    expect(calls.filter(([method]) => method === "schedule.add")).toEqual([["schedule.add", { id: 7, at: monday }]]);
    expect(names().filter((name) => name === "schedule.pause").length).toBe(1);
  });

  it("waits for the last word of the engine before it opens the same mail again", async () => {
    desk.resume(7, later());
    await settle();
    calls.length = 0;
    const release = hold("schedule.add");
    desk.close();
    await settle();
    desk.resume(7, later());
    await settle();
    expect([desk.open, names()]).toEqual([false, ["schedule.add"]]);
    release();
    await settle();
    expect([desk.open, names()]).toEqual([true, ["schedule.add", "schedule.pause", "compose.get"]]);
  });

  it("offers a way out also when two mails cannot be put away", async () => {
    await open();
    letter().text = "First";
    refuse["compose.save"] = "offline";
    const release = hold("compose.save");
    desk.close();
    answers["compose.start"] = draft({ id: 8 });
    desk.write({});
    await settle();
    release();
    await settle();
    letter().text = "Second";
    const asked = [];
    for (let time = 0; time < 5 && desk.open; time += 1) {
      desk.close();
      await settle();
      asked.push([letter().id, notices.questionOpen]);
      if (notices.questionOpen) notices.answer(true);
      await settle();
    }
    expect([desk.open, asked]).toEqual([
      false,
      [
        [8, false],
        [8, true],
        [7, true],
      ],
    ]);
  });
});

describe("sending", () => {
  const jonas = { name: "", address: "jonas@x.example" };

  it("stops without a recipient or with a wrong one, and points at the field", async () => {
    await open();
    desk.send();
    expect([desk.wanted, notices.toast.text]).toEqual(["to", "Add a recipient first"]);
    letter().add("to", [jonas]);
    letter().typed.cc = "wrong";
    desk.send();
    expect([desk.wanted, notices.toast.text]).toEqual(["cc", "“wrong” is not a complete address"]);
    expect([desk.open, calls]).toEqual([true, []]);
  });

  it("saves and leaves, and undo brings everything back", async () => {
    await open({ to: [jonas] });
    const mail = letter();
    mail.at = later();
    desk.send();
    await settle();
    expect(names()).toEqual(["compose.save", "schedule.add"]);
    expect([desk.open, calls[1]![1].at, notices.toast.text]).toEqual([false, mail.at, "Leaves soon"]);
    notices.undo();
    await settle();
    expect(names().at(-1)).toBe("schedule.take_back");
    expect([desk.open, letter()]).toEqual([true, mail]);
  });

  it("does not send right away by itself when the chosen time has passed", async () => {
    await open({ to: [jonas] });
    letter().at = Date.now() - 1000;
    desk.send();
    await settle();
    expect([desk.open, letter().at, calls]).toEqual([true, null, []]);
    expect(notices.toast.text).toBe("The time you chose is over. Pick a new one or send the mail now");
    desk.send();
    await settle();
    expect([calls[1], notices.toast.text]).toEqual([["schedule.add", { id: 7 }], "Sent from Personal"]);
  });

  it("waits for a new press when the time passes while the files are on their way", async () => {
    vi.useRealTimers();
    const rest = () => new Promise((done) => setTimeout(done, 30));
    answers["compose.start"] = draft({ to: [jonas] });
    answers["compose.attach"] = { id: 70 };
    desk.write({});
    await rest();
    const release = hold("compose.upload");
    letter().files.add([new File(["x"], "a.txt")]);
    letter().at = Date.now() + 20;
    desk.send();
    await rest();
    expect([desk.timeIsOver(), letter().sending]).toEqual([true, false]);
    release();
    await rest();
    expect([desk.open, names().includes("schedule.add")]).toEqual([true, false]);
  });

  it("is taken back once, also by a double click", async () => {
    await open({ to: [jonas] });
    desk.send();
    await settle();
    notices.undo();
    notices.undo();
    await settle();
    expect(names().filter((name) => name === "schedule.take_back").length).toBe(1);
  });

  it("comes back on undo, also when another mail is on its way to the window", async () => {
    await open({ to: [jonas] });
    const sent = letter();
    desk.send();
    await settle();
    const release = hold("compose.start");
    answers["compose.start"] = draft({ id: 8 });
    desk.write({});
    await settle();
    notices.undo();
    await settle();
    // The mail is stopped at once, because its time runs out.
    expect(names().at(-1)).toBe("schedule.take_back");
    release();
    await settle();
    expect([desk.open, letter()]).toEqual([true, sent]);
  });

  it("comes back when the engine refuses", async () => {
    await open({ to: [jonas] });
    refuse["schedule.add"] = "sender_refused";
    desk.send();
    await settle();
    expect(desk.open).toBe(true);
  });

  it("waits for the files, but not when the window closes meanwhile", async () => {
    vi.useRealTimers();
    const rest = () => new Promise((done) => setTimeout(done, 30));
    answers["compose.start"] = draft({ to: [jonas] });
    answers["compose.attach"] = { id: 70 };
    desk.write({});
    await rest();
    const release = hold("compose.upload");
    letter().files.add([new File(["x"], "a.txt")]);
    desk.send();
    await rest();
    expect([desk.open, letter().sending]).toEqual([true, true]);
    desk.close();
    release();
    await rest();
    expect(names()).toEqual(["compose.start", "compose.attach", "compose.upload", "compose.close"]);
  });
});

describe("files", () => {
  const file = (name: string, size: number, type = "") => new File([new Uint8Array(size).fill(65)], name, { type });
  const files = () => letter().files;

  beforeEach(async () => {
    await open();
    vi.useRealTimers();
    answers["compose.attach"] = { id: 70 };
  });

  it("travel in pieces, one after the other", async () => {
    files().add([file("a.png", 750_001, "image/png"), file("b.pdf", 3)]);
    await files().settled();
    expect(names()).toEqual(["compose.attach", "compose.upload", "compose.upload", "compose.attach", "compose.upload"]);
    expect(calls[0]![1]).toEqual({ id: 7, name: "a.png", mime: "image/png", size: 750_001 });
    expect(
      calls.filter(([method]) => method === "compose.upload").map(([, piece]) => [piece.file, piece.offset, atob(piece.data).length]),
    ).toEqual([
      [70, 0, 750_000],
      [70, 750_000, 1],
      [70, 0, 3],
    ]);
    expect(files().list.map(({ kind, state, sent }) => [kind, state, sent])).toEqual([
      ["image", "done", 750_001],
      ["document", "done", 3],
    ]);
  });

  it("can be renamed, also while they are announced", async () => {
    const release = hold("compose.attach");
    files().add([file("scan.txt", 3)]);
    await Promise.resolve();
    const [scan] = files().list;
    await files().rename(scan!, " C:\\scans\\shelf.txt ");
    release();
    await files().settled();
    expect(scan!.name).toBe("shelf.txt");
    expect(calls.find(([method]) => method === "compose.rename")?.[1]).toEqual({ file: 70, name: "shelf.txt" });
    refuse["compose.rename"] = "offline";
    await files().rename(scan!, "other.txt");
    expect(scan!.name).toBe("shelf.txt");
    await files().rename(scan!, "  ");
    expect(names().filter((method) => method === "compose.rename").length).toBe(2);
  });

  it("can be looked at when Parcel can show them", async () => {
    files().add([file("a.png", 3, "image/png"), file("notes.md", 3), file("b.pdf", 3, "application/pdf")]);
    await files().settled();
    expect(files().list.map(({ sight }) => sight)).toEqual(["image", "text", null]);
    expect(await (await files().list[1]!.content()).text()).toBe("AAA");
    await saveCopy(files().list[1]!);
    expect(saved.at(-1)).toEqual(["notes.md", "AAA"]);
    expect(notices.toast.text).toBe("notes.md saved");
  });

  it("must fit into the mail together", async () => {
    const big = Object.defineProperty(file("big.zip", 1), "size", { value: FILES_LIMIT - 5 });
    files().add([big, file("over.txt", 6), file("fits.txt", 5)]);
    expect(files().list.map(({ name }) => name)).toEqual(["big.zip", "fits.txt"]);
    expect(notices.toast.text).toBe("1 file does not fit. The files of one mail can have up to 25 MB together");
    await files().remove(files().list[0]!);
    await files().settled();
  });

  it("can be tried again, without the rest of the failed try", async () => {
    refuse["compose.upload"] = "offline";
    files().add([file("a.txt", 3)]);
    await files().settled();
    const [failed] = files().failed;
    expect(failed?.name).toBe("a.txt");
    refuse = {};
    calls.length = 0;
    files().retry(failed!);
    await files().settled();
    expect([names(), files().failed]).toEqual([["compose.detach", "compose.attach", "compose.upload"], []]);
  });

  it("stop when they are removed on their way", async () => {
    const release = hold("compose.attach");
    files().add([file("a.txt", 3)]);
    await Promise.resolve();
    await files().remove(files().list[0]!);
    release();
    await new Promise((done) => setTimeout(done, 20));
    expect([names(), files().list]).toEqual([["compose.attach", "compose.detach"], []]);
  });

  it("come back when the engine does not let them go", async () => {
    files().add([file("a.txt", 3)]);
    await files().settled();
    refuse["compose.detach"] = "offline";
    await files().remove(files().list[0]!);
    expect(files().list.length).toBe(1);
    refuse["compose.detach"] = "not_found";
    await files().remove(files().list[0]!);
    expect(files().list.length).toBe(0);
  });
});
