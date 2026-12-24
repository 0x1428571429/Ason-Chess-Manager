import { expect, test } from 'bun:test';
import { readKey } from '../src/lib/entry';
import {
  actionOf, chordOf, DEFAULTS, presetOf, rebind, reserved, withPreset, zeroClears, zeroFree, type Press,
} from '../src/lib/shortcuts';

const press = (key: string, code: string, held: Partial<Press> = {}): Press => ({ key, code, shiftKey: false, ...held });

test('a press is read the same on any layout', () => {
  expect(chordOf(press('&', 'Digit1'))).toBe('1'); // AZERTY
  expect(chordOf(press('/', 'Digit7', { shiftKey: true }))).toBe('/'); // German
  expect(chordOf(press('!', 'Digit1', { shiftKey: true }))).toBe('Shift+1');
  expect(chordOf(press('Process', 'KeyM'))).toBe('m');
  expect(chordOf(press('œ', 'KeyQ', { altKey: true }))).toBe('Alt+q'); // Option on a Mac
  expect(chordOf(press('a', 'KeyQ'))).toBe('a'); // the letter on the key, not its place
  expect(chordOf(press('Z', 'KeyZ', { shiftKey: true, metaKey: true }))).toBe('Mod+Shift+z');
  expect(chordOf(press(' ', 'Space'))).toBe('Space');
  expect(chordOf(press('Shift', 'ShiftLeft', { shiftKey: true }))).toBeNull();
});

test('the old Swiss-Manager keys stand beside the new ones', () => {
  expect(actionOf(DEFAULTS, 'Alt+q')).toBe('find');
  expect(actionOf(DEFAULTS, '/')).toBe('find');
  expect(actionOf(DEFAULTS, 'Alt+a')).toBe('showAll');
  expect(actionOf(DEFAULTS, 'Alt+e')).toBe('showMissing');
});

test('changing a key takes it from whatever had it', () => {
  const { bindings, from } = rebind(DEFAULTS, 'draw', '1');
  expect(from).toBe('whiteWins');
  expect(bindings.whiteWins).toEqual([]);
  expect(readKey(press('1', 'Digit1'), bindings)).toEqual({ result: 'draw' });
  expect(readKey(press('2', 'Digit2'), bindings)).toBeNull();
  expect(rebind(DEFAULTS, 'draw', '2').from).toBeUndefined();
  expect(['Escape', 'ArrowUp', 'Shift+Tab', 'Home'].every(reserved)).toBe(true);
  expect(reserved('F9')).toBe(false);
});

test('a preset changes the result keys and nothing else', () => {
  const own = rebind(DEFAULTS, 'pair', 'F9').bindings;
  const vega = withPreset(own, 'Vega');
  expect(presetOf(vega)).toBe('Vega');
  expect(vega.pair).toEqual(['F9']);
  expect(readKey(press('9', 'Digit9'), vega)).toEqual({ result: null });
  expect(readKey(press('0', 'Digit0'), vega)).toEqual({ result: 'blackWins' });
  expect(readKey(press('5', 'Digit5'), vega)).toEqual({ result: 'draw' });
  expect(readKey(press('%', 'Digit5', { shiftKey: true }), vega)).toEqual({ result: 'drawUnrated' });
  expect(readKey(press('Enter', 'Enter'), vega)).toBe('skip');
  expect(presetOf(withPreset(vega, 'Swiss-Manager'))).toBe('Swiss-Manager');
});

test('a preset letter wins over what else was on it', () => {
  const tornelo = withPreset(rebind(DEFAULTS, 'missing', 'k').bindings, 'Tornelo');
  expect(tornelo.missing).toEqual([]);
  expect(tornelo.adjourned).toEqual([]);
  expect(readKey(press('k', 'KeyK'), tornelo)).toEqual({ result: 'draw' });
  expect(readKey(press('J', 'KeyJ', { shiftKey: true }), tornelo)).toEqual({ result: 'whiteWinUnrated' });
  expect(readKey(press(' ', 'Space'), tornelo)).toBe('skip');
});

test('0 can be made to clear, as it used to', () => {
  const old = zeroClears(DEFAULTS, true);
  expect(readKey(press('0', 'Digit0'), old)).toEqual({ result: null });
  expect(presetOf(old)).toBe('Swiss-Manager');
  expect(readKey(press('0', 'Digit0'), zeroClears(old, false))).toBe('skip');
});

test('0 is left alone where a preset types a result with it', () => {
  const vega = withPreset(DEFAULTS, 'Vega');
  expect(zeroFree(vega)).toBe(false);
  expect(zeroClears(vega, true)).toBe(vega);
});

test('Tornelo: I is the double forfeit, O the win by forfeit for Black', () => {
  const tornelo = withPreset(DEFAULTS, 'Tornelo');
  expect(readKey(press('i', 'KeyI'), tornelo)).toEqual({ result: 'doubleForfeit' });
  expect(readKey(press('o', 'KeyO'), tornelo)).toEqual({ result: 'blackForfeitWin' });
  expect(readKey(press('=', 'Equal'), tornelo)).toEqual({ result: 'draw' });
});
