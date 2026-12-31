import { CallError, type Bridge } from "./bridge";

export { CallError, type Allowed, type Bridge, type Edges, type Feel, type Phone, type Platform } from "./bridge";
export type * from "./types.gen";

let bridge: Bridge | undefined;

/** Picks the way to the mail engine. Runs once, before anything is drawn. */
export async function connect(): Promise<Bridge> {
  if (__DEMO__) bridge = await (await import("./demo")).demoBridge();
  else if ("__TAURI_INTERNALS__" in window) bridge = await (await import("./native")).nativeBridge();
  else bridge = (await import("./http")).httpBridge();
  return bridge;
}

export function use(other: Bridge): void {
  bridge = other;
}

export function host(): Bridge {
  if (!bridge) throw new Error("connect() has to run first");
  return bridge;
}

/** Calls the mail engine. Features wrap this in typed functions in their own `api.ts`. */
export async function call<T>(method: string, params: unknown = {}): Promise<T> {
  try {
    return (await host().call(method, params)) as T;
  } catch (error) {
    throw CallError.from(error);
  }
}
