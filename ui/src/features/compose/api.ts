import {
  call,
  type AttachFile,
  type ClosedDraft,
  type Draft,
  type DraftFile,
  type DraftFileContent,
  type Person,
  type RenameFile,
  type SaveDraft,
  type StartDraft,
  type UploadPiece,
} from "$lib/api";

export const startDraft = (params: StartDraft) => call<Draft>("compose.start", params);
/** Goes on with a mail from the drafts folder. */
export const openDraft = (mail: number) => call<Draft>("compose.open", { mail });
export const getDraft = (id: number) => call<Draft>("compose.get", { id });
export const saveDraft = (params: SaveDraft) => call<null>("compose.save", params);
/** Puts it into the drafts folder, or throws it away when nothing is written. */
export const closeDraft = (id: number) => call<ClosedDraft>("compose.close", { id });
export const attachFile = (params: AttachFile) => call<DraftFile>("compose.attach", params);
export const uploadPiece = (params: UploadPiece) => call<null>("compose.upload", params);
export const detachFile = (file: number) => call<null>("compose.detach", { file });
export const renameFile = (params: RenameFile) => call<null>("compose.rename", params);
/** What a file of a draft holds, to look at it. */
export const readFile = (file: number) => call<DraftFileContent>("compose.read", { file });
export const findPeople = (words: string) => call<Person[]>("compose.people", { words });
