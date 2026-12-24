import { useEffect, useEffectEvent, useRef } from 'react';
import type { Tournament } from '../lib/api';
import { fixable, say, type Finding } from '../lib/checks';
import type { Translate } from '../lib/i18n';
import { keyOf, loadBindings } from '../lib/shortcuts';
import { Btn } from '../components/ui';

const MARKS = { error: '✕', warn: '!', info: 'i' };
const ORDER = { error: 0, warn: 1, info: 2 };

/** What was found before pairing: put right one by one, or passed over.
 *  Enter goes on when nothing stands in the way; Esc goes back. */
export function PairChecks({ t, language, tournament, findings, onFix, onBack, onPair }: {
  t: Translate; language: string; tournament: Tournament; findings: Finding[];
  onFix: (finding: Finding) => void; onBack: () => void; onPair: () => void;
}) {
  const box = useRef<HTMLDivElement>(null);
  const stopped = findings.some((f) => f.level === 'error');
  const missing = findings.find((f) => f.id === 'missing_result');
  const next = tournament.rounds.length + 1;
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (event.key === 'Escape') onBack();
    else if (event.key === 'Enter' && !stopped && !(document.activeElement as HTMLElement | null)?.dataset.back) onPair();
    else return;
    event.preventDefault();
    event.stopPropagation();
  });
  useEffect(() => {
    box.current?.querySelector('button')?.focus();
    const listen = (event: KeyboardEvent) => onKey(event);
    // Before the focused button gets the key: Enter goes on, not into a repair.
    window.addEventListener('keydown', listen, true);
    return () => window.removeEventListener('keydown', listen, true);
  }, []);
  const title = t('checksTitle', next);
  return (
    <div className="ask wide">
      <div role="alertdialog" aria-modal="true" aria-label={title} ref={box}>
        <h2>{title}</h2>
        {missing && <p>{t('cannotPairMissing', missing.round, missing.count, next)}</p>}
        <ul className="findings">
          {[...findings].sort((a, b) => ORDER[a.level] - ORDER[b.level]).map((f, i) => (
            <li key={i} data-check={f.id} data-level={f.level}>
              <span aria-hidden="true">{MARKS[f.level]}</span>
              <span>{say(f, t, tournament, language)}</span>
              {fixable(f) && (
                <Btn onClick={() => onFix(f)}>{f.id === 'missing_result' ? t('withKey', t('goEnter'), keyOf(loadBindings(), 'results')) : t('goFix')}</Btn>
              )}
            </li>
          ))}
        </ul>
        <div className="row">
          <span className="spacer" />
          <Btn data-back="1" onClick={onBack}>{t(stopped ? 'close' : 'back')}</Btn>
          <Btn variant="primary" disabled={stopped} onClick={onPair}>{t('goOnPairing')}</Btn>
        </div>
      </div>
    </div>
  );
}
