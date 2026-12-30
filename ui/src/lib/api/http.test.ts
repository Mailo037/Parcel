import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { httpBridge } from "./http";
import type { Event, MailFile } from "./types.gen";

const file: MailFile = { part: 2, name: "bill\u202Efdp.exe", mime: "", size: 1, kind: "document" };
const answer = (body: unknown, status = 200, headers = {}) => new Response(JSON.stringify(body), { status, headers });
const network = vi.fn<typeof fetch>();

class Source {
  static all: Source[] = [];
  onopen?: () => void;
  onmessage?: (message: { data: string }) => void;
  onerror?: () => void;
  close = vi.fn();
  constructor(readonly path: string) {
    Source.all.push(this);
  }
}

beforeEach(() => {
  Source.all = [];
  vi.useFakeTimers();
  vi.stubGlobal("fetch", network.mockReset());
  vi.stubGlobal("EventSource", Source);
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("calls to the server", () => {
  it("go to the engine, or to the login of the server", async () => {
    network.mockImplementation(() => Promise.resolve(answer("open")));
    const bridge = httpBridge();
    await bridge.call("mail.get", { id: 7 });
    expect(await bridge.call("login.status", {})).toBe("open");
    const [first, second] = network.mock.calls;
    expect([first![0], first![1]!.body]).toEqual(["api/call", '{"method":"mail.get","params":{"id":7}}']);
    expect([second![0], second![1]!.body]).toEqual(["api/login/status", "{}"]);
    expect(first![1]!.headers).toMatchObject({ "x-parcel": "1" });
  });

  it("fail with a code the person can be told about", async () => {
    const bridge = httpBridge();
    const failure = (result: Promise<Response>) => {
      network.mockReturnValueOnce(result);
      return expect(bridge.call("mail.get", { id: 7 })).rejects;
    };
    await failure(Promise.reject(new TypeError("no network"))).toMatchObject({ code: "offline" });
    await failure(Promise.resolve(new Response("<h1>Bad gateway</h1>", { status: 502 }))).toMatchObject({ code: "offline" });
    await failure(Promise.resolve(answer({ code: "not_found" }, 404))).toMatchObject({ code: "not_found" });
    await failure(Promise.resolve(new Response("cut o"))).toMatchObject({ code: "offline" });
  });
});

describe("saving a file", () => {
  it("uses the clean name of the server", async () => {
    const saved: HTMLAnchorElement[] = [];
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
      saved.push(this);
    });
    vi.stubGlobal("URL", { createObjectURL: () => "blob:x", revokeObjectURL: vi.fn() });
    network.mockResolvedValueOnce(
      answer("", 200, { "content-disposition": "attachment; filename=\"_.exe\"; filename*=UTF-8''%C3%BCfdp.exe" }),
    );
    await httpBridge().saveFile(7, file);
    expect(network.mock.calls[0]![0]).toBe("api/files/7/2");
    expect(saved.map((link) => link.download)).toEqual(["üfdp.exe"]);
  });

  it("reports what went wrong", async () => {
    network.mockRejectedValueOnce(new TypeError("no network"));
    await expect(httpBridge().saveFile(7, file)).rejects.toMatchObject({ code: "offline" });
    network.mockResolvedValueOnce(answer({ code: "timeout" }, 422));
    await expect(httpBridge().saveFile(7, file)).rejects.toMatchObject({ code: "timeout" });
  });
});

describe("events", () => {
  it("share one connection and catch up after a break", async () => {
    const bridge = httpBridge();
    const heard: string[] = [];
    const stop = [1, 2].map((n) => bridge.listen((event: Event) => heard.push(`${n} ${event.kind}`)));
    expect(Source.all.map((source) => source.path)).toEqual(["api/events"]);
    Source.all[0]!.onopen?.();
    Source.all[0]!.onmessage?.({ data: '{"kind":"accounts_changed"}' });
    expect(heard).toEqual(["1 accounts_changed", "2 accounts_changed"]);

    Source.all[0]!.onerror?.();
    expect(Source.all[0]!.close).toHaveBeenCalled();
    network.mockRejectedValueOnce(new TypeError("no network"));
    await vi.advanceTimersByTimeAsync(1_000);
    expect(Source.all).toHaveLength(1);
    network.mockImplementation(() => Promise.resolve(answer("open")));
    await vi.advanceTimersByTimeAsync(2_000);
    expect(Source.all.map((source) => source.path)).toEqual(["api/events", "api/events?again"]);

    stop.forEach((off) => off());
    expect(Source.all[1]!.close).toHaveBeenCalled();
  });
});
