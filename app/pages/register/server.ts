// What the live page asks the arbiter's computer (S21); see docs/protocol.md.

export type Summary = {
  cap: number; taken: number; waiting: number; full: boolean; waitlist: boolean; closed: boolean;
  feeCents: number; familyOffCents: number; familyOffPercent: number; extras: { label: string; cents: number }[]; teamSeekers: boolean;
};
export type Ticket = { number: number; token: string; name: string; waiting: number; already: boolean; dueCents: number };
export type Receipt = { players: Ticket[]; totalCents: number };

export async function ask<T>(request: Record<string, unknown>): Promise<{ ok: T } | { failure: string }> {
  try {
    const reply = await fetch('register/ask', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(request) });
    return reply.ok ? { ok: (await reply.json()) as T } : { failure: (await reply.text()) || 'failed' };
  } catch {
    return { failure: 'failed' };
  }
}

export const money = (cents: number) => (cents / 100).toFixed(cents % 100 ? 2 : 0);
export const statusLink = (token: string) => `register?s=${token}`;

/** Under 18 on `today`; a year alone counts the whole year, as the core does. */
export function minor(birth: string, today = new Date().toLocaleDateString('sv')) {
  const born = /^(\d{4})(-\d\d-\d\d)?/.exec(birth.trim());
  if (!born) return false;
  const age = Number(today.slice(0, 4)) - Number(born[1]);
  return born[2] ? age - (today.slice(4) < born[2] ? 1 : 0) < 18 : age <= 18;
}
