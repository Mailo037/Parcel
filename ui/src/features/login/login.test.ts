import { afterEach, describe, expect, it, vi } from "vitest";
import { CallError } from "$lib/api";
import { longEnough } from "./api";
import { Attempt, waitText } from "./entry.svelte";

describe("a password", () => {
  it("is counted in letters, however the keyboard writes them", () => {
    expect(["0123456789", "012345678", "e\u0301".repeat(9), "🐟".repeat(9), "🐟".repeat(10)].map(longEnough)).toEqual([
      true,
      false,
      false,
      false,
      true,
    ]);
  });
});

describe("a wrong password", () => {
  afterEach(() => vi.useRealTimers());

  it("counts the wait down and lets nothing through until then", async () => {
    vi.useFakeTimers();
    const attempt = new Attempt();
    const send = vi.fn().mockResolvedValue({ kind: "wrong", wait: 5 });
    expect(await attempt.run(send, "Wrong")).toBe(false);
    expect([attempt.problem, attempt.wait]).toEqual(["Wrong", 5]);
    await vi.advanceTimersByTimeAsync(3_100);
    expect(attempt.wait).toBe(2);
    await attempt.run(send, "Wrong");
    expect(send).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(2_000);
    expect(attempt.wait).toBe(0);
    send.mockResolvedValue({ kind: "done" });
    expect(await attempt.run(send, "Wrong")).toBe(true);
    expect(attempt.problem).toBe("");
  });

  it("says when the server cannot be reached", async () => {
    const attempt = new Attempt();
    await attempt.run(() => Promise.reject(new CallError({ code: "offline" })), "Wrong");
    expect([attempt.problem, attempt.busy]).toEqual(["No connection. Check your internet", false]);
  });

  it("names long waits in minutes", () => {
    expect([1, 60, 61, 600].map(waitText)).toEqual([
      "Try again in 1 second",
      "Try again in 60 seconds",
      "Try again in 2 minutes",
      "Try again in 10 minutes",
    ]);
  });
});
