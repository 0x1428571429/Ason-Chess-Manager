// What leaves the app: the card, the form in its link, templates, the hall's caption.
import { beforeEach, describe, expect, test } from 'bun:test';
import { fromFragment } from '../pages/register/form';
import type { Tournament } from '../src/lib/api';
import { drawCard, TEMPLATES, wrap, type CardText, type TemplateName } from '../src/lib/card';
import { fragment } from '../src/lib/formLink';
import { LANGUAGES, translator } from '../src/lib/i18n';
import { NAMES, type Language } from '../src/lib/languages';
import { loadPromo, savePromo } from '../src/lib/promo';
import { BUILT_IN, emptyForm, fromTournament, parseTemplate } from '../src/lib/templates';

const info = { organizer: 'Club', arbiter: '', city: '迪拜', federation: 'UAE', startDate: '2027-01-02', endDate: '2027-01-03', timeControl: '90+30' };
const tournament = { name: 'Winter <Open> & "Friends"', info } as Tournament;
const card = (template: string): CardText => ({ template, headline: '', note: 'Bring a clock', accent: '', custom: '' });
const names = Object.keys(TEMPLATES) as TemplateName[];
const codes = Object.keys(NAMES) as Language[];
const qr = '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"></svg>';

describe.each(names)('card %s', (name) => {
  test.each(codes)('is written in %s', (code) => {
    const heading = translator(code)('heading');
    const svg = drawCard(card(name), tournament, heading, qr, LANGUAGES[code].rtl);
    expect(svg).toContain(`>${heading}<`);
    expect(svg).not.toContain('{{');
    expect(svg).not.toContain('<Open>');
    expect(svg.includes('direction="rtl"')).toBe(LANGUAGES[code].rtl);
  });

  test('right to left mirrors the lines and the code inside the card', () => {
    const at = (svg: string) => +/x="(\d+)"[^>]*>Heading</.exec(svg)![1];
    const code = (svg: string) => +/<rect x="(\d+)" y="\d+" width="\d+" height="\d+" rx="14"/.exec(svg)![1];
    const [ltr, rtl] = [false, true].map((r) => drawCard(card(name), tournament, 'Heading', qr, r));
    expect(at(rtl)).toBe(750 - at(ltr));
    expect(code(rtl)).toBeGreaterThanOrEqual(0);
    expect(code(rtl)).toBeLessThan(code(ltr));
  });
});

test('long names wrap and end in an ellipsis', () => {
  expect(wrap('迪拜冬季国际象棋公开赛青少年组第一届邀请赛', 5, 2).at(-1)).toEndWith('…');
  expect(wrap('a few words here', 40, 3)).toEqual(['a few words here']);
});

test('the form travels in the link unchanged, in any script', () => {
  const form = { ...emptyForm, fee: '100', venue: 'قاعة ١', questions: [{ label: 'टी-शर्ट', options: ['S'], required: true }], fields: { club: 'required' as const } };
  const read = fromFragment(fragment(tournament, form));
  expect([read.name, read.fee, read.venue, read.questions, read.fields.club]).toEqual([tournament.name, '100', 'قاعة ١', form.questions, 'required']);
});

describe('templates', () => {
  test('every built-in one reads back', () => {
    for (const { key, template } of BUILT_IN) {
      expect(parseTemplate(JSON.stringify(template))?.system).toBe(template.system);
      expect(key in LANGUAGES.en.text).toBe(true);
    }
  });

  test('files that are something else are refused', () => {
    for (const text of ['', '[]', '{"format":"x"}', '{"format":"open-pairing.template","version":2,"name":""}']) expect(parseTemplate(text)).toBeNull();
  });

  test('a tournament becomes a template without its dates and keeps the card language', () => {
    const past = { ...tournament, system: 'swiss', roundsPlanned: 7, cycles: 1, protectClub: true, accelerated: false, tieBreaks: [],
      form: { ...emptyForm, deadline: '2027-01-01' }, card: { ...card('clock'), language: 'ar', svg: '<svg/>' } } as unknown as Tournament;
    const made = fromTournament(past);
    expect([made.form.deadline, made.card.svg, made.card.language, 'startDate' in made.info]).toEqual(['', '', 'ar', false]);
  });
});

describe('the caption under the big screen', () => {
  beforeEach(() => localStorage.clear());

  test('the usual one follows the language', () => {
    savePromo({ ...loadPromo('Scan me'), show: false }, 'Scan me');
    expect(loadPromo('扫码下载')).toMatchObject({ caption: '扫码下载', show: false });
  });

  test('the organizer’s own stays', () => {
    savePromo({ ...loadPromo('Scan me'), caption: 'Our club app' }, 'Scan me');
    expect(loadPromo('扫码下载').caption).toBe('Our club app');
  });
});
