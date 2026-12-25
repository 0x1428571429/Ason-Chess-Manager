// S34 4.3 to 8.5, on the screens. Invented players only.
import { expect, test, type Page } from '@playwright/test';
import { zh as base } from '../src/locales/zh';
import { zh } from '../src/locales/quality/zh';
import { zh as sheet } from '../src/locales/sheet/zh';
import { event, open } from './event';

type Player = Record<string, unknown> & { name: string };
type Saved = { name: string; players: Player[]; rounds: { boards: { white: number; black: number; result: string | null }[] }[]; info: Record<string, unknown> };

const fill = (text: string, ...values: (string | number)[]) => values.reduce<string>((out, v, i) => out.replace(`{${'nmk'[i]}}`, String(v)), text);
/** A message with its blanks filled by whatever. */
const says = (text: string) => new RegExp(text.split(/\{\w+\}/).map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('.*?'));
const fake = { 'publish.fake': '1', 'publish.account': 'arbiter-a' };

/** An event as `event` makes it, then changed as a file read in could be. */
async function seeded(page: Page, change: (t: Saved) => void = () => {}, rounds = 1, players = 6, planned = 9) {
  const made = await event(rounds, players, planned);
  if (rounds) for (let board = 1; board <= Math.floor(players / 2); board++) made.set(rounds, board, 'whiteWins');
  const t = made.saved()[0] as Saved;
  t.name = 'Sample Open 2026';
  t.info = { ...t.info, title: '', startDate: '2026-12-20', endDate: '2026-12-28', organizer: 'Sample Club', arbiter: 'Arbiter Test' };
  change(t);
  made.send('load', { all: [t] });
  await open(page, made, fake);
}
const tab = (page: Page, name: string) => page.getByRole('tab', { name, exact: true }).click();
const panel = (page: Page) => page.getByRole('dialog', { name: zh.qcTitle });
const notes = (page: Page) => page.locator('.quality-notes');
const line = (page: Page, id: string) => page.locator(`.quality-gate li[data-finding="${id}"], .quality-notes li[data-finding="${id}"]`).first();
const publishWindow = (page: Page) => page.getByRole('dialog', { name: '发布', exact: false }).first();
/** The publish window, and its button pressed. */
async function publish(page: Page) {
  await page.getByRole('button', { name: '互联网', exact: true }).click();
  await page.getByRole('menuitem', { name: '发布' }).click();
  await page.getByRole('dialog').getByRole('button', { name: '发布', exact: true }).click();
}
const go = (page: Page) => panel(page).getByRole('button', { name: '发布', exact: true });
const sent = (page: Page) => page.getByRole('button', { name: zh.qcData });
/** Publishes, going past the panel when it has something to say. */
async function published(page: Page) {
  await publish(page);
  await expect(panel(page).or(sent(page)).first()).toBeVisible();
  if (await panel(page).isVisible()) await go(page).click();
  await expect(sent(page)).toBeVisible();
}
const bell = (page: Page) => page.getByRole('button', { name: new RegExp(`^${zh.qcHub}`) });
const hub = (page: Page) => page.getByRole('dialog', { name: zh.qcHub });
const edit = (page: Page, name: RegExp) => page.getByRole('row', { name }).getByRole('button', { name: '编辑', exact: true }).click();

test('S34 T-Q-P38-N a seat taken twice bars publication and names the boards', async ({ page }) => {
  await seeded(page, (t) => { t.rounds[0]!.boards[1]!.white = t.rounds[0]!.boards[0]!.white; });
  // The publish menu stays open to this one, which says where to look.
  await bell(page).click();
  await expect(hub(page).locator('li[data-finding="p38"]')).toContainText('第 1 台和第 2 台');
  await expect(hub(page).locator('li[data-finding="p38"]')).toContainText(says(zh.qcP38));
  await hub(page).getByRole('button', { name: fill(zh.qcToBoard, 1) }).click();
  await expect(page.getByRole('tab', { name: '对阵' })).toHaveAttribute('aria-selected', 'true');
});

test('S34 T-Q-P41-N pairing asks about two forfeits running, and withdraws from there', async ({ page }) => {
  const made = await event(0, 8, 9);
  for (let round = 0; round < 2; round++) {
    made.send('pair', { index: 0 });
    const boards = (made.saved()[0] as Saved).rounds[round]!.boards;
    boards.forEach((b, at) => made.set(round + 1, at + 1, b.white === 1 ? 'blackForfeitWin' : b.black === 1 ? 'whiteForfeitWin' : 'draw'));
  }
  await open(page, made);
  await page.keyboard.press('F6');
  await expect(line(page, 'p41')).toContainText('连续 2 轮弃权');
  await expect(line(page, 'p41')).toContainText(says(zh.qcP41));
  await line(page, 'p41').getByRole('button', { name: fill(zh.qcWithdraw, 3) }).click();
  await expect(page.locator('li[data-finding="p41"]')).toHaveCount(0);
});

