// The shared fixtures (spec 14.3) for the window tests: the copies under
// `fixtures/`, built and checked by crates/core/tests/fx. Nothing is made here,
// so the two sides cannot drift apart. What is missing is listed in fx/mod.rs.
import { readFileSync } from 'node:fs';
import type { Page } from '@playwright/test';
import type { GameResult, Tournament } from '../src/lib/api';
import { loadCore } from '../src/lib/core';
import { open } from './event';

export type Fixture = 'FX-01' | 'FX-02' | 'FX-03' | 'FX-06' | 'FX-06b' | 'FX-08' | 'FX-09';

const file = (name: string) => readFileSync(new URL(`../../fixtures/${name}`, import.meta.url));
export const text = (name: string) => file(name).toString('utf8');
export const json = (name: Fixture | 'FX-02@R9') => JSON.parse(text(`${name}.json`)) as Tournament;

/** FX-12, the FIDE rating list of one month. */
export const fx12 = (month: '2026-11' | '2026-12') => file(`FX-12-${month}.txt`);

/** FX-02@Rk: rounds 1 to `k` paired and played. */
export function at(k: number): Tournament {
  const t = json('FX-02@R9');
  // What the later rounds left in the desk goes with them.
  const upTo = <T>(by: Record<string, T> | undefined) => Object.fromEntries(Object.entries(by ?? {}).filter(([r]) => Number(r) <= k));
  const desk = { ...t.desk, traces: upTo(t.desk.traces), published: t.desk.published.filter((r) => r <= k), publication: upTo(t.desk.publication) };
  return { ...t, desk, rounds: t.rounds.slice(0, k) };
}

/**
 * The core holding one fixture: what `open` of event.ts takes. `fx('FX-03')`,
 * `fx(at(5))`, or `fx(at(5), { next: true })` for FX-02@R5+.
 */
export async function fx(what: Fixture | Tournament, { next = false } = {}) {
  const core = await loadCore(new Uint8Array(readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url))).buffer);
  const send = <T = Tournament[]>(name: string, args: object = {}) => core<T>({ [name]: args });
  send('load', { all: [typeof what === 'string' ? json(what) : what] });
  if (next) send('pair', { index: 0 });
  return {
    send,
    set: (round: number, board: number, result: GameResult) => send('set_result', { index: 0, round: round - 1, board: board - 1, result }),
    saved: () => send<object[]>('save'),
  };
}

/** Opens the app on a fixture, on its pairings. */
export async function openFx(page: Page, what: Fixture | Tournament, options?: { next?: boolean }) {
  const made = await fx(what, options);
  await open(page, made);
  return made;
}
