// The part of the screen page that hands an event to the phone app.
import { afterAll, beforeAll, beforeEach, expect, mock, test } from 'bun:test';
import { GlobalRegistrator } from '@happy-dom/global-registrator';
import { translator } from '../src/lib/i18n';

type Reply = (args: Record<string, unknown>) => unknown;
let replies: Record<string, Reply> = {};
let asked: string[] = [];
const zh = translator('zh');

// Stands in for the desktop commands.
mock.module('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args: Record<string, unknown>) => {
    asked.push(command);
    if (!replies[command]) throw `no ${command}`;
    return replies[command](args);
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
  const { ScreenSettings } = await import('../src/views/ScreenSettings');
  mount = async () => {
    await act(async () => root?.unmount());
    root = createRoot(document.body.appendChild(document.createElement('div')));
    const props = { t: zh, index: 0, registering: false, setRegistering: () => {} } as unknown as Parameters<typeof ScreenSettings>[0];
    await act(async () => root!.render(createElement(ScreenSettings, props)));
  };
});
beforeEach(() => {
  document.body.innerHTML = '';
  asked = [];
  let url: string | null = null;
  replies = {
    sharing: () => url,
    set_sharing: ({ index }) => (url = index === null ? null : 'http://192.168.1.5:8737/'),
    qr_code: ({ text }) => `<svg>${text}</svg>`,
    event_code: () => ({ code: url && 'chess://event/abc?lan=192.168.1.5:8737' }),
    save_event: () => '/Downloads/Open.asonevent',
    withdrawn: () => null,
  };
});
afterAll(async () => {
  await act(async () => root?.unmount());
  await GlobalRegistrator.unregister();
});

const body = () => document.body.textContent ?? '';
const press = async (label: string) => {
  const button = [...document.querySelectorAll('button')].find((b) => b.textContent === label)!;
  await act(async () => button.click());
};
const codes = () => [...document.querySelectorAll('img')].map((i) => decodeURIComponent(i.src));

test('without keys the page is as it always was', async () => {
  replies.event_code = () => null;
  await mount();
  expect([...document.querySelectorAll('h2')].map((h) => h.textContent)).toEqual([zh('share')]);
  await press(zh('shareStart'));
  expect(codes()).toHaveLength(1);
  expect(body()).not.toContain(zh('phoneApp'));
  expect(document.querySelector('[role=alert]')).toBeNull();
});

test('saves the event and says where', async () => {
  await mount();
  expect(body()).toContain('给手机 App 用，没有互联网也可以。把赛事存成文件发到手机，或者开启局域网分享后扫码。包含姓名、等级分和 FIDE ID，不含出生日期、俱乐部和联系方式。');
  await press(zh('phoneAppSave'));
  expect(body()).toContain('/Downloads/Open.asonevent');
  expect(codes()).toHaveLength(0);
});

test('the code for the app is there while the tournament is shared, beside the one for browsers', async () => {
  await mount();
  await press(zh('shareStart'));
  expect(codes()[0]).toContain('<svg>http://192.168.1.5:8737/</svg>');
  expect(codes()[1]).toContain('<svg>chess://event/abc?lan=192.168.1.5:8737</svg>');
  await press(zh('shareStop'));
  expect(codes()).toHaveLength(0);
});

test('keys that cannot be read are said to be, and sharing still works', async () => {
  replies.event_code = () => { throw 'badPublishKeys'; };
  await mount();
  expect(document.querySelector('[role=alert]')!.textContent).toBe('无法读取这台电脑上的发布密钥，请检查 publish-keys.json。');
  await press(zh('shareStart'));
  expect(codes()).toHaveLength(1);
});

test('without an upload the event is taken down after a second press, and can be given again', async () => {
  let down = false;
  replies.withdrawn = () => down;
  replies.set_withdrawn = (args) => (down = args.down as boolean);
  await mount();
  await press(zh('lanWithdraw'));
  expect(body()).toContain('同一 Wi-Fi 的手机会显示这场比赛已撤回，需保持局域网分享开启。浏览器里的成绩页不受影响。确定撤回吗？');
  expect(asked).not.toContain('set_withdrawn');
  await press(zh('lanWithdraw'));
  expect(body()).toContain('已撤回。分享开启时，手机下次读取就能看到。');
  await press(zh('lanRestore'));
  expect(body()).not.toContain(zh('lanWithdrawn'));
  expect(body()).toContain(zh('lanWithdraw'));
});

test('a computer that can upload has only the button for the web', async () => {
  replies.online = () => ({ state: 'off', code: null });
  await mount();
  expect(body()).toContain(zh('onlinePublish'));
  expect(body()).not.toContain(zh('lanWithdraw'));
});
