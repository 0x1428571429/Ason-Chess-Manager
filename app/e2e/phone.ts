// The desktop's side of the phone pages: the built page, answered by the same core.
import { readFileSync } from 'node:fs';
import type { Page } from '@playwright/test';
import type { Tournament } from '../src/lib/api';
import { event } from './event';

const PAGE = new URL('../src-tauri/src/phone.html', import.meta.url);
export type Made = Awaited<ReturnType<typeof event>>;
export const CODE = 'deputycode234';
export const AT = new Date('2026-05-02T14:00:00').getTime();

/** One round, published, with players sending their own results. */
export async function published(players = 10, settings: object = {}) {
  const made = await event(1, players);
  made.send('publish_round', { index: 0, round: 1 });
  made.send('set_phone', { index: 0, settings: { selfReport: true, cardDirect: false, deputyReview: false, deputies: [], ...settings } });
  return made;
}

export const state = (made: Made) => (made.saved() as unknown as Tournament[])[0];

/** A report as the desk hands it to the core. */
export function report(made: Made, number: number, result: string, more: object = {}) {
  const game = state(made).rounds[0].boards[number - 1];
  return made.send<{ taken?: string; refused?: string }>('phone_submit', {
    index: 0,
    now: AT,
    report: { source: 'player', round: 1, board: number - 1, white: game.white, black: game.black, result, side: 'white', ...more },
  });
}

/** Serves the phone page; `down` stands for a phone out of reach. */
export async function serve(page: Page, made: Made, down: () => boolean = () => false) {
  await page.route(/\/r(\?[^/]*)?$/, (route) => route.fulfill({ contentType: 'text/html', body: readFileSync(PAGE, 'utf8') }));
  await page.route(/\/phone\/.*/, async (route) => {
    if (down()) return route.abort();
    const path = new URL(route.request().url()).pathname;
    const body = route.request().postDataJSON() as Record<string, never>;
    const t = state(made);
    if (path === '/phone/deputy') {
      const view = made.send<object | null>('deputy_view', { index: 0, code: body.code });
      return view ? route.fulfill({ json: view }) : route.fulfill({ status: 403, json: { error: 'notAllowed' } });
    }
    if (path === '/phone/deputy/report') {
      const results = (body.reports as { key: string; at: number }[]).slice().sort((a, b) => a.at - b.at).map((entry) => {
        const answer = made.send<{ taken?: string; refused?: string }>('phone_submit', { index: 0, now: Date.now(), report: { ...entry, source: 'deputy', code: body.code } });
        return { key: entry.key, taken: answer.taken, error: answer.refused };
      });
      return route.fulfill({ json: { results } });
    }
    // A table code here is "table-<number>-<round>".
    const [, number, round] = String(body.t).split('-');
    const game = t.rounds[Number(round) - 1].boards[Number(number) - 1];
    const over = t.rounds.length !== Number(round);
    if (path === '/phone/board') {
      return route.fulfill({ json: { state: over ? 'roundOver' : 'open', round: Number(round), number: Number(number), white: t.players[game.white - 1].name, black: t.players[game.black - 1].name } });
    }
    const answer = made.send<{ taken?: string; refused?: string }>('phone_submit', {
      index: 0, now: AT, report: { source: 'player', round: Number(round), board: Number(number) - 1, white: game.white, black: game.black, result: body.result, side: body.side, key: body.key },
    });
    return answer.refused ? route.fulfill({ status: 409, json: { error: answer.refused } }) : route.fulfill({ json: answer });
  });
}
