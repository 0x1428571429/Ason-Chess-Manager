// S34 4.4: one prompt opens at one way out no more than once for an event.
import type { Tournament } from '../../lib/api';
import type { Exit, Finding } from '../../lib/quality';

const sign = (f: Finding) => `${f.id} ${f.keys.join()} ${f.players.join()}`;

/** Whether any of these has not been shown here yet; all of them now have. */
export function unread(tournament: Tournament, exit: Exit | 'trf', list: Finding[]): boolean {
  const key = `quality.shown.${tournament.id}.${exit}`;
  let seen: string[] = [];
  try { seen = JSON.parse(localStorage.getItem(key) ?? '[]') as string[]; } catch { /* starts over */ }
  const fresh = list.filter((f) => !seen.includes(sign(f)));
  if (!fresh.length) return false;
  localStorage.setItem(key, JSON.stringify([...seen, ...fresh.map(sign)].slice(-200)));
  return true;
}
