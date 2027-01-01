import { CallError, type SetAutoUpdate, type Updates } from "$lib/api";
import { emit, type Demo } from "$lib/api/demo";

const words = new URLSearchParams(location.search);
const platform = words.get("platform");
const SIZE = 38_400_000;
const STEP = 1_600_000;
const NOTES =
  "### New\n\n- Parcel updates itself in the app\n- A page about Parcel in the settings\n\n### Fixed\n\n- Long subjects break in the list";
/** A version in between, which this one skipped. */
const EARLIER = { version: "0.1.1", notes: "- Flags beside every language\n- Undo stays longer after Send" };

/** `update` in the address: a new version is out. */
const state: Updates = {
  version: "0.1.0",
  supported: platform === "windows" || platform === "android" || platform === "ios",
  auto: true,
  phase: { kind: "idle" },
  checked_at: Date.now() - 3 * 3600_000,
};
let out = words.has("update");

const tell = () => emit({ kind: "feature", name: "updates", data: { kind: "changed" } });
const wait = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));

function newer(): void {
  if (out && state.supported)
    state.newer = { version: "0.2.0", notes: NOTES, published: new Date().toISOString(), size: SIZE, earlier: [EARLIER] };
}

async function download(): Promise<void> {
  if (!state.newer || state.phase.kind === "downloading") return;
  for (let done = 0; done < SIZE; done += STEP) {
    state.phase = { kind: "downloading", done, total: SIZE };
    tell();
    await wait(120);
  }
  state.phase = { kind: "ready" };
  tell();
}

async function check(): Promise<void> {
  state.phase = { kind: "checking" };
  tell();
  await wait(900);
  state.checked_at = Date.now();
  state.phase = { kind: "idle" };
  // Looking finds the new version, so the demo shows how it arrives.
  out = true;
  newer();
  tell();
  if (state.auto) void download();
}

export const demo: Demo = {
  calls: {
    "updates.state": () => state,
    "updates.watch": () => {
      newer();
      if (state.newer && state.auto) void download();
      return state;
    },
    "updates.check": () => {
      if (!state.supported) throw new CallError({ code: "unsupported" });
      void check();
      return { ...state, phase: { kind: "checking" } };
    },
    "updates.download": () => {
      void download();
      return state;
    },
    "updates.auto": ({ on }: SetAutoUpdate) => {
      state.auto = on;
      if (on) void download();
      return state;
    },
  },
};
