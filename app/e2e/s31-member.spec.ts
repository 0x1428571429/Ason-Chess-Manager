// The helper's page of an invitation link (S31). Invented players only.
import { readFileSync } from 'node:fs';
import { expect, test } from '@playwright/test';
import { event } from './event';
import { state } from './phone';

const PAGE = new URL('../src-tauri/src/member.html', import.meta.url);
const TOKEN = 'invite-0123456789abcdef';

test('S31-E01 a helper who loses the network is told within three seconds, and what was entered then arrives', async ({ page }) => {
  const made = await event(1, 10);
  made.send('crew_manage', { index: 0, change: { do: 'switch', on: true } });
  made.send('crew_manage', { index: 0, change: { do: 'invite', name: '李裁判', role: 'deputy', from: 1, to: 3, token: TOKEN, now: Date.now() } });
  // The desktop's two routes, answered by the same core.
  let down = false;
  await page.route(/\/team(\?[^/]*)?$/, (route) => route.fulfill({ contentType: 'text/html', body: readFileSync(PAGE, 'utf8') }));
  await page.route(/\/team\/.*/, (route) => {
    if (down) return route.abort();
    const body = route.request().postDataJSON() as { invite?: string; key?: string; request?: object };
    const join = new URL(route.request().url()).pathname === '/team/join';
    const answer = join
      ? made.send<{ Ok?: string; Err?: string }>('crew_join', { index: 0, invite: body.invite, key: 'member-key-0123456789', now: Date.now() })
      : made.send<{ Ok?: unknown; Err?: string }>('crew_apply', { index: 0, key: body.key, request: body.request, now: Date.now() });
    if (answer.Err) return route.fulfill({ status: 403, json: { error: answer.Err } });
    return route.fulfill({ json: join ? { key: 'member-key-0123456789' } : answer.Ok });
  });
  await page.goto(`/team?lang=zh#${TOKEN}`);
  const box = (n: number) => page.getByRole('combobox', { name: `第 ${n} 台结果` });
  await box(1).selectOption({ label: '1 – 0' });
  await expect.poll(() => state(made).rounds[0].boards[0].result).toBe('whiteWins');
  // Tables outside the given range have no control.
  await expect(box(4)).toHaveCount(0);

  down = true;
  await expect(page.getByRole('status')).toHaveText('协同已断开，正在重连', { timeout: 3000 });
  await box(2).selectOption({ label: '½ – ½' });
  await box(3).selectOption({ label: '0 – 1' });
  expect(state(made).rounds[0].boards[1].result).toBeFalsy();
  // Closing the page does not lose them.
  await page.reload();
  down = false;
  await expect.poll(() => state(made).rounds[0].boards.slice(0, 3).map((b) => b.result)).toEqual(['whiteWins', 'draw', 'blackWins']);
  await expect(page.getByRole('status')).toHaveCount(0);
  await expect(page.getByText('还没发出')).toHaveCount(0);
});
