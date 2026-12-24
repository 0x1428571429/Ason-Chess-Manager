// S13: what the window tests of printing share. The paper, the language of the
// machine and its time zone are fixed, so that goldens do not move.
import { expect, type Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { at, fx, json } from './fx';
import { open } from './event';

export const SETTINGS = { locale: 'zh-CN', timezoneId: 'Asia/Dubai' } as const;
/** Goldens were drawn on macOS; fonts differ elsewhere. */
export const golden = process.platform === 'darwin';
/** Not one pixel may differ (S13-N01). */
export const EXACT = { threshold: 0, maxDiffPixels: 0 } as const;

/** Opens the app with a fixed clock and a print window that only takes note. */
export async function start(page: Page, made: Parameters<typeof open>[1], stored: Record<string, string> = {}) {
  await page.clock.setFixedTime(new Date('2026-05-02T18:00:00+04:00'));
  await page.addInitScript(() => { (window as unknown as { printed: number }).printed = 0; window.print = () => { (window as unknown as { printed: number }).printed++; }; });
  await open(page, made, stored);
}

export const center = (page: Page) => page.getByRole('dialog', { name: '打印与导出' });
export const library = (page: Page) => page.getByRole('dialog', { name: '模板库' });
export const sheet = (page: Page) => center(page).frameLocator('iframe');
export const tab = (page: Page, name: string) => page.getByRole('tab', { name }).click();
export async function menu(page: Page, item: string) {
  await page.getByRole('button', { name: '打印 ▾' }).click();
  await page.getByRole('menuitem', { name: item, exact: true }).click();
}
export const print = (page: Page) => center(page).getByRole('button', { name: '打印', exact: true }).click();
export const printed = (page: Page) => page.evaluate(() => (window as unknown as { printed: number }).printed);
/** What went to the system's print window: each page's list and its text. */
export async function paper(page: Page) {
  await expect.poll(() => printed(page)).toBeGreaterThan(0);
  await page.locator('#print-host').waitFor({ state: 'attached' });
  return page.evaluate(() => Array.from(document.getElementById('print-host')!.shadowRoot!.querySelectorAll('section'),
    (s) => ({ list: s.dataset.list!, orientation: s.dataset.orientation!, text: s.textContent! })));
}
export const pdfPages = (pdf: Buffer) => pdf.toString('latin1').match(/\/Type\s*\/Page(?!s)/g)!.length;
export async function download(page: Page, click: () => Promise<void>) {
  const [file] = await Promise.all([page.waitForEvent('download'), click()]);
  return { name: file.suggestedFilename(), path: await file.path() };
}

/** FX-02@R5, with what the case changes about it. */
export async function ranked(change: (t: Tournament) => void = () => {}) {
  const t = at(5);
  change(t);
  return fx(t);
}

/** An event for every list: with a prize, so that the prize lists have something to say. */
export function listed(name: 'FX-02@R5' | 'FX-08') {
  const t = name === 'FX-08' ? json('FX-08') : at(5);
  Object.assign(t, { prizeTable: { prizes: [{ id: 1, category: 'overall', place: 1, amount: 100 }] } });
  return fx(t, { next: name === 'FX-08' });
}
