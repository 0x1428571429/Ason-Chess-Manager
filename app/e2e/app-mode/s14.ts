// What the S14 cases of the web app share: an event made by the same core the
// page runs, brought in the way a user would, and the windows opened.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, type Locator, type Page } from '@playwright/test';
import type { Tournament } from '../../src/lib/api';
import { loadCore } from '../../src/lib/core';
import { zh as base } from '../../src/locales/zh';
import { zh as shelf } from '../../src/locales/shelf/zh';

export const zh = { ...base, ...shelf };
export const fill = (text: string, n?: unknown, m?: unknown, k?: unknown) =>
  text.replace(/\{([nmk])\}/g, (_, name: string) => String(({ n, m, k } as Record<string, unknown>)[name] ?? ''));
/** A message with a time or a count the test cannot know. */
export const like = (text: string) => new RegExp(text.replace(/[.*+?^$()|[\]\\]/g, '\\$&').replace(/\{[nmk]\}/g, '.+'));

interface Seed { name?: string; players?: number; rounds?: number; paired?: number; results?: boolean; endDate?: string; id?: string }

/** An event as a file holds it: `paired` rounds, every game but the last
 *  round's decided, unless `results` asks for that one too. */
export async function event({ name = '秋季公开赛', players = 8, rounds = 5, paired = 0, results = false, endDate = '', id }: Seed = {}) {
  const core = await loadCore(readFileSync(join(import.meta.dirname, '../../src/demo/op_web.wasm')).buffer as ArrayBuffer);
  const send = (command: string, args: object = {}) => core<Tournament[]>({ [command]: { index: 0, ...args } })[0]!;
  core({ load: { all: [] } });
  core({ create: { name, system: 'swiss', rounds } });
  let t = send('add_players', { text: Array.from({ length: players }, (_, i) => `棋手${String.fromCharCode(65 + i)}, ${1900 - i * 30}`).join('\n') });
  if (endDate) t = send('set_options', { info: { ...t.info, endDate }, rounds, cycles: 1, protectClub: false, accelerated: false, tieBreaks: t.tieBreaks, rateSpecial: false });
  for (let round = 0; round < paired; round++) {
    t = send('pair');
    if (round < paired - 1 || results) t.rounds[round]!.boards.forEach((_, board) => { t = send('set_result', { round, board, result: 'draw' }); });
  }
  return { ...t, ...(id ? { id } : {}) };
}

export async function boot(page: Page) {
  await page.goto('/');
  await expect(page.getByRole('button', { name: zh.newTournament }).first()).toBeVisible();
}
export const side = (page: Page) => page.getByRole('complementary');
export const windowNamed = (page: Page, name: string | RegExp) => page.getByRole('dialog', { name });

export async function bring(page: Page, made: object & { name: string }) {
  await side(page).getByRole('button', { name: zh.fileMenu }).click();
  await windowNamed(page, zh.fileMenu).getByLabel(zh.importEvent).setInputFiles({
    name: 'event.json', mimeType: 'application/json', buffer: Buffer.from(JSON.stringify(made)),
  });
  await expect(windowNamed(page, zh.fileMenu)).toBeHidden();
  await expect(page.getByRole('heading', { level: 1, name: made.name })).toBeVisible();
}

export async function seeded(page: Page, seed: Seed = {}) {
  await boot(page);
  const made = await event(seed);
  await bring(page, made);
  return made;
}

/** The result of one board of the round on show. */
export const result = (page: Page, board: number) => page.getByRole('combobox', { name: zh.result }).nth(board);
export const pairings = (page: Page) => page.getByRole('tab', { name: zh.pairings }).click();

export async function historyOf(page: Page, tab: 'snapshots' | 'versions' = 'versions') {
  await page.getByRole('button', { name: zh.historyTitle }).click();
  const window = windowNamed(page, zh.historyTitle);
  await window.getByRole('tab', { name: tab === 'snapshots' ? zh.snapshotsTab : zh.versionsTab }).click();
  return window;
}
export const rows = (window: Locator, name: string) => window.getByRole('list', { name }).getByRole('listitem');
export const close = (window: Locator) => window.getByRole('button', { name: zh.close, exact: true }).click();

/** Ctrl+S, and the copy it takes. */
export async function keep(page: Page) {
  await page.keyboard.press('Control+s');
  await expect(page.getByText(zh.savedNow)).toBeVisible();
}

/** Writes into the app's own store; only once the app has made it. */
export const alter = (page: Page, change: string) => page.evaluate((body) => new Promise<void>((done, failed) => {
  const request = indexedDB.open('ason-chess-manager');
  request.onerror = () => failed(request.error);
  request.onsuccess = () => {
    const transaction = request.result.transaction('state', 'readwrite');
    const store = transaction.objectStore('state');
    const got = store.get('all');
    got.onsuccess = () => store.put(new Function('all', body)(got.result), 'all');
    transaction.oncomplete = () => { request.result.close(); done(); };
  };
}), change);

export const stored = (page: Page) => page.evaluate(() => new Promise<string>((done, failed) => {
  const request = indexedDB.open('ason-chess-manager');
  request.onerror = () => failed(request.error);
  request.onsuccess = () => {
    const got = request.result.transaction('state').objectStore('state').get('all');
    got.onsuccess = () => { request.result.close(); done(JSON.stringify(got.result)); };
  };
}));
