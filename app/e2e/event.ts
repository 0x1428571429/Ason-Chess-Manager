import { readFileSync } from 'node:fs';
import { expect, type Page } from '@playwright/test';
import type { GameResult, Tournament } from '../src/lib/api';
import { loadCore } from '../src/lib/core';

const wasm = readFileSync(new URL('../src/demo/op_web.wasm', import.meta.url));

/** A Swiss event with this many rounds paired; all but the last are played. */
export async function event(rounds = 1, players = 10, planned = Math.max(5, rounds), before?: (round: number, send: (name: string, args: object) => void) => void, system: 'swiss' | 'roundRobin' = 'swiss') {
  const core = await loadCore(new Uint8Array(wasm).buffer);
  const send = <T = Tournament[]>(name: string, args: object = {}) => core<T>({ [name]: args });
  send('load', { all: [] });
  send('create', { name: 'T', system, rounds: planned });
  send('add_players', { index: 0, text: Array.from({ length: players }, (_, i) => `Player ${i + 1}, ${2400 - i}`).join('\n') });
  for (let round = 0; round < rounds; round++) {
    before?.(round + 1, send);
    const all = send('pair', { index: 0 });
    if (round < rounds - 1) {
      all[0].rounds[round].boards.forEach((_, board) => send('set_result', { index: 0, round, board, result: 'whiteWins' satisfies GameResult }));
    }
  }
  return {
    send,
    set: (round: number, board: number, result: GameResult) => send('set_result', { index: 0, round: round - 1, board: board - 1, result }),
    saved: () => send<object[]>('save'),
  };
}

/** Opens the app on that event, on its pairings. */
export async function open(page: Page, made: Pick<Awaited<ReturnType<typeof event>>, 'set' | 'saved'>, stored: Record<string, string> = {}) {
  await page.addInitScript(([all, more]) => {
    // Once: a reload keeps what has been entered since.
    if (sessionStorage.getItem('open-pairing-demo-zh')) return;
    sessionStorage.setItem('open-pairing-demo-zh', all as string);
    for (const [key, value] of Object.entries(more as Record<string, string>)) localStorage.setItem(key, value);
  }, [JSON.stringify(made.saved()), stored] as const);
  await page.goto('/?lang=zh');
  await page.getByRole('tab', { name: '对阵' }).click();
}

export const entry = (page: Page) => page.getByRole('dialog', { name: '录成绩' });
export const row = (page: Page, board: number) =>
  entry(page).locator('.game:not(.head):not(.bye)').filter({ has: page.locator(`span:first-child:text-is("${board}")`) });
export const result = (page: Page, board: number) => row(page, board).locator('.result > button');
export const focused = (page: Page) => entry(page).locator('.game.current > span:first-child');
export const progress = (page: Page) => entry(page).locator('output');

/** F7, and the window there to take keys. */
export async function f7(page: Page) {
  await page.keyboard.press('F7');
  await expect(entry(page)).toBeVisible();
}

/** Where the focus is and what a board shows, checked together. */
export async function now(page: Page, board: number, shown: string, at: number) {
  await expect(result(page, board)).toHaveText(shown);
  await expect(focused(page)).toHaveText(String(at));
}

/** A key exactly as a keyboard layout or an input method sends it. */
export async function key(page: Page, code: string, sent: string, virtual: number, shift = false) {
  const cdp = await page.context().newCDPSession(page);
  const common = { code, key: sent, windowsVirtualKeyCode: virtual, modifiers: shift ? 8 : 0 };
  await cdp.send('Input.dispatchKeyEvent', { type: 'rawKeyDown', ...common });
  await cdp.send('Input.dispatchKeyEvent', { type: 'keyUp', ...common });
  await cdp.detach();
}

/** Answers the pairing window (S10) with what it proposes. */
export async function confirmPair(page: Page) {
  // Missing or adjourned results are said at once, with no window before them.
  await expect(page.getByRole('alertdialog').first()).toBeVisible();
  const answer = page.getByRole('button', { name: '编排 (Enter)' });
  if (await answer.count()) await answer.click();
}

/** Goes past the data checks (S34) where they stand before a way out. */
export async function passChecks(page: Page) {
  const panel = page.getByRole('dialog', { name: '数据检查' });
  if (!(await panel.waitFor({ timeout: 2000 }).then(() => true, () => false))) return;
  // The way out carries the name of what it goes on to do, and is the last button.
  await panel.locator('button').last().click();
}
