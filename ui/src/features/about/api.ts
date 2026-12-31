import { call, CallError, host, type Updates } from "$lib/api";

export const updateState = () => call<Updates>("updates.state");
/** Lets the engine look for new versions by itself from now on. Once is enough. */
export const watchUpdates = () => call<Updates>("updates.watch");
/** Looks now, unless the last look is younger than a minute or GitHub asked to wait. */
export const checkUpdates = () => call<Updates>("updates.check");
/** Fetches the newest version in the background. */
export const downloadUpdate = () => call<Updates>("updates.download");
export const setAutoUpdate = (on: boolean) => call<Updates>("updates.auto", { on });

/** Installs the version that is ready. False when Android first wants Parcel to be allowed to install apps. */
export async function installUpdate(): Promise<boolean> {
  const install = host().installUpdate;
  if (!install) throw new CallError({ code: "unsupported" });
  try {
    return await install();
  } catch (error) {
    throw CallError.from(error);
  }
}
