import { expect, test } from 'bun:test';
import { decodeText } from '../src/lib/text';

test('S05-E05: bytes that are not UTF-8 are read as Windows-1252, and said to be', () => {
  expect(decodeText(new Uint8Array([0x4d, 0xfc, 0x6c, 0x6c, 0x65, 0x72]).buffer)).toEqual({ text: 'Müller', legacy: true });
});
