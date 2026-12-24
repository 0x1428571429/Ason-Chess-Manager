// Reads published events (docs/event-format.md). It stands on its own: this
// file and its three small libraries are all a program needs to receive events,
// in a browser, Bun, Node or React Native.
import { gcm } from '@noble/ciphers/aes';
import { ed25519 } from '@noble/curves/ed25519';
import { inflateSync } from 'fflate';

const MAX_JSON = 16 * 1024 * 1024;

export type Keys = { encryption: Record<number, Uint8Array>; signing: Record<number, Uint8Array> };
export type Copy = { id: string; revision: number; updatedAt: string; status: string; [field: string]: unknown };

/** The contents, once it is certain that the publisher made them. */
export function unseal(file: Uint8Array, keys: Keys): any {
  if (file.length < 100 || new TextDecoder().decode(file.subarray(0, 4)) !== 'ASEV') throw new Error('notSealed');
  if (file[4] !== 1) throw new Error('newer');
  const signed = file.subarray(0, -64);
  const signer = keys.signing[file[6]!];
  if (!signer) throw new Error('unknownKey');
  if (!ed25519.verify(file.subarray(-64), signed, signer, { zip215: false })) throw new Error('badSignature');
  if (file[7] !== 1) throw new Error('newer');
  const key = keys.encryption[file[5]!];
  if (!key) throw new Error('unknownKey');
  const packed = gcm(key, file.subarray(8, 20), file.subarray(0, 20)).decrypt(signed.subarray(20));
  const json = inflateSync(packed);
  if (json.length > MAX_JSON) throw new Error('tooBig');
  return JSON.parse(new TextDecoder().decode(json));
}

export function open(file: Uint8Array, keys: Keys): Copy {
  const event = unseal(file, keys);
  if (event.format !== 'open-pairing.share') throw new Error('notAnEvent');
  if (event.version !== 3) throw new Error('newer');
  return event;
}

/** Which copy to keep: the one already there, or the one that just came in. */
export function newer(have: Copy | undefined, got: Copy, asked: string): Copy | undefined {
  if (got.id !== asked) return have;
  if (!have || got.revision > have.revision) return got;
  return got.revision === have.revision && got.updatedAt > have.updatedAt ? got : have;
}

/**
 * Asks every place at once and keeps the best copy: the web, computers on the
 * local network, whatever is there. One that is off, slow, out of date or lying
 * changes nothing as long as one good copy is found, or was there before.
 */
export async function fetchBest(places: string[], id: string, keys: Keys, have?: Copy, wait = 3000): Promise<Copy | undefined> {
  const found = await Promise.allSettled(
    places.map(async (place) => {
      const answer = await fetch(`${place}/v1/events/${id}`, { signal: AbortSignal.timeout(wait) });
      if (!answer.ok) throw new Error(`${answer.status}`);
      return open(new Uint8Array(await answer.arrayBuffer()), keys);
    }),
  );
  return found.reduce((best, f) => (f.status === 'fulfilled' ? newer(best, f.value, id) : best), have);
}
