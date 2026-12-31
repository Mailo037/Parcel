import { describe, expect, it } from "vitest";
import type { Mail, Person } from "$lib/api";
import { introOf } from "./intro";
import { addPeople, isAddress, parsePeople, personText, reachesMore, takeFinished } from "./people";

const person = (address: string, name = ""): Person => ({ name, address });
const jonas = person("jonas@example.com", "Jonas Weber");

describe("reading people", () => {
  it.each<[string, Person[]]>([
    ["", []],
    [" , ;\n", []],
    ["jonas@example.com", [person("jonas@example.com")]],
    ["<jonas@example.com>", [person("jonas@example.com")]],
    ["'jonas@example.com'", [person("jonas@example.com")]],
    ["Jonas Weber <jonas@example.com>", [jonas]],
    ['  "Jonas Weber"<jonas@example.com> ', [jonas]],
    ["jonas@example.com <JONAS@example.com>", [person("JONAS@example.com")]],
    ['"Weber, Jonas" <jonas@example.com>, ana@x.example', [person("jonas@example.com", "Weber, Jonas"), person("ana@x.example")]],
    ['"Jonas \\"Jo\\" Weber" <jonas@example.com>', [person("jonas@example.com", 'Jonas "Jo" Weber')]],
    [
      "Weber, Jonas <jonas@example.com>; Kovač, Ana <ana@x.example>",
      [person("jonas@example.com", "Weber, Jonas"), person("ana@x.example", "Kovač, Ana")],
    ],
    [
      "a@x.example;b@x.example\nc@x.example\r\nd@x.example\te@x.example",
      ["a", "b", "c", "d", "e"].map((name) => person(`${name}@x.example`)),
    ],
    ["a@x.example b@x.example", [person("a@x.example"), person("b@x.example")]],
    ["a@x.example، b@x.example；c@x.example、d@x.example", ["a", "b", "c", "d"].map((name) => person(`${name}@x.example`))],
    ["Jonas@Example.com, jonas@example.com, JONAS@EXAMPLE.COM", [person("Jonas@Example.com")]],
    ["joerg@müller.example", [person("joerg@müller.example")]],
    // Copied from a page that left out the commas.
    ["Jonas Weber <jonas@example.com> Ana <ana@x.example>", [jonas, person("ana@x.example", "Ana")]],
    ["a@x.example Jonas Weber <jonas@example.com>", [person("a@x.example"), jonas]],
    ['"a@x.example" <jonas@example.com>', [person("jonas@example.com", "a@x.example")]],
    // What cannot be understood stays as it is, so that the person sees it.
    ["Jonas a@x.example <jonas@example.com>", [person("Jonas a@x.example <jonas@example.com>")]],
    ["tom@firm Jonas Weber <jonas@example.com>", [person("tom@firm Jonas Weber <jonas@example.com>")]],
    ["a@x.example <jonas@example.com>", [person("a@x.example <jonas@example.com>")]],
    ["Jonas", [person("Jonas")]],
    ["jonas weber@example.com", [person("jonas weber@example.com")]],
    ["Jonas <>, Ana <>", [person("", "Jonas"), person("", "Ana")]],
    ['"Weber, Jonas', [person('"Weber'), person("Jonas")]],
  ])("%j", (text, people) => expect(parsePeople(text)).toEqual(people));

  it("reads again what it wrote", () => {
    for (const each of [
      jonas,
      person("a@x.example"),
      person("w@x.example", "Weber, Jonas"),
      person("w@x.example", 'Jonas "Jo" \\ Weber'),
      person("w@x.example", "山田、太郎"),
    ])
      expect(parsePeople(personText(each))).toEqual([each]);
  });

  it("takes finished people out of what is being typed", () => {
    expect(takeFinished("jonas@exam")).toEqual({ people: [], rest: "jonas@exam" });
    expect(takeFinished("jonas@example.com,")).toEqual({ people: [person("jonas@example.com")], rest: "" });
    expect(takeFinished("a@x.example; b@x")).toEqual({ people: [person("a@x.example")], rest: "b@x" });
    expect(takeFinished('"Weber, Jon')).toEqual({ people: [], rest: '"Weber, Jon' });
    expect(takeFinished('"Weber, Jonas" <jonas@example.com>;')).toEqual({
      people: [person("jonas@example.com", "Weber, Jonas")],
      rest: "",
    });
    expect(takeFinished(",")).toEqual({ people: [], rest: "" });
  });

  it("keeps everybody once", () => {
    expect(addPeople([jonas], [person("Jonas@Example.com", "Somebody"), person("a@x.example")])).toEqual([jonas, person("a@x.example")]);
  });
});

