import { expect, test } from 'bun:test';
import { ed25519 } from '@noble/curves/ed25519';
import { readFileSync } from 'node:fs';
import { type Copy, newer, open, unseal } from '../pages/reader/event';

const folder = new URL('../../crates/publish/samples/', import.meta.url);
const sealed = (name: string) => new Uint8Array(readFileSync(new URL(`${name}.asonevent`, folder)));
const plain = (name: string) => JSON.parse(readFileSync(new URL(`${name}.json`, folder), 'utf8'));

// Test keys, the same as in crates/publish/src/samples.rs. They protect nothing.
const key = (byte: number) => new Uint8Array(32).fill(byte);
const keys = {
  encryption: { 1: key(0x11), 2: key(0x33) },
  signing: { 1: ed25519.getPublicKey(key(0x22)), 2: ed25519.getPublicKey(key(0x44)) },
};

test.each(['scheduled', 'ongoing', 'finished', 'cancelled', 'withdrawn'])('the phone reads what the manager wrote: %s', (name) => {
  expect(open(sealed(name), keys)).toEqual(plain(name));
});

test('the list opens too, and is never taken for an event', () => {
  expect(unseal(sealed('list'), keys)).toEqual(plain('list'));
  expect(() => open(sealed('list'), keys)).toThrow('notAnEvent');
});

test('a changed file is refused, whichever part was changed', () => {
  const file = sealed('withdrawn');
  for (let i = 0; i < file.length; i++) {
    const changed = file.slice();
    changed[i]! ^= 1;
    expect(() => open(changed, keys)).toThrow();
  }
  expect(() => open(file.subarray(0, -1), keys)).toThrow();
});

test('a wrong or unknown key is refused', () => {
  const file = sealed('ongoing');
  expect(() => open(file, { ...keys, signing: { 1: keys.signing[2] } })).toThrow('badSignature');
  expect(() => open(file, { ...keys, encryption: { 1: key(9) } })).toThrow();
  expect(() => open(file, { ...keys, encryption: {} })).toThrow('unknownKey');
});

test('an older copy never replaces a newer one', () => {
  const [two, three] = [plain('ongoing'), plain('finished')] as [Copy, Copy];
  expect(newer(undefined, two, two.id)).toBe(two);
  expect(newer(two, three, two.id)).toBe(three);
  expect(newer(three, two, two.id)).toBe(three);
  expect(newer(two, three, 'another')).toBe(two);
  const later = { ...two, updatedAt: '2026-10-01T09:00:00Z' };
  expect(newer(two, later, two.id)).toBe(later);
  expect(newer(later, two, two.id)).toBe(later);
  expect(newer(two, { ...two }, two.id)).toBe(two);
});
