// Whole events, start to finish, through the same commands the screens send and
// the same Rust core, built to WebAssembly.
import { beforeAll, beforeEach, expect, test } from 'bun:test';
import { join } from 'node:path';
import type { Player, Tournament } from '../src/lib/api';
import { loadCore, type Core } from '../src/lib/core';
import { move, numberOf, typed } from '../src/lib/edit';
import { samples } from '../src/lib/samples';
import { next } from '../src/lib/steps';

let core: Core;
beforeAll(async () => {
  core = await loadCore(await Bun.file(join(import.meta.dir, '../src/demo/op_web.wasm')).arrayBuffer());
});
beforeEach(() => { core({ load: { all: [] } }); });

const send = (name: string, args: object = {}) => core<Tournament[]>({ [name]: args });
const one = (name: string, args: object = {}, index = 0) => send(name, { index, ...args })[index];
const now = () => send('list')[0];

/** Every open board gets a result, in a fixed pattern. */
function playOut(t: Tournament) {
  const round = t.rounds.length - 1;
  t.rounds[round].boards.forEach((board, i) => {
    if (!board.result) t = one('set_result', { round, board: i, result: (['whiteWins', 'draw', 'blackWins'] as const)[i % 3] });
  });
  return t;
}

const roster = Array.from({ length: 12 }, (_, i) => `Player ${i + 1}, ${1900 - i * 40}`).join('\n');

test('a club weekend: from an empty list to published results', () => {
  send('create', { name: 'Club Open', system: 'swiss', rounds: 3 });
  expect(next(now()).text).toBe('nextDetails');
  let t = now();
  t = one('set_options', { info: { ...t.info, startDate: '2027-01-09' }, rounds: 3, cycles: 1, protectClub: false, accelerated: false, tieBreaks: [], rateSpecial: false });
  expect(next(t).text).toBe('nextInvite');

  t = one('add_players', { text: roster });
  expect(t.players).toHaveLength(12);
  expect(next(t).text).toBe('nextCheckIn');

  // Two do not turn up: they sit the first round out.
  for (let number = 1; number <= 10; number++) {
    t = one('update_player', { number, player: { ...t.players[number - 1], present: true, paid: true } });
  }
  t = one('bench_absent');
  expect(next(t)).toEqual({ text: 'nextFirstRound', pair: true });

  t = one('pair');
  expect(t.rounds[0].boards).toHaveLength(5);
  expect(next(t)).toEqual({ text: 'nextResults', n: 5, goto: 'pairings' });
  t = playOut(t);
  expect(next(t)).toEqual({ text: 'nextPair', n: 2, pair: true });

  // One asks for a half point in round 2 and one leaves before round 3.
  t = one('update_player', { number: 3, player: { ...t.players[2], requested: { 2: 'half' } } });
  t = playOut(one('pair'));
  t = one('update_player', { number: 4, player: { ...t.players[3], withdrawn: true } });
  t = playOut(one('pair'));
  expect(t.rounds).toHaveLength(3);
  expect(t.rounds[2].boards.flatMap((b) => [b.white, b.black])).not.toContain(4);
  expect(next(t).text).toBe('nextPublish');
  expect(t.standings).toHaveLength(12);

  // Nobody met twice.
  const met = t.rounds.flatMap((r) => r.boards.map((b) => [b.white, b.black].sort((a, b) => a - b).join('-')));
  expect(new Set(met).size).toBe(met.length);

  const trf = core<{ text: string }>({ export: { index: 0, kind: 'trf' } }).text;
  const again = send('import_tournament', { text: trf })[1];
  expect(again.standings.map((s) => s.points)).toEqual(t.standings.map((s) => s.points));
  expect(core<{ text: string }>({ export: { index: 0, kind: 'html' } }).text).toContain('Club Open');
});

test('registrations are reviewed, payments matched, and a wrong one taken back', () => {
  const [registering] = samples('en');
  let t = send('import_tournament', { text: JSON.stringify(registering) })[0];
  const players = t.players.length;
  expect(next(t).text).toBe('nextReview');
  t = one('decide_registration', { place: 0, accept: true });
  t = one('decide_registration', { place: 0, accept: false });
  expect([t.players.length, t.registrations.length]).toEqual([players + 1, 0]);
  t = send('undo')[0];
  expect(t.registrations).toHaveLength(1);
  t = send('redo')[0];
  expect(t.registrations).toHaveLength(0);
});

