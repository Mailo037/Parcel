import { call, type LoginAnswer, type LoginStatus } from "$lib/api";

/** Keyboards write letters such as "é" in two ways. They have to end up as the same password. */
const same = (password: string) => password.normalize("NFC");

export const loginStatus = () => call<LoginStatus>("login.status");
export const setUp = (code: string, password: string) => call<LoginAnswer>("login.setup", { code, password: same(password) });
export const enter = (password: string) => call<LoginAnswer>("login.enter", { password: same(password) });
export const changePassword = (old: string, password: string) => call<LoginAnswer>("login.change", { old: same(old), new: same(password) });
export const leave = () => call<null>("login.leave");
export const leaveEverywhere = () => call<null>("login.leave_everywhere");

/** The server refuses shorter ones too. */
export const longEnough = (password: string): boolean => Array.from(same(password)).length >= 10;
