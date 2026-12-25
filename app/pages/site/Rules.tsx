// S24: the public rule table. The same data and words as About, without case numbers.
import type { Language } from '../../src/lib/languages';
import { CHECKED } from '../../src/lib/rules';
import { RuleTable } from '../../src/views/extras/RuleTable';
import { ar } from '../../src/locales/rules/ar';
import { de } from '../../src/locales/rules/de';
import { en } from '../../src/locales/rules/en';
import { es } from '../../src/locales/rules/es';
import { fr } from '../../src/locales/rules/fr';
import { hi } from '../../src/locales/rules/hi';
import { ru } from '../../src/locales/rules/ru';
import { zh } from '../../src/locales/rules/zh';
import { zhHant } from '../../src/locales/rules/zh-Hant';

export const RULE_WORDS: Record<Language, Record<string, string>> = { en, zh, 'zh-Hant': zhHant, es, ru, de, fr, ar, hi };

export function Rules({ language }: { language: Language }) {
  const say = (key: string) => RULE_WORDS[language][key]!;
  return (
    <main className="rules">
      <p><a href="#">{say('abBack')}</a></p>
      <h1>{say('abSiteTitle')}</h1>
      <p>{say('abLead')}</p>
      <RuleTable say={say} />
      <p>{say('abChecked').replace('{n}', CHECKED)}</p>
    </main>
  );
}
