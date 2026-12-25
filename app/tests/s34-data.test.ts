// S34 6 and 8.2: the publication as data and what reaches it. Invented players only.
import { readFileSync } from 'node:fs';
import { expect, test } from 'bun:test';
import { NUMBERING } from '../src/lib/api';
import { bench, list, zh } from './s34';

type Data = {
  format: string; publishedAt: string;
  tournament: Record<string, unknown> & { publishId: string; currentRound: number };
  players: { id: string; startNo: number }[];
  rounds: { round: number; status: string; boards: { board: number; white: string; black: string; result: string | null }[]; unpaired: { player: string; kind: string }[] }[];
  standings: { afterRound: number; rows: { rank: number; tied: boolean; player: string }[] }[];
  corrections: { round: number; board: number; old: string; new: string; reason: string; at: string }[];
};
type Bench = Awaited<ReturnType<typeof bench>>;

const AT = Date.parse('2026-12-24T09:00:00Z');
const number = (b: Bench, index = 0) => b.all[index]!.office!.online!.number;
const data = (b: Bench, index = 0) => b.online<Data>(index, { op: 'data', number: number(b, index) });

async function played(rounds: number, players = 16, planned = 9, name = 'Sample Open 2026') {
  const b = await bench();
  b.make({ name, players: list(players), rounds: planned, info: { startDate: '2026-12-20', endDate: '2026-12-28', organizer: 'Sample Club', arbiter: 'Arbiter Test' } });
  for (let i = 0; i < rounds; i++) b.round(0);
  return b;
}

/** A second event made by copying the first, as an organiser does for a new group. */
const copyOf = (b: Bench, name: string) => { b.change('organize', { call: { call: 'copy', index: 0, name, players: true, results: false } }); return b.all.length - 1; };

test('S34 T-Q-02 a copied event with a new title is still recognised, and updating keeps one', async () => {
  const b = await played(0);
  b.publish(0);
  const copy = copyOf(b, 'Sample Open 2026 B');
  b.change('add_players', { index: copy, text: 'Extra, One, 1500' });
  const first = b.publish(copy);
  expect(first.refused).toBe('quality');
  expect(first.findings!.map((f) => f.id)).toContain('p01');
  b.online(copy, { op: 'adopt', number: number(b), account: 'Org', at: AT });
  expect(b.publish(copy).refused).toBeUndefined();
  expect(b.owned()).toBe(1);
});

// Invented lists of the sizes the spec's real pair had; the real lists are not used.
test('S34 T-Q-03 the second of two near identical lists is stopped, and its title cleaned', async () => {
  const b = await played(0, 103, 9, 'Sample Open 2026');
  b.publish(0);
  const second = b.make({ name: '♔♕ Sample Open 2026 ♛♚', players: list(104), info: { startDate: '2026-12-20', endDate: '2026-12-28' } });
  expect(b.publish(second).findings!.map((f) => f.id)).toContain('p01');
  b.act(second, { do: 'stripTitle' });
  expect(b.all[second]!.name).toBe('Sample Open 2026');
});

test('S34 T-Q-07 four games open in round 6: the round is in progress and standings stop at 5', async () => {
  const b = await played(5);
  b.round(0, 4);
  b.publish(0);
  const made = data(b);
  expect(made.rounds.at(-1)).toMatchObject({ round: 6, status: 'in_progress' });
  expect(made.rounds.at(-1)!.boards.filter((g) => g.result === null)).toHaveLength(4);
  expect(made.standings.at(-1)!.afterRound).toBe(5);
});

type Schema = { type?: string | string[]; required?: string[]; properties?: Record<string, Schema>; additionalProperties?: boolean; items?: Schema; enum?: unknown[]; const?: unknown; pattern?: string };

