// The pre-event checklist (S32 R59). Nothing here is required of anyone.
import { useEffect, useRef, useState } from 'react';
import { Btn } from '../components/ui';
import { call, type Tournament } from '../lib/api';
import { GROUPS, known, paragraph } from '../lib/checklist';
import { minutesSinceBackup } from '../lib/checks';
import type { Translate } from '../lib/i18n';
import type { Language } from '../lib/languages';
import { nameKey } from '../lib/ties';
import { ar } from '../locales/checklist/ar';
import { de } from '../locales/checklist/de';
import { en } from '../locales/checklist/en';
import { es } from '../locales/checklist/es';
import { fr } from '../locales/checklist/fr';
import { hi } from '../locales/checklist/hi';
import { ru } from '../locales/checklist/ru';
import { zh } from '../locales/checklist/zh';
import { zhHant } from '../locales/checklist/zh-Hant';

export const WORDS: Record<Language, typeof en> = { en, zh, 'zh-Hant': zhHant, es, ru, de, fr, ar, hi };

export function PreEvent({ t, language, index, tournament, onData, onClose }: {
  t: Translate; language: Language; index: number; tournament: Tournament;
  onData: (all: Tournament[]) => void; onClose: () => void;
}) {
  const words = WORDS[language];
  const dialog = useRef<HTMLDialogElement>(null);
  const [backup, setBackup] = useState(false);
  const [text, setText] = useState<string>();
  useEffect(() => {
    dialog.current?.showModal();
    void minutesSinceBackup().then((since) => setBackup(since !== undefined));
  }, []);
  const kept = tournament.checklist ?? {};
  const auto = known(tournament, backup);
  const done = (item: string) => auto[item] ?? !!kept.ticked?.includes(item);
  const keep = (checklist: typeof kept) => void call('set_checklist', { index, checklist }).then(onData);
  const value = (item: string) => {
    if (item === 'format') return `${t(tournament.system === 'swiss' ? 'swiss' : 'roundRobin')} · ${tournament.roundsPlanned}`;
    if (item === 'tieBreaks') return tournament.tieBreakList.map((tie) => t(nameKey(tie.code))).join(' → ');
    if (item === 'timeControl') return tournament.info.timeControl || words.unfilled;
    if (item === 'prizes') return tournament.info.prizes || words.unfilled;
    return '';
  };
  const make = () => setText(paragraph(tournament, tournament.tieBreakList, {
    swiss: t('swiss'), roundRobin: t('roundRobin'), tieBreak: (code) => t(nameKey(code)),
    line: (key, a, b) => words[`line${key[0]!.toUpperCase()}${key.slice(1)}` as 'lineFormat'].replace('{a}', String(a)).replace('{b}', String(b)),
  }));

  return (
    <dialog ref={dialog} className="pre-event" aria-label={words.title} onClose={onClose}>
      <h2>{words.title} · {tournament.name}</h2>
      {(Object.keys(GROUPS) as (keyof typeof GROUPS)[]).map((group) => (
        <fieldset key={group}>
          <legend>{words[group]} {GROUPS[group].filter(done).length}/{GROUPS[group].length}</legend>
          {GROUPS[group].map((item) => (
            <div key={item} className="item">
              <label>
                <input type="checkbox" checked={done(item)} disabled={item in auto} onChange={(e) => keep({ ...kept, ticked: e.target.checked ? [...kept.ticked ?? [], item] : kept.ticked?.filter((i) => i !== item) })} />
                {words[item as keyof typeof en]}
              </label>
              <span>{value(item)}</span>
              {item === 'late' && (
                <input type="number" min={0} max={999} aria-label={words.lateInput} placeholder={words.unfilled} defaultValue={kept.lateMinutes ?? ''}
                  onBlur={(e) => keep({ ...kept, lateMinutes: e.target.value === '' ? null : Math.min(999, Math.max(0, Math.round(Number(e.target.value)))) })} />
              )}
            </div>
          ))}
          {group === 'rules' && <Btn onClick={make}>{words.make}</Btn>}
          {group === 'rules' && text !== undefined && (
            <div className="made">
              <textarea readOnly rows={8} aria-label={words.make} value={text} />
              <Btn onClick={() => void navigator.clipboard.writeText(text)}>{words.copy}</Btn>
            </div>
          )}
        </fieldset>
      ))}
      <footer>
        <Btn onClick={() => window.print()}>{words.printAll}</Btn>
        <Btn variant="primary" onClick={() => dialog.current?.close()}>{t('close')}</Btn>
      </footer>
    </dialog>
  );
}
