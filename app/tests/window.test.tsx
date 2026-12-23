// The result entry spec's cases T01–T16, on the window itself.
import { afterAll, beforeAll, expect, mock, test } from 'bun:test';
import { GlobalRegistrator } from '@happy-dom/global-registrator';
import type { GameResult, Tournament } from '../src/lib/api';

const names = ['Ann', 'Bo', 'Cai', 'Dan', 'Eve', 'Fay', 'Gus', 'Hal', 'Ivy', 'Jon'];
const round = () => ({ boards: [0, 1, 2, 3, 4].map((i) => ({ white: i + 1, black: i + 6, result: null as GameResult | null, manual: false })), byes: [] });
let data = {
  name: 'T', system: 'swiss', roundsPlanned: 5, cancelled: false,
  players: names.map((name) => ({ name })), rounds: [round()], roundPoints: names.map(() => []),
} as unknown as Tournament;
const past: Tournament[] = [];
const writes: unknown[] = [];

// Stands in for the desktop commands.
mock.module('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args: { round: number; board: number; result: GameResult | null }) => {
    if (command === 'record_result') {
      writes.push(args);
      past.push(structuredClone(data));
      data.rounds[args.round].boards[args.board].result = args.result;
      return null;
    }
    if (command === 'undo' && past.length) data = past.pop()!;
    return [structuredClone(data)];
  },
}));

let act: typeof import('react').act;
let root: import('react-dom/client').Root;
let show: () => void;
let mount: () => Promise<void>;

beforeAll(async () => {
  GlobalRegistrator.register();
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  const { createElement } = await import('react');
  ({ act } = await import('react'));
  const { createRoot } = await import('react-dom/client');
  const { Entry } = await import('../src/views/Entry');
  const { translator } = await import('../src/lib/i18n');
  const t = translator('zh');
  mount = async () => {
    root = createRoot(document.body.appendChild(document.createElement('div')));
    let tournament = structuredClone(data);
    show = () => root.render(createElement(Entry, {
      t, index: 0, tournament, onClose: () => {},
      onData: (all) => { tournament = all[0]; show(); },
    }));
    await act(async () => show());
  };
  await mount();
});
afterAll(async () => {
  await act(async () => root.unmount());
  await GlobalRegistrator.unregister();
});

const press = async (code: string, key = code, more: KeyboardEventInit = {}) => {
  await act(async () => {
    window.dispatchEvent(new window.KeyboardEvent('keydown', { code, key, bubbles: true, cancelable: true, ...more }));
  });
};
const digit = (n: number, key = String(n)) => press(`Digit${n}`, key);
const settle = () => act(() => new Promise((done) => setTimeout(done, 400)));
const text = (selector: string) => document.querySelector(selector)?.textContent ?? '';
const boardAt = () => Number(text('.game.current > span')) || 0;
const resultOf = (board: number) => data.rounds.at(-1)!.boards[board - 1].result;
const rows = () => [...document.querySelectorAll('.game:not(.head):not(.bye) > span:first-child')].map((e) => Number(e.textContent));

test('T01–T07: digits enter a result and move one row down', async () => {
  expect([boardAt(), text('.entry output')]).toEqual([1, '已录 0 / 5']);
  await digit(1);
  expect([resultOf(1), boardAt(), text('.entry output')]).toEqual(['whiteWins', 2, '已录 1 / 5']);
  await digit(2, 'Process');
  await press('Numpad3', '3');
  expect([resultOf(2), resultOf(3), boardAt()]).toEqual(['draw', 'blackWins', 4]);
  await digit(0);
  expect([resultOf(4), boardAt()]).toEqual([null, 5]);
  await digit(4);
  expect([resultOf(5), boardAt()]).toEqual(['whiteForfeitWin', 5]);
  await press('ArrowUp');
  await digit(6);
  expect([resultOf(4), boardAt(), text('.banner b')]).toEqual(['doubleForfeit', 5, '第 1 轮已全部录入。']);
});

