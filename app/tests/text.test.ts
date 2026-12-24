import { expect, test } from 'bun:test';
import { decodeText } from '../src/lib/text';

const bytes = (...all: number[]) => new Uint8Array(all).buffer;

test('UTF-8 loses its BOM', () => {
  expect(decodeText(bytes(0xef, 0xbb, 0xbf, 0x4d, 0xc3, 0xbc))).toEqual({ text: 'Mü', legacy: false });
});

test('what is not UTF-8 is read as Windows-1252', () => {
  expect(decodeText(bytes(0x4d, 0xfc, 0x6c, 0x6c, 0x65, 0x72, 0x20, 0x96))).toEqual({ text: 'Müller –', legacy: true });
});
