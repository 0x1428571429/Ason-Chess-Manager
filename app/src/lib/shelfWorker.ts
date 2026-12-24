// What the two web builds' workers share for history and snapshots (S14).
import type { Core } from './core';

export const stamp = (call: Core) => call({ stamp: { at: Date.now() } });

/** A restore or a preview names a snapshot; its copy is put in here. */
export async function withCopy(args: Record<string, unknown>, read: (id: string) => Promise<string | undefined>) {
  const call = args.call as Record<string, { id: string; data?: string }> | string;
  if (typeof call === 'string') return args;
  const named = call.preview_snapshot ?? call.restore;
  if (named) {
    named.data = await read(named.id);
    if (named.data === undefined) throw 'badFile';
  }
  return args;
}
