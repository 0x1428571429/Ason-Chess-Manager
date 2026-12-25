// S21 online registration: what the window says for what the core answers.
import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import type { Tournament } from '../src/lib/api';
import { loadCore } from '../src/lib/core';
import { translator, type Key } from '../src/lib/i18n';

const wasm = readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url));
const zh = translator('zh');

async function club(form: object) {
  const core = await loadCore(new Uint8Array(wasm).buffer);
  const send = <T = Tournament[]>(name: string, args: object = {}) => core<T>({ [name]: args });
  send('load', { all: [] });
  send('create', { name: 'T', system: 'swiss', rounds: 3 });
  send('set_form', { index: 0, form, card: send('save')[0].card });
  let asked = 0;
  return {
    ask: <T>(request: object, now: string) => send<T>('public', { index: 0, request, now, seed: `bun-${++asked}` }),
    saved: () => send('save')[0],
  };
}
const player = { name: 'Ann Example', birth: '1990', sex: 'f', federation: 'CHN', contact: 'a@example.com' };

test('S21 S21-B02 from the deadline on, registration is refused as closed', async () => {
  const made = await club({ deadline: '2026-12-31T18:00' });
  expect(() => made.ask({ do: 'register', players: [player] }, '2026-12-31T18:00:00')).toThrow('closed');
  expect(zh('closed' as Key)).toBe('报名已截止。');
  made.ask({ do: 'register', players: [player] }, '2026-12-31T17:59:59');
  expect(made.saved().registrations).toHaveLength(1);
});

test('S21 T-R2-18 a sandbox payment confirms the entry', async () => {
  const made = await club({ payLink: 'https://pay.example/club', rules: { feeCents: 20000 } });
  const { players: [ticket] } = made.ask<{ players: { token: string; number: number }[] }>({ do: 'register', players: [player] }, '2026-12-20T10:00:00');
  expect(made.saved().registrations[0].signup!.confirmed).toBe(false);
  // The organizer marking it paid stands in for the payment service's notice.
  const core = await loadCore(new Uint8Array(wasm).buffer);
  core({ load: { all: [made.saved()] } });
  core({ signup: { index: 0, action: { do: 'paid', number: ticket.number } } });
  expect(core<Tournament[]>({ save: {} })[0].registrations[0].signup!.confirmed).toBe(true);
  expect(zh('suConfirmed')).toBe('已确认');
});
