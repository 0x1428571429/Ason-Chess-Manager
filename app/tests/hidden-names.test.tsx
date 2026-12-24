// Ticking the players whose names phones must not get.
import { afterAll, beforeAll, beforeEach, expect, mock, test } from 'bun:test';
import { GlobalRegistrator } from '@happy-dom/global-registrator';
import { translator } from '../src/lib/i18n';

let asked: [string, Record<string, unknown>][] = [];
let hidden = [false, false];
let broken = false;
let moved = false;
const zh = translator('zh');
const list = () => ['甲', '乙'].map((name, i) => ({ name, hidden: hidden[i] }));

mock.module('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args: Record<string, unknown>) => {
    asked.push([command, args]);
    if (broken) throw 'disk full';
    if (moved && command === 'set_hidden') throw 'hideNamesChanged';
    if (command === 'set_hidden') hidden[args.place as number] = args.hidden as boolean;
    return list();
  },
}));

let act: typeof import('react').act;
let mount: () => Promise<void>;
let root: import('react-dom/client').Root | undefined;

beforeAll(async () => {
  GlobalRegistrator.register();
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  const { createElement } = await import('react');
  ({ act } = await import('react'));
  const { createRoot } = await import('react-dom/client');
  const { HiddenNames } = await import('../src/views/HiddenNames');
  mount = async () => {
    await act(async () => root?.unmount());
    root = createRoot(document.body.appendChild(document.createElement('div')));
    await act(async () => root!.render(createElement(HiddenNames, { t: zh, index: 0 })));
  };
});
beforeEach(() => {
  document.body.innerHTML = '';
  asked = [];
  hidden = [false, false];
  broken = false;
  moved = false;
});
afterAll(async () => {
  await act(async () => root?.unmount());
  await GlobalRegistrator.unregister();
});

const open = () => act(async () => document.querySelector('button')!.click());
const boxes = () => [...document.querySelectorAll('input')];

test('nothing is asked until the arbiter opens the list', async () => {
  await mount();
  expect(document.body.textContent).toBe('隐藏棋手姓名');
  expect(asked).toEqual([]);
  await open();
  expect(document.body.textContent).toContain('勾选的棋手在发给手机 App 的数据里不带姓名、等级分和 FIDE 编号，对阵和积分照常。本软件里和打印出来的内容不变。已经保存或发出去的收不回来。局域网里的成绩网页同样不显示。导出的文件里仍然有。');
  expect(boxes().map((b) => b.checked)).toEqual([false, false]);
});

test('ticking hides that player and unticking shows them again', async () => {
  await mount();
  await open();
  await act(async () => boxes()[1].click());
  expect(asked).toContainEqual(['set_hidden', { index: 0, place: 1, name: '乙', hidden: true }]);
  expect(boxes().map((b) => b.checked)).toEqual([false, true]);
  await act(async () => boxes()[1].click());
  expect(boxes().map((b) => b.checked)).toEqual([false, false]);
});

test('a choice that could not be kept is said and not ticked', async () => {
  await mount();
  await open();
  broken = true;
  await act(async () => boxes()[0].click());
  expect(boxes()[0].checked).toBe(false);
  expect(document.querySelector('[role=alert]')?.textContent).toBe('disk full');
});

test('a list that changed meanwhile is read again and nobody is ticked', async () => {
  await mount();
  await open();
  moved = true;
  await act(async () => boxes()[0].click());
  expect(asked.filter(([c]) => c === 'hidden_players')).toHaveLength(2);
  expect(boxes().map((b) => b.checked)).toEqual([false, false]);
  expect(document.querySelector('[role=alert]')?.textContent).toBe('棋手名单刚才变了，请看清楚再勾选。');
});