test('T08–T11: overwrite, undo, same key again, clear', async () => {
  for (let i = 0; i < 3; i++) await press('ArrowUp');
  await digit(3);
  expect([resultOf(2), boardAt(), document.querySelector('.ask')]).toEqual(['blackWins', 3, null]);
  await press('KeyZ', 'z', { ctrlKey: true });
  await settle();
  expect([resultOf(2), boardAt()]).toEqual(['draw', 2]);
  const before = writes.length;
  await digit(2);
  expect(writes.length).toBe(before);
  await press('ArrowUp');
  await press('Delete');
  expect([resultOf(2), boardAt(), text('.entry output'), document.querySelector('.banner b')]).toEqual([null, 2, '已录 4 / 5', null]);
});

test('key 8 offers ½-0, 0-½ and 0-0', async () => {
  await digit(8);
  expect(text('.special')).toContain('1 = ½ - 0');
  await digit(9);
  await press('Escape');
  expect([document.querySelector('.special'), resultOf(2), boardAt()]).toEqual([null, null, 2]);
  await digit(8);
  await press('Numpad3', '3');
  expect([document.querySelector('.special'), resultOf(2), boardAt()]).toEqual([null, 'zeroZero', 3]);
  await press('ArrowUp');
  await press('Delete');
  expect(resultOf(2)).toBeNull();
});

test('T12: the missing view keeps an entered game until the focus leaves', async () => {
  await press('KeyM', 'm');
  expect(rows()).toEqual([2]);
  await digit(2);
  expect(rows()).toEqual([2]);
  await press('ArrowDown');
  expect([rows(), text('.games .empty')]).toEqual([[], '本轮没有未录入的对局']);
});

test('T13–T14: jumping by number and an unknown name', async () => {
  const jump = async (value: string) => {
    await press('Slash', '/');
    const input = document.querySelector('.jump input') as HTMLInputElement;
    await act(async () => {
      Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')!.set!.call(input, value);
      input.dispatchEvent(new window.Event('input', { bubbles: true }));
    });
    await press('Enter');
  };
  await jump('4');
  expect([rows().length, boardAt()]).toEqual([5, 4]);
  await jump('zed');
  expect(text('.jump .error')).toBe('没有找到“zed”');
  await press('Escape');
  expect(document.querySelector('.jump')).toBeNull();
});

test('Enter and Space do nothing in the table', async () => {
  const before = writes.length;
  await press('Enter');
  await press('Space', ' ');
  expect([writes.length, boardAt()]).toEqual([before, 4]);
  expect((document.activeElement as HTMLElement).className).toBe('entry');
});

test('T15–T16: a past round asks once', async () => {
  data.rounds.push(round());
  await press('KeyS', 's', { ctrlKey: true });
  await digit(0);
  await press('KeyZ', 'z', { ctrlKey: true, shiftKey: true });
  await settle();
  await press('PageUp');
  expect(text('.entry h2')).toBe('第 1 轮');
  await press('Home');
  await digit(3);
  expect(document.querySelector('.ask')).not.toBeNull();
  await press('Escape');
  expect([data.rounds[0].boards[0].result, boardAt(), document.querySelector('.ask')]).toEqual(['whiteWins', 1, null]);
  await digit(3);
  await press('Enter');
  expect(data.rounds[0].boards[0].result).toBe('blackWins');
  await press('Home');
  await digit(2);
  expect([data.rounds[0].boards[0].result, document.querySelector('.ask')]).toEqual(['draw', null]);
  await settle();
});

test('by choice, a result jumps to the next game still to enter', async () => {
  await act(async () => root.unmount());
  data.rounds = [round()];
  for (const i of [0, 1, 2]) data.rounds[0].boards[i].result = 'draw';
  localStorage.setItem('jumpToMissing', '1');
  await mount();
  expect(boardAt()).toBe(4);
  await press('ArrowDown');
  await digit(4);
  // T06 with the option on: from the last board back to the one left.
  expect([resultOf(5), boardAt()]).toEqual(['whiteForfeitWin', 4]);
  await settle();
  localStorage.removeItem('jumpToMissing');
});
