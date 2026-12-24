// The buttons that put an event on the web and take it down again.
import { afterAll, beforeAll, beforeEach, expect, mock, test } from 'bun:test';
import { GlobalRegistrator } from '@happy-dom/global-registrator';
import { translator } from '../src/lib/i18n';

type Reply = (args: Record<string, unknown>) => unknown;
let replies: Record<string, Reply> = {};
let asked: [string, Record<string, unknown>][] = [];
const zh = translator('zh');

mock.module('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args: Record<string, unknown>) => {
    asked.push([command, args]);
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
  const { Online } = await import('../src/views/Online');
  mount = async () => {
    await act(async () => root?.unmount());
    root = createRoot(document.body.appendChild(document.createElement('div')));
    await act(async () => root!.render(createElement(Online, { t: zh, index: 0 })));
  };
});
beforeEach(() => {
  document.body.innerHTML = '';
  asked = [];
  let state = 'off';
  const shown = () => ({ state, code: state === 'sent' ? 'chess://event/abc' : null });
  replies = {
    online: shown,
    set_online: ({ on }) => { state = on ? 'sent' : 'withdrawing'; return shown(); },
    qr_code: ({ text }) => `<svg>${text}</svg>`,
  };
});
afterAll(async () => {
  await act(async () => root?.unmount());
  await GlobalRegistrator.unregister();
});

const press = (name: string) => act(async () => {
  const button = [...document.querySelectorAll('button')].find((b) => b.textContent === name);
  if (!button) throw new Error(`no button ${name}: ${document.body.textContent}`);
  button.click();
});
const text = () => document.body.textContent ?? '';

test('a computer that cannot upload shows nothing', async () => {
  replies.online = () => null;
  await mount();
  expect(document.body.textContent).toBe('');
});

test('publishing shows the state and the code to scan', async () => {
  await mount();
  expect(document.querySelector('[role=status]')).toBeNull();
  await press(zh('onlinePublish'));
  expect(text()).toContain(zh('onlineSent'));
  expect(text()).toContain('chess://event/abc');
  expect(asked).toContainEqual(['set_online', { index: 0, on: true }]);
});

test('taking down asks first', async () => {
  await mount();
  await press(zh('onlinePublish'));
  await press(zh('onlineWithdraw'));
  await press(zh('back'));
  expect(asked.filter(([c]) => c === 'set_online')).toHaveLength(1);
  await press(zh('onlineWithdraw'));
  expect(text()).toContain('手机上会显示这场比赛已撤回。确定撤下吗？');
  await press(zh('onlineWithdraw'));
  expect(asked).toContainEqual(['set_online', { index: 0, on: false }]);
  expect(text()).toContain(zh('onlineWithdrawing'));
});

test('settings that cannot be read are said', async () => {
  replies.online = () => { throw 'badUploadSettings'; };
  await mount();
  expect(text()).toContain('无法读取这台电脑上的 publish-upload.json。');
});

test('each state is said in words', async () => {
  const words = {
    sending: '正在上传……', sent: '已在网上，是最新的。', waiting: '连不上网。恢复后会自动补传。',
    refused: '存储服务拒绝了上传密码，请检查 publish-upload.json。', withdrawing: '正在撤下……', withdrawn: '已从网上撤下。',
  };
  for (const [state, said] of Object.entries(words)) {
    replies.online = () => ({ state, code: null });
    await mount();
    expect(text()).toContain(said);
    expect(text()).toContain('发布到网上：手机 App 在任何地方都能看。软件开着的时候，新成绩会自动上传。');
  }
});
