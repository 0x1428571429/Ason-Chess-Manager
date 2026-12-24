// The ways left when the web is gone. Real HTTP servers on this computer stand
// in for the computers in the playing hall; nothing here needs the internet.
import { afterEach, expect, test } from 'bun:test';
import { ed25519 } from '@noble/curves/ed25519';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { type Copy, fetchBest, newer, open } from '../pages/reader/event';

const folder = new URL('../../crates/publish/samples/frozen-v3/', import.meta.url);
const file = (name: string) => new Uint8Array(readFileSync(new URL(`${name}.asonevent`, folder)));
const plain = (name: string): Copy => JSON.parse(readFileSync(new URL(`${name}.json`, folder), 'utf8'));
// Test keys, the same as in crates/publish/src/samples.rs.
const key = (byte: number) => new Uint8Array(32).fill(byte);
const keys = {
  encryption: { 1: key(0x11), 2: key(0x33) },
  signing: { 1: ed25519.getPublicKey(key(0x22)), 2: ed25519.getPublicKey(key(0x44)) },
};
const id = plain('ongoing').id;

const running: { stop(force: boolean): unknown }[] = [];
afterEach(() => { for (const s of running.splice(0)) s.stop(true); });

function node(answer: () => Response | Promise<Response>) {
  const server = Bun.serve({ port: 0, hostname: '127.0.0.1', fetch: (r) => (new URL(r.url).pathname === `/v1/events/${id}` ? answer() : new Response('', { status: 404 })) });
  running.push(server);
  return `http://127.0.0.1:${server.port}`;
}
const serving = (name: string) => node(() => new Response(file(name)));
/** A computer that was switched off: its address answers nothing. */
function off() {
  const place = serving('ongoing');
  running.pop()!.stop(true);
  return place;
}

test.each(['scheduled', 'ongoing', 'finished', 'cancelled', 'withdrawn'])('a file from the first day opens: %s', (name) => {
  expect(open(file(name), keys)).toEqual(plain(name));
});

test('the web is gone, one computer in the hall is on', async () => {
  expect(await fetchBest([off(), serving('ongoing')], id, keys)).toEqual(plain('ongoing'));
});

test('of several computers the newest copy wins, in whatever order', async () => {
  const [old, now] = [serving('ongoing'), serving('finished')];
  expect(await fetchBest([old, now], id, keys)).toEqual(plain('finished'));
  expect(await fetchBest([now, old], id, keys)).toEqual(plain('finished'));
});

test('a computer that lies is passed over', async () => {
  const forged = file('finished');
  forged[60]! ^= 1;
  const lying = [
    node(() => new Response(forged)),
    node(() => new Response('<html>Sign in to the Wi-Fi</html>')),
    node(() => new Response('', { status: 500 })),
    node(() => new Response(file('finished').subarray(0, 300))),
    node(() => new Response(file('list'))),
  ];
  expect(await fetchBest([...lying, serving('ongoing')], id, keys)).toEqual(plain('ongoing'));
  expect(await fetchBest(lying, id, keys)).toBeUndefined();
});

test('one that never answers does not hold up the rest for long', async () => {
  const start = performance.now();
  const stuck = node(() => new Promise<Response>(() => {}));
  expect(await fetchBest([stuck, serving('ongoing')], id, keys, undefined, 200)).toEqual(plain('ongoing'));
  expect(performance.now() - start).toBeLessThan(2000);
});

test('everything is gone: what the phone already had stays', async () => {
  const have = plain('ongoing');
  expect(await fetchBest([off(), off()], id, keys, have)).toBe(have);
  expect(await fetchBest([], id, keys, have)).toBe(have);
});

test('an old computer cannot bring back an event that was taken down', async () => {
  const gone = plain('withdrawn');
  expect(await fetchBest([serving('finished')], id, keys, gone)).toBe(gone);
});

test('a file passed from phone to phone is the same event', () => {
  const first = join(mkdtempSync(join(tmpdir(), 'ason-')), '示例公开赛.asonevent');
  writeFileSync(first, file('ongoing'));
  const second = `${first}.copy`;
  writeFileSync(second, readFileSync(first));
  const got = open(new Uint8Array(readFileSync(second)), keys);
  expect(got).toEqual(plain('ongoing'));
  expect(newer(plain('finished'), got, id)).toEqual(plain('finished'));
});