test('S34 T-Q-P43-N an unrecorded game is counted in the publish panel', async ({ page }) => {
  await seeded(page, (t) => { t.rounds[0]!.boards[0]!.result = null; });
  await publish(page);
  await expect(line(page, 'p43')).toContainText(fill(zh.qcP43, 1, 1));
  await expect(go(page)).toBeEnabled();
});

test('S34 T-Q-P44-N garbled text bars publication until it is read again', async ({ page }) => {
  await seeded(page, (t) => { t.players[0]!.name = 'MÃ¼ller, Testa'; });
  await publish(page);
  await expect(go(page)).toBeDisabled();
  await expect(line(page, 'p44')).toContainText(says(zh.qcP44));
  await line(page, 'p44').getByRole('button', { name: fill(zh.qcRedecode, 'Windows-1252') }).click();
  await expect(page.locator('li[data-finding="p44"]')).toHaveCount(0);
  await panel(page).getByRole('button', { name: zh.qcCancel }).click();
  await publishWindow(page).getByRole('button', { name: base.close, exact: true }).click();
  await tab(page, '棋手');
  await expect(page.locator('table')).toContainText('Müller, Testa');
});

test('S34 T-Q-P45-N invisible characters are said to be removed, with a way back', async ({ page }) => {
  await seeded(page, () => {}, 0);
  await tab(page, '棋手');
  await page.locator('.paste textarea').fill('Testz\u200B, Ana');
  await page.locator('.paste').getByRole('button', { name: '添加', exact: true }).click();
  await expect(page.locator('.quality-saved')).toContainText(fill(zh.qcP45, 1));
  await expect(page.locator('.quality-saved').getByRole('button', { name: zh.qcUndo })).toBeVisible();
});

test('S34 4.4 two saves with the same thing within ten seconds are one note', async ({ page }) => {
  await seeded(page, () => {}, 0);
  await tab(page, '棋手');
  for (const name of ['Testz\u200B, Ana', 'Testy\u200B, Bo']) {
    await page.locator('.paste textarea').fill(name);
    await page.locator('.paste').getByRole('button', { name: '添加', exact: true }).click();
    await expect(page.locator('table')).toContainText(name.replace('\u200B', ''));
  }
  await expect(page.locator('.quality-saved')).toContainText(fill(zh.qcP45, 2));
});

test('S34 T-Q-P46-N a report before every result is in says how far it reaches', async ({ page }) => {
  await seeded(page, (t) => { t.rounds[1]!.boards[0]!.result = null; }, 2);
  await page.getByRole('button', { name: '报告', exact: true }).click();
  await expect(line(page, 'p46')).toContainText(fill(zh.qcP46, 1, 1));
  await line(page, 'p46').getByRole('button', { name: zh.qcEnterResults }).click();
  await expect(panel(page)).toBeHidden();
});

test('S34 T-Q-P47-N a name that is not complete is noted as it stands', async ({ page }) => {
  await seeded(page, (t) => { t.players[0]!.name = 'Aa'; });
  await tab(page, '棋手');
  await expect(line(page, 'p47')).toContainText(fill(zh.qcP47, 'Aa'));
});

test('S34 T-Q-P48-N a mark in a name moves to its field', async ({ page }) => {
  await seeded(page, (t) => { t.players[0]!.name = 'Testa, Ana (ZJ)'; });
  await tab(page, '棋手');
  await expect(line(page, 'p48')).toContainText(says(zh.qcP48));
  await line(page, 'p48').getByRole('button', { name: zh.qcMoveMark }).click();
  await edit(page, /Testa, Ana/);
  await expect(page.locator('input[name="mark"]')).toHaveValue('ZJ');
  await expect(page.locator('input[name="name"]')).toHaveValue('Testa, Ana');
});

test('S34 T-Q-P49-N a title in the club column moves to the title', async ({ page }) => {
  await seeded(page, (t) => { t.players[0]!.club = 'GM'; t.players[1]!.group = 'PC'; });
  await tab(page, '棋手');
  await expect(notes(page)).toContainText(fill(zh.qcP49Code, 'PC'));
  await notes(page).getByRole('button', { name: zh.qcToTitle }).click();
  await expect(notes(page)).not.toContainText(fill(zh.qcP49Title, 1, 'GM'));
});

