// What the phone pages ask the desktop app over the local network.
export type Result = 'whiteWins' | 'draw' | 'blackWins' | 'whiteForfeitWin' | 'blackForfeitWin' | 'doubleForfeit'
  | 'whiteWinUnrated' | 'drawUnrated' | 'blackWinUnrated' | 'halfZero' | 'zeroHalf' | 'zeroZero';

export const SHOWN: Record<Result, string> = {
  whiteWins: '1 – 0', draw: '½ – ½', blackWins: '0 – 1', whiteForfeitWin: '+ – −', blackForfeitWin: '− – +', doubleForfeit: '− – −',
  whiteWinUnrated: '1 – 0 ⁿ', drawUnrated: '½ – ½ ⁿ', blackWinUnrated: '0 – 1 ⁿ', halfZero: '½-0', zeroHalf: '0-½', zeroZero: '0-0',
};

export interface Board { state: 'open' | 'confirmed' | 'roundOver'; round: number; number: number; white: string; black: string }
export interface DeputyBoard { board: number; number: number; white: number; black: number; whiteName: string; blackName: string; result: Result | null; waiting: boolean }
export interface DeputyView { name: string; event: string; round: number; from: number; to: number; boards: DeputyBoard[] }
export interface Entry { key: string; round: number; board: number; white: number; black: number; result: Result; at: number }

/** The server's reason, or "offline" when it was not reached. */
export class Refused extends Error {}

export async function ask<T>(path: string, body: unknown): Promise<T> {
  let response: Response;
  try {
    response = await fetch(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body), signal: AbortSignal.timeout(5000) });
  } catch {
    throw new Refused('offline');
  }
  const answer = await response.json().catch(() => null) as { error?: string } | null;
  if (!response.ok) throw new Refused(answer?.error ?? 'offline');
  return answer as T;
}

/** A mark of this phone's own, so an upload sent twice counts once. Pages on a
 *  plain local address have no `randomUUID`. */
export const mark = () => Array.from(crypto.getRandomValues(new Uint8Array(12)), (b) => b.toString(16).padStart(2, '0')).join('');