describe("addresses", () => {
  it.each([
    "a@b.example",
    "Jonas.Weber+list@mail.example.com",
    "o'brien@x.example",
    "joerg@müller.example",
    "info@例子.世界",
    "a@xn--mller-kva.example",
  ])("%s can be right", (text) => expect(isAddress(text)).toBe(true));
  it.each([
    "",
    "jonas",
    "jonas@",
    "@x.example",
    "jonas@example",
    "jonas@example.",
    "jonas@.example",
    "jonas@ex..example",
    "jonas@x.e",
    "a@b@c.example",
    "jonas weber@x.example",
    "jonas@x .example",
    "jonas@-x.example",
    "zoë@x.example",
    "a,b@x.example",
    "jonas@x_y.example",
  ])("%j cannot", (text) => expect(isAddress(text)).toBe(false));
});

describe("reply to all", () => {
  const own = ["me@x.example"];
  const mail = (more: Partial<Mail>) =>
    ({ from: jonas, to: [person("Me@x.example")], cc: [], reply_to: [], outgoing: false, ...more }) as Mail;

  it("is only there when it reaches more people", () => {
    expect(reachesMore(mail({}), own)).toBe(false);
    expect(reachesMore(mail({ cc: [person("ana@x.example")] }), own)).toBe(true);
    expect(reachesMore(mail({ to: [person("me@x.example"), person("ana@x.example")] }), own)).toBe(true);
    expect(reachesMore(mail({ cc: [person("JONAS@example.com")] }), own)).toBe(false);
    expect(reachesMore(mail({ reply_to: [person("list@x.example")], to: [person("list@x.example")] }), own)).toBe(false);
  });

  it("knows the other spellings of the own address", () => {
    const own = ["ana.bell@gmail.com", "me@x.example"];
    expect(reachesMore(mail({ to: [person("AnaBell@googlemail.com"), person("me+club@x.example")] }), own)).toBe(false);
    expect(reachesMore(mail({ to: [person("m.e@x.example")] }), own)).toBe(true);
  });

  it("does not count a reply address that is only a name", () => {
    expect(reachesMore(mail({ reply_to: [person("Support")], to: [jonas] }), own)).toBe(false);
  });

  it("knows that an answer to own mail goes to its recipients", () => {
    const sent = { from: person("me@x.example"), to: [jonas, person("ana@x.example")], outgoing: true };
    expect(reachesMore(mail(sent), own)).toBe(false);
    expect(reachesMore(mail({ ...sent, cc: [person("elif@x.example")] }), own)).toBe(true);
  });
});

describe("the lines above the original", () => {
  const original = {
    from: jonas,
    to: [person("me@x.example")],
    subject: "Shelf",
    date: new Date(2027, 0, 12, 9, 31).getTime(),
    text: "Hi",
  };

  it("says who wrote when", () => {
    expect(introOf({ ...original, how: "reply" }).replaceAll("\u202f", " ")).toBe(
      "On Tuesday, January 12, 2027 at 9:31 AM, Jonas Weber wrote:",
    );
  });

  it("repeats the head of a forwarded mail", () => {
    const lines = introOf({ ...original, how: "forward", subject: "" })
      .replaceAll("\u202f", " ")
      .split("\n");
    expect(lines).toEqual([
      "Forwarded mail",
      "From: Jonas Weber <jonas@example.com>",
      "Date: Tuesday, January 12, 2027 at 9:31 AM",
      "Subject: No subject",
      "To: me@x.example",
    ]);
  });
});
