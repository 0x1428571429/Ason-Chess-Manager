// S34 acceptance: events made through the WebAssembly core, and what the
// interface would say about them in Chinese.
import { readFileSync } from 'node:fs';
import type { GameResult, Tournament } from '../src/lib/api';
import { loadCore } from '../src/lib/core';
import { translator } from '../src/lib/i18n';
import { sentence, type Finding } from '../src/lib/quality';

export const zh = translator('zh');
const AT = Date.parse('2026-12-24T08:00:00Z');
const wasm = () => new Uint8Array(readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url))).buffer;

export const list = (count: number, from = 1, prefix = 'Player') => Array.from({ length: count }, (_, i) => `${prefix}${from + i}, ${2400 - i}`).join('\n');

/** A FIDE list of December 2026 holding `rows` of [id, name, standard rating]. */
function listFile(rows: [number, string, number][]) {
  const head = ['ID Number'.padEnd(15), 'Name'.padEnd(61), 'Fed '.padEnd(4), 'Sex '.padEnd(4), 'Tit  WTit ', 'SRtng '.padEnd(6), 'B-day'].join('');
  const lines = rows.map(([id, name, rating]) => [String(id).padEnd(15), name.padEnd(61), 'CHN '.padEnd(4), 'M   ', ' '.repeat(10), String(rating).padEnd(6), '2000'].join(''));
  return new TextEncoder().encode([head, ...lines, ''].join('\n'));
}

export async function bench() {
  const core = await loadCore(wasm());
  let all: Tournament[] = core<Tournament[]>({ load: { all: [] } });
  const change = (name: string, args: object = {}) => (all = core<Tournament[]>({ [name]: args }));
  const online = <T = Record<string, unknown>>(index: number, call: object) => {
    const made = core<{ answer: T; all: Tournament[] }>({ online: { index, call } });
    all = made.all;
    return made.answer;
  };

  const set = (index: number, patch: Record<string, unknown>, rounds?: number) => {
    const t = all[index];
    change('set_options', {
      index, info: { ...t.info, ...patch }, rounds: rounds ?? t.roundsPlanned, cycles: t.cycles, protectClub: t.protectClub,
      accelerated: t.accelerated, tieBreaks: t.tieBreaks, rateSpecial: t.rateSpecial,
    });
  };

  const bench = {
    get all() { return all; },
    change, online, set,
    lists(rows: [number, string, number][]) {
      core.stage(listFile(rows));
      core({ rating_import: { upload: { kind: 'fide', origin: { date: '2026-12-10', month: '2026-12' } } } });
    },
    draft: (players: object[], text = '') => core<Finding[]>({ quality_draft: { players, text } }),
    /** A new event; its index. */
    make({ name = 'Sample Open 2026', rounds = 9, players = list(8), info = {} }: { name?: string; rounds?: number; players?: string; info?: Record<string, unknown> } = {}) {
      change('create', { name, system: 'swiss', rounds });
      const index = all.length - 1;
      set(index, info);
      if (players) change('add_players', { index, text: players });
      return index;
    },
    find: (index: number) => core<Finding[]>({ quality: { index, today: '2026-12-24', account: 'Org' } }),
    ids: (index: number) => bench.find(index).map((f) => f.id),
    one: (index: number, id: string) => bench.find(index).find((f) => f.id === id),
    says: (index: number, id: string) => {
      const f = bench.one(index, id);
      return f ? sentence(zh, f, all[index]) : undefined;
    },
    act: (index: number, act: object) => change('quality_act', { index, act }),
    ignore: (index: number, id: string) => bench.act(index, { do: 'ignore', keys: bench.one(index, id)!.keys }),
    publish(index: number) {
      // The stand-in for the service, which has no server yet.
      online(index, { op: 'connect' });
      return online<{ ok?: boolean; refused?: string; number?: string; findings?: Finding[] }>(index, { op: 'publish', account: 'Org', at: AT });
    },
    owned: () => online<{ events: unknown[] }>(0, { op: 'owned', account: 'Org' }).events.length,
    /** What the service holds under the event's number. */
    sent: (index: number) => {
      const number = (all[index].office?.online?.number) ?? '';
      return online<{ snapshot: { info: Record<string, unknown> } }>(index, { op: 'view', number }).snapshot;
    },
    /** Pairs one round and records `boards` of its results, every one unless said. */
    round(index: number, boards?: number) {
      change('pair', { index });
      const at = all[index].rounds.length - 1;
      all[index].rounds[at].boards.slice(0, boards).forEach((_, board) => {
        change('set_result', { index, round: at, board, result: (['whiteWins', 'draw', 'blackWins'] satisfies GameResult[])[(at + board) % 3] });
      });
    },
  };
  return bench;
}

/** Players given field by field, so that nothing is read out of a name. */
export async function entered(people: Record<string, unknown>[], info: Record<string, unknown> = { startDate: '2026-12-20' }) {
  const b = await bench();
  b.make({ players: list(people.length), info });
  people.forEach((fields, i) => {
    // A new rating moves a player, so each is found by the name it was entered under.
    const at = b.all[0].players.findIndex((p) => p.name === `Player${i + 1}`);
    b.change('update_player', { index: 0, number: at + 1, player: { ...b.all[0].players[at], rating: 2400 - i, ...fields } });
  });
  return b;
}
