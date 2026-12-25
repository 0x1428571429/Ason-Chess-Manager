// S22: the list's address is fetched anew, and what the rating office refuses. Invented players only.
import { afterAll, expect, mock, test } from 'bun:test';
import { zh } from '../src/locales/filing/zh';
import { at, fx } from '../e2e/fx';

const stored = new Map<string, string>();
const before = Object.getOwnPropertyDescriptor(globalThis, 'localStorage');
Object.defineProperty(globalThis, 'localStorage', {
  configurable: true,
  value: { getItem: (k: string) => stored.get(k) ?? null, setItem: (k: string, v: string) => void stored.set(k, v), removeItem: (k: string) => void stored.delete(k), clear: () => stored.clear() },
});

const server = Bun.serve({
  port: 0,
  fetch: (request) => {
    const path = new URL(request.url).pathname;
    if (path === '/config.json') return Response.json({ profiles: [{ code: 'FIDE', listUrl: `${server.url}new.zip` }] });
    return path === '/new.zip' ? new Response('list') : new Response('', { status: 404 });
  },
});
afterAll(() => {
  void server.stop(true);
  if (before) Object.defineProperty(globalThis, 'localStorage', before);
  else delete (globalThis as { localStorage?: unknown }).localStorage;
});

mock.module('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args: { url: string }) => {
    const found = await fetch(args.url);
    if (!found.ok) throw 'offline';
    return command === 'filing_config' ? found.text() : { version: await found.text() };
  },
}));

test('S22 T-F21 a changed list address in the remote file makes the download work again', async () => {
  const { downloadList, listUrl } = await import('../src/lib/ratings');
  localStorage.setItem('filingConfigUrl', `${server.url}config.json`);
  const version = await downloadList(`${server.url}old.zip`) as unknown as { version: string };
  expect(version.version).toBe('list');
  expect(listUrl()).toBe(`${server.url}new.zip`);
});

test('S22 what the rating office refuses, and the words for it', async () => {
  const core = await fx(at(1));
  let state: unknown = null;
  const ask = (request: object) => {
    const answer = core.send('federation', { state, request }) as unknown as { state?: unknown; error?: string };
    if (answer.state) state = answer.state;
    return answer.error;
  };
  expect(ask({ do: 'setup', code: 'chn', name: 'Invented', quarterly: false })).toBeUndefined();
  expect(ask({ do: 'compute', period: '2027' })).toBe('fedBadPeriod');
  expect(ask({ do: 'accept', submission: 9 })).toBe('fedNoSubmission');
  expect(ask({ do: 'publish', period: '2027-01', at: '2027-01-01' })).toBe('fedNoReports');
  expect(ask({ do: 'list', period: '2027-01' })).toBe('fedNotPublished');
  expect(ask({ do: 'unlock', period: '2027-01', by: 'A', at: '2027-01-01' })).toBe('fedOnlyLatest');
  expect(ask({ do: 'return', submission: 1, note: ' ' })).toBe('fedReasonNeeded');
  expect(zh.fedBadPeriod).toBe('周期请写成 2027-01，按季度写成 2027-Q1。');
  expect(zh.fedNoSubmission).toBe('找不到这份上报。');
  // Raised where the Rust tests of the federation raise them; here, their words.
  expect(zh.fedNoMember).toBe('没有这个会员号。');
  expect(zh.fedPeriodsExist).toBe('已有发布过的周期，不能改周期长度。');
  expect(zh.fedPeriodLocked).toBe('该周期已锁定。');
  expect(zh.fedIdTaken).toBe('会员号为空或已被使用。');
  expect(zh.fedPending).toBe('还有赛事未审核。');
  expect(zh.fedOnlyLatest).toBe('只能解锁最近发布的一期。');
  expect(zh.fedNoFormula).toBe('这个制式还没有内置公式。');
  expect(zh.fdComputing).toBe('正在计算，可以离开本页。');
  expect(zh.fedNoReports).toBe('本期没有可发布的内容。');
  expect(zh.fedNotPublished).toBe('本期尚未发布。');
  expect(zh.fedReasonNeeded).toBe('请先填写理由或姓名。');
});
