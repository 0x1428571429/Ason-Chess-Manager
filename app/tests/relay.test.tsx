// Passing on an event that another computer publishes, in the app's settings.
import { afterAll, beforeAll, beforeEach, expect, mock, test } from 'bun:test';
import { GlobalRegistrator } from '@happy-dom/global-registrator';
import { translator } from '../src/lib/i18n';

const zh = translator('zh');
const CODE = 'chess://event/abcdefghjkmnpqrs?lan=192.168.1.5:8737';
const OURS = 'chess://event/abcdefghjkmnpqrs?lan=192.168.1.9:8737';
let state: { code: string; live: boolean } | null = null;
let refuse = '';
let given: unknown[] = [];

// Stands in for the desktop commands.
mock.module('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args: { code: string | null; text: string }) => {
    if (command === 'qr_code') return `<svg>${args.text}</svg>`;
    if (command === 'set_relay') {
      given.push(args.code);
      if (refuse) throw refuse;
      state = args.code ? { code: OURS, live: true } : null;
    }
    return state;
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
  const { Relay } = await import('../src/views/Relay');
  mount = async () => {
    await act(async () => root?.unmount());
    document.body.innerHTML = '';
    root = createRoot(document.body.appendChild(document.createElement('div')));
    await act(async () => root!.render(createElement(Relay, { t: zh })));
  };
});
beforeEach(() => { state = null; refuse = ''; given = []; localStorage.removeItem('relay-code'); });
afterAll(async () => {
  await act(async () => root?.unmount());
  await GlobalRegistrator.unregister();
});

const body = () => document.body.textContent ?? '';
const button = () => document.querySelector('button')!;
const type = (value: string) => act(async () => {
  const input = document.querySelector('input')!;
  Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')!.set!.call(input, value);
  input.dispatchEvent(new window.Event('input', { bubbles: true }) as unknown as Event);
});

test('passes on the event of a code, shows its own code, and stops', async () => {
  await mount();
  expect(body()).toContain('这台电脑会从发布赛事的电脑取得数据，提供给同一 Wi-Fi 里的手机；那台电脑关机后也能继续提供。它不能改动赛事内容。请在那台电脑的“Ason Chess 手机 App”下面复制赛事码。');
  expect(button().disabled).toBe(true);
  await type(` ${CODE} `);
  await act(async () => button().click());
  expect(given).toEqual([CODE]);
  expect(body()).toContain('正在转发，发布赛事的电脑有回应。');
  expect(body()).toContain(OURS);
  expect(decodeURIComponent(document.querySelector('img')!.src)).toContain(OURS);
  await act(async () => button().click());
  expect(given).toEqual([CODE, null]);
  // The code is there for the next time.
  expect(document.querySelector('input')!.value.trim()).toBe(CODE);
});

test('says when the other computer is gone', async () => {
  state = { code: OURS, live: false };
  await mount();
  expect(body()).toContain('发布赛事的电脑没有回应，手机会读到最后一份数据。');
});

test('says why it did not start', async () => {
  await mount();
  await type(CODE);
  for (const [reason, said] of [['relayBadCode', '这不是局域网里的赛事码。'], ['relayNoAnswer', '发布赛事的电脑没有回应。请确认它正在分享，并且在同一 Wi-Fi 里。']]) {
    refuse = reason;
    await act(async () => button().click());
    expect(document.querySelector('[role=alert]')!.textContent).toBe(said);
  }
});