test('S34 T-Q-P50-N ratings that are all alike can be cleared', async ({ page }) => {
  await seeded(page, (t) => { t.players.forEach((p) => { p.rating = 1200; }); });
  await tab(page, '棋手');
  await expect(line(page, 'p50')).toContainText(says(zh.qcP50));
  await line(page, 'p50').getByRole('button', { name: zh.qcClearRatings }).click();
  await expect(page.locator('li[data-finding="p50"]')).toHaveCount(0);
});

test('S34 T-Q-P51-N a long club name is listed before a report', async ({ page }) => {
  const long = 'Sample Chess Club Of The Long Name';
  await seeded(page, (t) => { t.players[0]!.club = long; });
  await page.getByRole('button', { name: '报告', exact: true }).click();
  await expect(line(page, 'p51')).toContainText(long);
  await expect(line(page, 'p51').getByRole('button', { name: zh.qcShortName })).toBeVisible();
});

test('S34 T-Q-P52-N a practice event is kept from publication until made real', async ({ page }) => {
  await seeded(page);
  await tab(page, '设置');
  await page.getByLabel(zh.qcKind).selectOption('practice');
  await publish(page);
  await expect(go(page)).toBeDisabled();
  await expect(line(page, 'p52')).toContainText(says(zh.qcP52));
  await line(page, 'p52').getByRole('button', { name: zh.qcMakeFormal }).click();
  await expect(page.locator('li[data-finding="p52"]')).toHaveCount(0);
});

test('S34 T-Q-23-N province codes move to the region in one press', async ({ page }) => {
  await seeded(page, (t) => { t.info.federation = 'VIE'; t.players.forEach((p, i) => { p.federation = i < 30 ? 'HPH' : 'VIE'; }); }, 1, 40);
  await tab(page, '棋手');
  await expect(line(page, 'q45')).toContainText('30 个');
  await expect(line(page, 'q45')).toContainText(says(zh.qcQ45));
  await line(page, 'q45').getByRole('button', { name: fill(zh.qcToRegion, 'VIE') }).click();
  await expect(page.locator('li[data-finding="q45"]')).toHaveCount(0);
});

test('S34 T-Q-24-N two people on one line are split into two', async ({ page }) => {
  await seeded(page, (t) => { t.players[0]!.name = 'Testa + Testb'; }, 0);
  await tab(page, '棋手');
  await expect(line(page, 'q46')).toContainText(says(zh.qcQ46));
  await line(page, 'q46').getByRole('button', { name: zh.qcSplitTwo }).click();
  await expect(page.locator('table')).toContainText('Testb');
  await expect(page.locator('li[data-finding="q46"]')).toHaveCount(0);
});

test('S34 T-Q-P38-B a game and a bye in one round are caught on the screen too', async ({ page }) => {
  await seeded(page, (t) => { const round = t.rounds[0] as unknown as { boards: { white: number }[]; byes: { player: number }[] }; round.byes[0]!.player = round.boards[0]!.white; }, 1, 7);
  await bell(page).click();
  await expect(hub(page).locator('li[data-finding="p38"]')).toContainText(says(zh.qcP38Bye));
});

test('S34 T-Q-P43-E a round all recorded is only listed, and an empty hub says so', async ({ page }) => {
  await seeded(page);
  await bell(page).click();
  await expect(hub(page).locator('li[data-finding="p43"]')).toContainText(says(zh.qcP43Done));
});

test('S34 4.4 with everything waved through, the bell says there is nothing', async ({ page }) => {
  await seeded(page, () => {}, 0);
  await bell(page).click();
  const waved = hub(page).locator('li[data-finding]').getByRole('button', { name: zh.qcIgnore });
  await expect(waved.first()).toBeVisible();
  while (await waved.count()) {
    const before = await waved.count();
    await waved.first().click();
    await expect(waved).toHaveCount(before - 1);
  }
  await expect(hub(page)).toContainText(zh.qcHubEmpty);
});

test('S34 T-Q-P49 a person in the club column, and one code that is no federation', async ({ page }) => {
  await seeded(page, (t) => { t.info.federation = 'CHN'; t.players[0]!.club = 'Testman, Coach'; t.players[1]!.federation = 'ZZZ'; }, 0);
  await tab(page, '棋手');
  await expect(notes(page)).toContainText(says(zh.qcP49Club));
  await expect(line(page, 'q45one')).toContainText(says(zh.qcQ45One));
  await edit(page, /Player 1\b/);
  for (const text of [zh.qcMarkHelp, zh.qcRegionHelp]) await expect(page.locator(`form.editor .help[title="${text}"]`)).toHaveCount(1);
});