/** The few words of JSON Schema the file uses. */
function faults(value: unknown, schema: Schema, at = '$'): string[] {
  if ('const' in schema && value !== schema.const) return [`${at} is not ${String(schema.const)}`];
  if (schema.enum && !schema.enum.includes(value)) return [`${at} is ${String(value)}`];
  const kind = value === null ? 'null' : Array.isArray(value) ? 'array' : Number.isInteger(value) ? 'integer' : typeof value;
  const allowed = schema.type === undefined ? undefined : [schema.type].flat();
  if (allowed && !allowed.includes(kind) && !(kind === 'integer' && allowed.includes('number'))) return [`${at} is ${kind}`];
  if (schema.pattern && typeof value === 'string' && !new RegExp(schema.pattern).test(value)) return [`${at} reads ${value}`];
  if (kind === 'array' && schema.items) return (value as unknown[]).flatMap((v, i) => faults(v, schema.items!, `${at}[${i}]`));
  if (kind !== 'object') return [];
  const object = value as Record<string, unknown>;
  const known = schema.properties ?? {};
  return [
    ...(schema.required ?? []).filter((k) => !(k in object)).map((k) => `${at}.${k} is missing`),
    ...(schema.additionalProperties === false ? Object.keys(object).filter((k) => !(k in known)).map((k) => `${at}.${k} is not in the schema`) : []),
    ...Object.entries(known).flatMap(([k, s]) => (k in object ? faults(object[k], s, `${at}.${k}`) : [])),
  ];
}
const schema = JSON.parse(readFileSync(new URL('../../docs/osm-publish-1.schema.json', import.meta.url), 'utf8')) as Schema;

/** Every field name, at any depth. */
const names = (value: unknown): string[] => (value && typeof value === 'object'
  ? [...new Set(Object.entries(value).flatMap(([k, v]) => [...(Array.isArray(value) ? [] : [k]), ...names(v)]))].sort() : []);

test('S34 T-Q-10 the data passes its schema, with the same names whatever language the event is in', async () => {
  const [latin, chinese] = [await played(3), await played(3, 16, 9, '测试公开赛 2026')];
  for (const b of [latin, chinese]) {
    b.publish(0);
    expect(faults(data(b), schema)).toEqual([]);
  }
  expect(names(data(chinese))).toEqual(names(data(latin)));
});

test('S34 T-Q-12 a copy, a split and a new event from a template carry no publish number', async () => {
  const b = await played(0);
  b.publish(0);
  const copy = copyOf(b, 'Copy 2026');
  expect(b.all[copy]!.office?.online?.number ?? '').toBe('');
  b.change('organize', { call: { call: 'split', index: 0, plan: { by: 'rating', bounds: [2392] }, names: ['A 2026', 'B 2026'], keep: true } });
  b.change('organize', { call: { call: 'create', name: 'From template 2026', settings: b.all[0] } });
  expect(b.all.filter((t) => t.office?.online?.number).length).toBe(1);
});

test('S34 T-Q-13 one publication has one time and one round of standings', async () => {
  const b = await played(5);
  b.publish(0);
  const made = data(b);
  expect(made.publishedAt).toBe('2026-12-24T08:00:00+00:00');
  expect(made.standings.at(-1)!.afterRound).toBe(5);
  expect(JSON.stringify(made).match(/publishedAt|sentAt/g)).toEqual(['publishedAt']);
});

test('S34 T-Q-14 a published result that is changed is listed with its reason', async () => {
  const b = await played(2);
  b.publish(0);
  b.change('correct_result', { index: 0, round: 0, board: 0, result: 'draw' });
  b.online(0, { op: 'publish', account: 'Org', at: AT, reason: 'scoresheet read again' });
  expect(data(b).corrections).toContainEqual({ round: 1, board: 1, old: '1-0', new: '½-½', reason: 'scoresheet read again', at: '2026-12-24T09:00:00+00:00' });
});

