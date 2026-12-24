// The rating lists of the web builds, held by the core in their worker and
// kept in the browser's own database.
import { readAt, write } from './browserStore';
import type { Core } from './core';

let loaded: Promise<void> | undefined;

/** Reads what was stored, the first time the lists are asked for. */
export function load(call: Core, key: string) {
  return (loaded ??= readAt(key).then((saved) => { if (saved) call({ rating_load: saved }); }));
}

/** Any rating command; a change to the lists is answered once it is stored. */
/** An import looks up the rating lists, which are loaded on first use. */
export const wantsLists = (command: string, args: Record<string, unknown>) =>
  command.startsWith('organize') && /^import/.test((args.call as { call: string }).call);

export async function rating(call: Core, command: string, args: Record<string, unknown>, key: string): Promise<unknown> {
  await load(call, key);
  const { bytes, ...rest } = args;
  if (bytes) call.stage(bytes as Uint8Array);
  const value = call<unknown>({ [command]: rest });
  const preview = (args.upload as { kind: string } | undefined)?.kind === 'preview';
  if (command === 'rating_manage' || (command === 'rating_import' && !preview)) {
    await write(call({ rating_save: {} }), key).catch(() => { loaded = undefined; throw 'notStored'; });
  }
  return value;
}