test('S34 T-Q-04 entering bad data opens no window of its own, and pairing still works', async ({ page }) => {
  await seeded(page, () => {}, 0);
  await tab(page, '棋手');
  for (const text of ['Aa', 'Testa, Ana (ZJ)', 'Testc + Testd', 'MÃ¼ller, Testo']) {
    await page.locator('.paste textarea').fill(text);
    await page.locator('.paste').getByRole('button', { name: '添加', exact: true }).click();
    await expect(page.locator('table')).toContainText(text);
    await expect(page.getByRole('dialog')).toHaveCount(0);
    await expect(page.getByRole('alertdialog')).toHaveCount(0);
  }
  await tab(page, '对阵');
  await page.keyboard.press('F6');
  // What S06 asks before any pairing is answered; nothing about the bad entries stands in the way.
  // The options and the S06 check come in either order; the bad entries add nothing.
  const next = page.getByRole('button', { name: /^(继续编排|编排 \(Enter\))$/ });
  for (let windows = 0; windows < 2; windows++) {
    await expect(next.first()).toBeVisible();
    await next.first().click();
  }
  await expect(page.getByRole('alertdialog')).toHaveCount(0);
  await expect(page.getByText('Testc + Testd').first()).toBeVisible();
  await expect(page.getByText('第 1 轮还没编排')).toHaveCount(0);
});

test('S34 T-Q-05 what was waved through stays away, and only a new case is said', async ({ page }) => {
  const prize = { id: 1, name: 'U18', ageFrom: null, ageTo: 18, ratingFrom: null, ratingTo: null, sex: '', types: [], groups: [], federations: [], clubs: [], levels: [], grades: [], unratedOnly: false };
  await seeded(page, (t) => {
    t.players.forEach((p, i) => { p.birth = i < 2 ? '' : '2010'; });
    (t as unknown as { categories: object }).categories = { referenceDate: '', manualTypes: false, list: [prize] };
  }, 0);
  // Kept for the ways out, so it is read and waved through from the bell.
  await bell(page).click();
  await hub(page).locator('li[data-finding="p34"]').getByRole('button', { name: zh.qcIgnore }).click();
  await expect(hub(page).locator('li[data-finding="p34"]')).toHaveCount(0);
  await page.reload();
  await bell(page).click();
  await expect(hub(page).locator('li[data-ignored="p34"]')).toHaveCount(1);
  await expect(hub(page).locator('li[data-finding="p34"]')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await tab(page, '棋手');
  await page.locator('.paste textarea').fill('Newcomer, Test, 1500');
  await page.locator('.paste').getByRole('button', { name: '添加', exact: true }).click();
  await expect(page.locator('table')).toContainText('Newcomer');
  await bell(page).click();
  await expect(hub(page).locator('li[data-finding="p34"]')).toContainText(fill(zh.qcP34, 1, 'Newcomer, Test…'));
  // The bell keeps what was waved through, and gives it back.
  await hub(page).locator('li[data-ignored="p34"]').getByRole('button', { name: zh.qcRestore }).click();
  await expect(hub(page).locator('li[data-ignored="p34"]')).toHaveCount(0);
});

test('S34 T-Q-06 a prompt raised to must closes publication, and a must cannot be lowered', async ({ page }) => {
  await seeded(page, (t) => { t.info.organizer = ''; });
  await tab(page, '设置');
  await page.getByText(zh.qcLevels).click();
  await expect(page.locator('.quality-settings').getByLabel(zh.qcN13)).not.toBeChecked();
  await page.locator('.quality-settings').getByLabel(zh.qcN13).click();
  await expect(page.locator('.quality-settings').getByLabel(zh.qcN13)).toBeChecked();
  // Nothing that already bars the way is offered for changing.
  await expect(page.locator('.quality-settings input[type="checkbox"]')).toHaveCount(28);
  await publish(page);
  await expect(line(page, 'p13')).toHaveClass(/must/);
  await expect(go(page)).toBeDisabled();
});

test('S34 T-Q-14 a changed result goes out as a correction, and is shown', async ({ page }) => {
  await seeded(page);
  await published(page);
  await publishWindow(page).getByRole('button', { name: base.close, exact: true }).click();
  await page.keyboard.press('F7');
  const entry = page.getByRole('dialog', { name: '录成绩' });
  await entry.locator('.game:not(.head) .result > button').first().click();
  await entry.locator('.game:not(.head) .result li button').filter({ hasText: '½' }).first().click();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: '互联网', exact: true }).click();
  await page.getByRole('menuitem', { name: '发布' }).click();
  await page.getByLabel(zh.qcReason).fill('scoresheet read again');
  await page.getByRole('dialog').getByRole('button', { name: '更新', exact: false }).click();
  await expect(panel(page).or(page.locator('.corrections li')).first()).toBeVisible();
  if (await panel(page).isVisible()) await panel(page).getByRole('button', { name: '更新', exact: false }).click();
  await expect(page.locator('.corrections li')).toContainText('1-0 → ½-½ · scoresheet read again');
});

