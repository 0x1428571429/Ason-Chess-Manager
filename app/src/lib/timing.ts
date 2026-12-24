/** How long pairing each round took on this computer, by round. */
const key = (name: string) => `pairingTimes:${name}`;

export function pairingTimes(name: string): Record<number, number> {
  try {
    return JSON.parse(localStorage.getItem(key(name)) ?? '{}') as Record<number, number>;
  } catch {
    return {};
  }
}
export const keepPairingTime = (name: string, round: number, ms: number) =>
  localStorage.setItem(key(name), JSON.stringify({ ...pairingTimes(name), [round]: Math.round(ms) }));
