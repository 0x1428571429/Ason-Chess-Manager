// S21: what the window knows about online registration.
import type { Player, Tournament } from './api';

export interface Change { group?: string | null; club?: string | null; contact?: string | null; withdraw?: boolean }
export interface Signup {
  number: number; token: string; at: string; origin: 'online' | 'onsite' | 'import'; order: number; guardian: string; guardianConsent: boolean; minor: boolean;
  waiting: boolean; held: boolean; confirmed: boolean; pay: 'free' | 'unpaid' | 'pending' | 'paid' | 'refunded';
  dueCents: number; paidCents: number; refundedCents: number; extras: string[]; mail: 'none' | 'sent' | 'undelivered';
  remoteAt: string; arrivedAt: string; change?: Change;
}
export interface Rules {
  noWaitlist?: boolean; holdMinutes?: number | null; feeCents?: number; extras?: { label: string; cents: number }[];
  familyOffCents?: number; familyOffPercent?: number; titledFree?: boolean; earlyUntil?: string; earlyOffCents?: number;
  confirmManually?: boolean; firstRoundAt?: string; checkInMinutes?: number | null; remoteCounts?: boolean; teamSeekers?: boolean;
}

export const money = (cents: number) => (cents / 100).toFixed(cents % 100 ? 2 : 0);

/** The local time as the core reads it: `YYYY-MM-DDTHH:MM:SS`. */
export function localNow(at = new Date()) {
  const two = (n: number) => String(n).padStart(2, '0');
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}T${two(at.getHours())}:${two(at.getMinutes())}:${two(at.getSeconds())}`;
}

/** An unpaid online entry past its hold, as `Tournament::expired` has it. */
export function expired(t: Tournament, p: Player, now = Date.now()) {
  const s = p.signup;
  const hold = t.form.rules?.holdMinutes ?? 30;
  return !!s && hold > 0 && !!t.form.payLink && s.pay === 'unpaid' && s.origin === 'online' && !s.waiting && now >= Date.parse(s.at) + hold * 60_000;
}

/** Players round 1 is still waiting for (S21, 5), as `Tournament::unseen`. */
export function unseen(t: Tournament) {
  if (t.system !== 'swiss' || !t.numbering?.checkIn || t.rounds.length) return 0;
  const remote = t.form.rules?.remoteCounts;
  return t.players.filter((p) => !p.present && !(remote && p.signup?.remoteAt) && !p.requested['1']).length;
}

export const checkInCode = (s: Signup) => `AC-${s.number}-${s.token}`;