test('S34 T-Q-15 a date that reads two ways is asked about before the import', async ({ page }) => {
  await seeded(page, () => {}, 0);
  await tab(page, '棋手');
  await page.getByRole('button', { name: '导入…' }).click();
  const box = page.getByRole('dialog', { name: sheet.importTitle });
  const give = (text: string) => box.locator('input[type=file]').setInputFiles({ name: 'born.csv', mimeType: 'text/csv', buffer: Buffer.from(text) });
  await give('name,birth\nTeste Ana,01/02/2014\nTestf Bo,13/02/2014\nTestg Cy,2026-30-08\n');
  const run = box.getByRole('button', { name: sheet.importRun, exact: true });
  await expect(box).toContainText('01/02/2014 这样的日期按哪种读？');
  await expect(box).toContainText(says(sheet.importDateOrder));
  await expect(run).toBeDisabled();
  await expect(box.locator('tr[data-row="3"]')).not.toContainText(sheet.importAmbiguousBirth);
  await expect(box.locator('tr[data-row="4"]')).toContainText(sheet.importBadBirth);
  await box.getByLabel(sheet.importDateOrder).selectOption('true');
  await run.click();
  await edit(page, /Teste Ana/);
  await expect(page.locator('input[name="birth"]')).toHaveValue('2014-02-01');
});

test('S34 T-Q-16 a title is chosen from the FIDE titles, a national category has its own field', async ({ page }) => {
  await seeded(page, () => {}, 0);
  await tab(page, '棋手');
  await edit(page, /Player 1\b/);
  const options = await page.locator('select[name="title"] option').allTextContents();
  expect(options).toEqual(['', 'GM', 'IM', 'FM', 'CM', 'WGM', 'WIM', 'WFM', 'WCM']);
  await page.locator('input[name="level"]').fill('3N');
  await page.locator('input[name="level"]').press('Enter');
  await edit(page, /Player 1\b/);
  await expect(page.locator('input[name="level"]')).toHaveValue('3N');
});

test('S34 4.4 advice already read at a way out is not said twice', async ({ page }) => {
  await seeded(page, (t) => { t.info.organizer = ''; });
  await publish(page);
  await expect(line(page, 'p13')).toBeVisible();
  await panel(page).getByRole('button', { name: zh.qcCancel }).click();
  await page.getByRole('dialog').getByRole('button', { name: '发布', exact: true }).click();
  await expect(sent(page)).toBeVisible();
  await expect(panel(page)).toBeHidden();
});

test('S34 T-Q-18 a result is chosen with a key, and other typing records nothing', async ({ page }) => {
  await seeded(page, (t) => { t.rounds[0]!.boards.forEach((b) => { b.result = null; }); });
  await page.keyboard.press('F7');
  const entry = page.getByRole('dialog', { name: '录成绩' });
  const first = entry.locator('.game:not(.head) .result > button').first();
  const before = await first.textContent();
  await page.keyboard.type('abc');
  await expect(first).toHaveText(before!);
  // No field takes a result written out.
  await expect(entry.locator('input[type="text"], textarea')).toHaveCount(0);
  await first.press('1');
  await expect(first).not.toHaveText(before!);
});

test('S34 T-Q-20 points are shown and never typed', async ({ page }) => {
  await seeded(page);
  await tab(page, '排名');
  const table = page.locator('table').first();
  await expect(table).toContainText('1');
  await expect(table.locator('input, textarea, select, [contenteditable="true"]')).toHaveCount(0);
  await table.locator('tbody td').nth(2).dblclick();
  await expect(table.locator('input, textarea, [contenteditable="true"]')).toHaveCount(0);
});
