import {
  call,
  type Account,
  type AddAccount,
  type Discovery,
  type OauthPage,
  type OauthStart,
  type Provider,
  type SignInAgain,
  type UpdateAccount,
} from "$lib/api";

export const listProviders = () => call<Provider[]>("accounts.providers");
export const discover = (address: string) => call<Discovery>("accounts.discover", { address });
export const addAccount = (params: AddAccount) => call<Account>("accounts.add", params);
export const updateAccount = (params: UpdateAccount) => call<Account>("accounts.update", params);
export const removeAccount = (id: string) => call<null>("accounts.remove", { id });
export const signInAgain = (params: SignInAgain) => call<null>("accounts.sign_in", params);
export const startOauth = (params: OauthStart) => call<OauthPage>("accounts.oauth_start", params);
export const cancelOauth = (flow: string) => call<null>("accounts.oauth_cancel", { flow });
/** Looks for new mail now, also when the last tries failed. */
export const tryAgain = (account: string) => call<null>("mail.refresh", { account });
