import { call, type Outbox, type Planned } from "$lib/api";

/** Lets a finished mail leave at this time. Null means right away. Also changes the time and brings a removed one back. */
export const planMail = (id: number, at: number | null) => call<Planned>("schedule.add", at === null ? { id } : { id, at });
export const listOutbox = (account?: string) => call<Outbox>("schedule.list", { account });
/** The person opens it to change it, so it must not leave meanwhile. */
export const pauseMail = (id: number) => call<null>("schedule.pause", { id });
/** It is not planned any more and is a draft again. */
export const takeBack = (id: number) => call<null>("schedule.take_back", { id });
export const removePlanned = (id: number) => call<null>("schedule.remove", { id });
export const dismissReminder = (id: number) => call<null>("schedule.dismiss", { id });
export const remindAt = (id: number, at: number) => call<null>("schedule.remind", { id, at });
