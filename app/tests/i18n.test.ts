import { describe, expect, test } from 'bun:test';
import { Glob } from 'bun';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { MORE as signup } from '../pages/register/signupStrings';
import { STRINGS as register } from '../pages/register/strings';
import { STRINGS as results } from '../pages/results/strings';
import { STRINGS as site } from '../pages/site/strings';
import { LANGUAGES, initialLanguage, materialsLanguage, screenLanguage, setPreference, translator } from '../src/lib/i18n';
import { NAMES, resolveLanguage, type Language } from '../src/lib/languages';

const app = join(import.meta.dirname, '..');
const codes = Object.keys(NAMES) as Language[];
const sets: Record<string, Record<Language, Record<string, string>>> = {
  app: Object.fromEntries(codes.map((c) => [c, LANGUAGES[c].text])) as never,
  register, signup, results, site,
};
const holes = (text: string) => (text.match(/\{\w+\}/g) ?? []).sort().join();

describe.each(Object.entries(sets))('%s strings', (_, strings) => {
  test.each(codes)('%s has every key, filled, with the same placeholders', (code) => {
    expect(Object.keys(strings[code]).sort()).toEqual(Object.keys(strings.en).sort());
    for (const [key, english] of Object.entries(strings.en)) {
      expect(`${key}: ${String(strings[code][key]).trim()}`).not.toBe(`${key}: `);
      expect(`${key}: ${holes(strings[code][key])}`).toBe(`${key}: ${holes(english)}`);
    }
  });

  // A forgotten translation is most often an English sentence left in place.
  test.each(codes.slice(1))('%s leaves no English sentence', (code) => {
    const left = Object.entries(strings.en).filter(([key, english]) => english.split(' ').length > 2 && strings[code][key] === english);
    expect(left).toEqual([]);
  });
});

test('every error the core reports has a message', () => {
  const rust = readFileSync(join(app, '../crates/core/src/lib.rs'), 'utf8');
  const variants = rust.slice(rust.indexOf('pub enum Error {'), rust.indexOf('impl Tournament'))
    .match(/^ {4}[A-Z]\w+(?=,)/gm)!.map((v) => v.trim()).map((v) => v[0].toLowerCase() + v.slice(1));
  expect(variants.length).toBeGreaterThan(10);
  expect(variants.filter((v) => !(v in LANGUAGES.en.text))).toEqual([]);
});

// Words written straight into a view would stay put when the language changes.
test('no view carries words of its own', () => {
  const allowed = ['Ason Chess Manager', 'GitHub'];
  const found: string[] = [];
  for (const file of new Glob('{src,pages/*}/*.tsx').scanSync(app)) {
    const text = readFileSync(join(app, file), 'utf8');
    for (const [, words] of text.matchAll(/(?:aria-label|title|alt|placeholder)="([^"]*\p{L}{2}[^"]*)"|>\s*([A-Z\u4e00-\u9fff][^<>{}()=;|&]*\p{L}{2}[^<>{}()=;|&]*?)\s*<\//gu).map((m) => [m[0], m[1] ?? m[2]])) {
      if (!allowed.includes(words) && !/^(https?:|[A-Z](, [A-Z])+$)/.test(words)) found.push(`${file}: ${words}`);
    }
  }
  expect(found).toEqual([]);
});

// A translation made while handling an event and kept in state goes stale.
test('messages are kept as keys, not as translated text', () => {
  const stale = [...new Glob('src/**/*.tsx').scanSync(app)].flatMap((file) =>
    (readFileSync(join(app, file), 'utf8').match(/(set[A-Z]\w*|fail)\([^)\n]*\bt\(/g) ?? []).map((hit) => `${file}: ${hit}`));
  expect(stale).toEqual([]);
});

describe('which language', () => {
  test('system locales', () => {
    expect(resolveLanguage('zh-CN')).toBe('zh');
    expect(resolveLanguage('zh-TW')).toBe('zh-Hant');
    expect(resolveLanguage('zh-Hant-HK')).toBe('zh-Hant');
    expect(resolveLanguage('es-MX')).toBe('es');
    expect(resolveLanguage('ja-JP')).toBe('en');
  });

  test('interface, cards and big screen are chosen apart', () => {
    localStorage.clear();
    setPreference('language', 'de');
    expect([initialLanguage(), materialsLanguage('de'), screenLanguage()]).toEqual(['de', 'de', 'de']);
    setPreference('materials', 'ar');
    setPreference('screenLanguage', 'hi');
    expect([initialLanguage(), materialsLanguage('de'), screenLanguage()]).toEqual(['de', 'ar', 'hi']);
    setPreference('materials', '');
    expect(materialsLanguage('fr')).toBe('fr');
  });

  test('numbers go into the sentence', () => {
    for (const code of codes) expect(translator(code)('round', 3)).toContain('3');
  });
});

// The browser words its own file button in the system's language, not the app's.
test('file inputs hide inside a button the app words', () => {
  const bare = [...new Glob('src/**/*.tsx').scanSync(app)].flatMap((file) => {
    const lines = readFileSync(join(app, file), 'utf8').split('\n');
    return lines.flatMap((line, i) => (line.includes('type="file"') && !`${lines[i - 1]}${line}`.includes('className="file ') ? [`${file}:${i + 1}`] : []));
  });
  expect(bare).toEqual([]);
});