test('every mistake can be undone, and a refused command is not a step', () => {
  send('create', { name: 'Mistakes', system: 'swiss', rounds: 3 });
  one('add_players', { text: roster });
  one('pair');
  const paired = now();
  one('set_result', { round: 0, board: 0, result: 'whiteWins' });
  const scored = now();
  one('delete_last_round');
  send('delete_tournament', { index: 0 });
  expect(send('list')).toHaveLength(0);

  expect(send('undo')).toEqual([expect.objectContaining({ name: 'Mistakes', rounds: [] })]);
  expect(send('undo')[0]).toEqual(scored);
  expect(send('undo')[0]).toEqual(paired);
  expect(send('redo')[0]).toEqual(scored);

  // Refused: round 1 still has open boards. The next undo is the result's.
  expect(() => one('pair')).toThrow();
  expect(send('undo')[0]).toEqual(paired);
});

test('a cancelled event takes no pairing until it is restored', () => {
  send('create', { name: 'Off', system: 'swiss', rounds: 3 });
  one('add_players', { text: roster });
  one('set_cancelled', { cancelled: true });
  expect(next(now()).text).toBe('nextRestore');
  expect(() => one('pair')).toThrow('cancelled');
  one('set_cancelled', { cancelled: false });
  expect(one('pair').rounds).toHaveLength(1);
});

test('a round robin plays everyone once', () => {
  send('create', { name: 'Six', system: 'roundRobin', rounds: 1 });
  let t = one('add_players', { text: roster.split('\n').slice(0, 6).join('\n') });
  for (let round = 0; round < 5; round++) t = playOut(one('pair'));
  const met = t.rounds.flatMap((r) => r.boards.map((b) => [b.white, b.black].sort((a, b) => a - b).join('-')));
  expect(new Set(met).size).toBe(15);
  expect(() => one('pair')).toThrow();
});

test('typing over a cell changes that field and nothing else', () => {
  send('create', { name: 'Cells', system: 'swiss', rounds: 3 });
  let t = one('add_players', { text: roster });
  const player = t.players[0] as Player;
  t = one('update_player', { number: 1, player: typed(player, 'rating', ' 1555 ')! });
  // The lower rating moves them down the list, and everyone above renumbers.
  const lower = { ...player, rating: 1555 };
  expect(t.players[numberOf(t.players, lower) - 1]).toEqual(lower);
  expect(numberOf(t.players, lower)).toBeGreaterThan(1);
  expect(t.players).toHaveLength(12);
  expect(typed(player, 'rating', 'abc')).toBeNull();
  expect(typed(player, 'rating', '')!.rating).toBeNull();
  expect(() => one('update_player', { number: 1, player: typed(t.players[0], 'name', '  ')! })).toThrow();
  expect(move([5, 2, 9], { number: 2, field: 'name' }, 'down')).toEqual({ number: 9, field: 'name' });
  expect(move([5], { number: 5, field: 'name' }, 'right')).toEqual({ number: 5, field: 'rating' });
  expect(move([5], { number: 5, field: 'club' }, 'right')).toBeNull();
});

test('a thousand players: paired, scored, paired again', () => {
  const large = samples('en')[3];
  send('import_tournament', { text: JSON.stringify(large) });
  const time = <T>(label: string, f: () => T) => {
    const from = performance.now();
    const out = f();
    console.log(`${label}: ${Math.round(performance.now() - from)} ms`);
    return out;
  };
  let t = time('pair round 1', () => one('pair'));
  expect(t.rounds[0].boards).toHaveLength(500);
  time('one result', () => one('set_result', { round: 0, board: 0, result: 'draw' }));
  time('undo', () => send('undo'));
});

// What a single edit costs when the list holds ten thousand players.
test('ten thousand players stay editable', () => {
  const large = samples('en')[3];
  large.players = Array.from({ length: 10_000 }, (_, i) => ({ ...large.players[i % 1000], name: `P ${i}` }));
  let t = send('import_tournament', { text: JSON.stringify(large) })[0];
  const from = performance.now();
  t = one('update_player', { number: 1, player: { ...t.players[0], present: true } });
  console.log(`one check-in at 10,000: ${Math.round(performance.now() - from)} ms`);
  expect(t.players[0].present).toBeTrue();
  expect(() => one('pair')).toThrow('tooManyPlayers');
});