test('S34 T-Q-17 ids stay through a late entry and a renumbering, starting numbers never repeat', async () => {
  const b = await played(1, 40);
  b.publish(0);
  const before = new Map(b.all[0]!.players.map((p) => [p.name, p.publicId]));
  b.change('add_players', { index: 0, text: 'Late, Comer, 2500', late: { from: 2 }, at: '2026-12-24T09:00:00Z' });
  b.online(0, { op: 'publish', account: 'Org', at: AT });
  const made = data(b);
  expect(made.players.map((p) => p.startNo).sort((a, b) => a - b)).toEqual(Array.from({ length: 41 }, (_, i) => i + 1));
  expect(new Set(made.players.map((p) => p.id)).size).toBe(41);
  for (const p of b.all[0]!.players) if (before.has(p.name)) expect(p.publicId).toBe(before.get(p.name)!);
  b.change('sort_numbers', { index: 0, rules: NUMBERING, keep: false, reason: 'late entry', at: '2026-12-24T09:00:00Z' });
  // The renumbering is on record, and the ids went with their players.
  expect(b.all[0]!.players[0]!.name).toContain('Late');
  expect(JSON.stringify(b.all[0])).toContain('late entry');
  for (const p of b.all[0]!.players) if (before.has(p.name)) expect(p.publicId).toBe(before.get(p.name)!);
});

test('S34 T-Q-19 rounds not played are absent and byes carry their codes', async () => {
  const b = await played(0, 16);
  b.change('set_absences', { index: 0, number: 3, changes: [[1, 'half']], note: '', overrule: false });
  b.round(0);
  b.publish(0);
  const made = data(b);
  expect(made.rounds.map((r) => r.round)).toEqual([1]);
  expect(made.rounds[0]!.unpaired.map((u) => u.kind).sort()).toEqual(['H', 'PAB']);
});

test('S34 T-Q-21 the field names are not translated', async () => {
  const b = await played(2, 16, 9, '测试公开赛 2026');
  b.publish(0);
  expect(names(data(b)).filter((k) => !/^[a-zA-Z]+$/.test(k))).toEqual([]);
  expect(zh('qcData')).toContain('JSON');
});

test('S34 T-Q-22 670 players go out in one piece', async () => {
  const b = await played(1, 670);
  b.publish(0);
  const made = data(b);
  expect(made.players).toHaveLength(670);
  expect(made.standings.at(-1)!.rows).toHaveLength(670);
});

test('S34 T-Q-17 merged events never share an id', async () => {
  const b = await played(0, 8);
  b.publish(0);
  copyOf(b, 'Copy 2026');
  b.change('organize', { call: { call: 'merge', indexes: [0, 1], name: 'Merged 2026', picks: Array.from({ length: 8 }, () => null) } });
  const merged = b.all.length - 1;
  b.publish(merged);
  const ids = b.all[merged]!.players.map((p) => p.publicId);
  expect(ids.length).toBeGreaterThan(0);
  expect(new Set(ids).size).toBe(ids.length);
});

test('S34 T-Q-16 an imported national category is not kept as a title', async () => {
  const b = await played(0, 0);
  b.change('organize', { call: { call: 'import', index: 0, bytes: Array.from(new TextEncoder().encode('name,title\nTesta Ana,3N\nTestb Bo,FM\n')), options: { fill: false, year: 2026, choices: {} } } });
  expect(b.all[0]!.players.map((p) => [p.name, p.title, p.level ?? '']).sort()).toEqual([['Testa Ana', '', '3N'], ['Testb Bo', 'FM', '']]);
});

test('S34 T-Q-16 a pasted national category is not kept as a title either', async () => {
  const b = await played(0, 0);
  b.change('add_players', { index: 0, players: [], text: 'name,title\nTesta Ana,KMS\nTestb Bo,wg\nTestc Cy,AGM' });
  expect(b.all[0]!.players.map((p) => [p.name, p.title, p.level ?? '']).sort()).toEqual([['Testa Ana', '', 'KMS'], ['Testb Bo', 'wg', ''], ['Testc Cy', 'AGM', '']]);
});

test('S34 T-Q-16 an imported title in its report spelling stays a title', async () => {
  const b = await played(0, 0);
  b.change('organize', { call: { call: 'import', index: 0, bytes: Array.from(new TextEncoder().encode('name,title\nTesta Ana,g\nTestb Bo,WM\n')), options: { fill: false, year: 2026, choices: {} } } });
  expect(b.all[0]!.players.map((p) => [p.name, p.title, p.level ?? '']).sort()).toEqual([['Testa Ana', 'g', ''], ['Testb Bo', 'WM', '']]);
});
