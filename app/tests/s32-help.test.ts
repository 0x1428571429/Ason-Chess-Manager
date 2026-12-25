// S32 help: the chapters and the labels they name.
import { expect, test } from 'bun:test';
import { CHAPTER_TAB, fill, HELP, TAB_CHAPTER } from '../src/lib/help';
import { translator } from '../src/lib/i18n';
import { NAMES, type Language } from '../src/lib/languages';

test('S32 T-C-19 every button the help names is taken from the window’s own translation table', () => {
  const ids = Object.keys(HELP.en.chapters);
  for (const code of Object.keys(NAMES) as Language[]) {
    const t = translator(code);
    expect(Object.keys(HELP[code].chapters)).toEqual(ids);
    for (const [id, [title, body]] of Object.entries(HELP[code].chapters)) {
      expect(title).toBeTruthy();
      const named = fill(body!, (key) => {
        const label = t(key as never);
        // A label that is not there, or still waits for a number, is not a button's name.
        expect(typeof label === 'string' && label !== key && !/[{}]/.test(label), `${code} ${id} {${key}}`).toBe(true);
        return label;
      });
      expect(named).not.toMatch(/\{\w+\}/);
    }
  }
});

test('S32 T-C-18 every tab leads to a chapter there is, and back', () => {
  for (const chapter of Object.values(TAB_CHAPTER)) expect(HELP.en.chapters).toHaveProperty(chapter);
  for (const [chapter, tab] of Object.entries(CHAPTER_TAB)) {
    expect(HELP.en.chapters).toHaveProperty(chapter);
    expect(TAB_CHAPTER).toHaveProperty(tab);
  }
});

test('S32 T-C-19 the Chinese chapters as they are read, with the window’s labels in them', () => {
  const t = translator('zh');
  expect(Object.fromEntries(Object.entries(HELP.zh.chapters).map(([id, [, body]]) => [id, fill(body!, (key) => t(key as never))]))).toEqual({
    start: '“新建比赛”新建赛事；“打开 TRF / JSON”打开保存在文件里的赛事，“导入 TRF…”读入 FIDE 报告。',
    players: '在“棋手”里逐个录入棋手，或用“导入 CSV”导入整份名单。第 1 轮之后加入的棋手用同样的办法录入。',
    pairings: '在“对阵”里，“编排”（F6）编排下一轮；“手工编排”自己摆台次；“删除最后一轮”撤回最后一轮。',
    results: '“录成绩”（F7）每台按一个键并自动跳到下一台；“撤销”撤销上一步。',
    standings: '“排名”（F5）查看排名。破同分的顺序在“设置”的“破同分顺序”里设置。',
    withdraw: '棋手退赛：在“棋手”里选“退赛…”。只缺某几轮：用“缺席与请假”。已经下过棋的棋手不会被删除。',
    print: '“打印”（Ctrl+P）出纸质、PDF 或 CSV 名单；“发布成绩网页”把成绩写成网页。',
    invite: '“邀请函”制作邀请卡和报名表，用来分享。',
    screen: '“大屏”决定赛场第二块屏幕显示什么；“打开大屏”打开它。',
    settings: '“设置”里是赛事名称、轮数、记分和破同分。',
    ratings: '“等级分表”导入并核对棋手等级分所用的名单。',
    phones: '同一局域网内可以用手机记录成绩，其他人也可以凭邀请链接协助办赛。',
  });
});

test('S32 T-C-18 every window that names its chapter names one there is', async () => {
  const src = new URL('../src/', import.meta.url).pathname;
  const named: string[] = [];
  for (const file of new Bun.Glob('**/*.tsx').scanSync(src)) {
    for (const [, chapter] of (await Bun.file(src + file).text()).matchAll(/data-help="(\w+)"/g)) named.push(chapter!);
  }
  expect(named.length).toBeGreaterThan(0);
  for (const chapter of named) expect(HELP.en.chapters).toHaveProperty(chapter);
});
