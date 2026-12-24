// S08 in the browser: an event, a rating list and a stand-in for the download
// service. Every person here is invented.
import { readFileSync } from 'node:fs';
import { expect, type Page } from '@playwright/test';
import type { Player, Tournament } from '../src/lib/api';
import { loadCore } from '../src/lib/core';
import { fx12 } from './fx';

export const LIST = 'https://lists.invalid/players_list.txt';

export interface Line { id: number; name: string; rating: number; born?: string; fed?: string }

/** A list in the combined file's fixed columns. */
export function list(lines: Line[]) {
  const row = (c: string[]) => [c[0].padEnd(15), c[1].padEnd(61), c[2].padEnd(4), c[3].padEnd(4), c[4].padEnd(5), c[5].padEnd(5), c[6].padEnd(6), c[7].padEnd(7), 'Flag\n'].join('');
  const head = row(['ID Number', 'Name', 'Fed', 'Sex', 'Tit', 'WTit', 'SRtng', 'B-day']);
  return Buffer.from(head + lines.map((p) => row([String(p.id), p.name, p.fed ?? 'CHN', 'M', '', '', String(p.rating), p.born ?? '2014'])).join(''));
}

/** Opens the app on an event with these players, on the players page. The
 *  download address is one that goes nowhere unless a test answers it. */
export async function start(page: Page, players: (string | Partial<Player>)[] = [], { at = '2026-12-10T10:00:00', tournament }: { at?: string; tournament?: Tournament } = {}) {
  const core = await loadCore(new Uint8Array(readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url))).buffer);
  core({ load: { all: tournament ? [tournament] : [] } });
  if (!tournament) {
    core({ create: { name: 'T', system: 'swiss', rounds: 5 } });
    players.forEach((given) => {
      const player = typeof given === 'string' ? { name: given } : given;
      core({ add_players: { index: 0, text: player.name } });
      const all = core<Tournament[]>({ list: {} });
      // The list is kept in the order of the numbers, which ratings move.
      const at = all[0].players.findIndex((p) => p.name === player.name);
      core({ update_player: { index: 0, number: at + 1, player: { ...all[0].players[at], ...player } } });
    });
  }
  const all = core<object[]>({ save: {} });
  await page.route('https://ratings.fide.com/**', (route) => route.abort());
  await page.route('https://lists.invalid/**', (route) => route.abort());
  await page.clock.setFixedTime(new Date(at));
  await page.addInitScript(([saved, url]) => {
    if (sessionStorage.getItem('open-pairing-demo-zh')) return;
    sessionStorage.setItem('open-pairing-demo-zh', saved);
    localStorage.setItem('ratingUrl', url);
  }, [JSON.stringify(all), LIST] as const);
  await page.goto('/?lang=zh');
  await expect(box(page)).toBeVisible();
}

export const box = (page: Page) => page.getByRole('combobox', { name: '搜索棋手（姓名、拼音或 ID）' });
export const options = (page: Page) => page.getByRole('listbox').getByRole('option');
export const window_ = (page: Page, name: string) => page.getByRole('dialog', { name });

/** The server has this file, with this stamp. */
export async function serve(page: Page, body: Buffer, stamp = { etag: '"a"', modified: 'Tue, 01 Dec 2026 00:00:00 GMT' }, asked: string[] = []) {
  await page.route('https://lists.invalid/**', (route) => {
    asked.push(route.request().method());
    return route.fulfill({
      body: route.request().method() === 'HEAD' ? '' : body,
      headers: { 'access-control-allow-origin': '*', 'access-control-expose-headers': 'etag, last-modified', etag: stamp.etag, 'last-modified': stamp.modified },
    });
  });
}

/** Imports a list as a chosen file, through the library window. */
export async function install(page: Page, body: Buffer, people: number) {
  await page.getByRole('button', { name: '等级分库', exact: true }).click();
  const library = window_(page, '等级分库');
  await library.getByLabel('选择本地文件').first().setInputFiles({ name: 'list.txt', mimeType: 'text/plain', buffer: body });
  await expect(library.getByText(`已导入 ${people} 人`)).toBeVisible();
  await library.getByRole('button', { name: '关闭', exact: true }).click();
}
export const installMonth = (page: Page, month: '2026-11' | '2026-12') => install(page, fx12(month), 500);

export const saved = (page: Page) => page.evaluate(() => (JSON.parse(sessionStorage.getItem('open-pairing-demo-zh')!) as Tournament[])[0]);

/** Types a name and takes the first match with Enter. */
export async function pick(page: Page, text: string) {
  await box(page).fill(text);
  await expect(options(page).first()).toBeVisible();
  await box(page).press('Enter');
}
