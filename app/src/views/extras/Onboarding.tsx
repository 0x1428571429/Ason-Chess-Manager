import { useEffect, useState } from 'react';
import { invoke, type Tournament } from '../../lib/api';
import type { Key, Language, Translate } from '../../lib/i18n';
import { guideStep, setGuideStep, stepDone, STEPS_IN_GUIDE } from '../../lib/guide';
import { Btn } from '../../components/ui';
import { Welcome } from './Welcome';

export type ExampleKind = 'individual' | 'team' | 'roundRobin';

/** Makes one of the built-in examples anew. */
export const openExample = (kind: ExampleKind, language: string) =>
  invoke<Tournament[]>('sample', { kind, chinese: language.startsWith('zh') });

/** The first start and the guide through the sample event (S32). */
export function Onboarding({ t, language, tournament, tab, printing, onLanguage, onOpened, fail }: {
  t: Translate; language: Language; tournament?: Tournament; tab: string; printing: boolean;
  onLanguage: () => void; onOpened: (all: Tournament[]) => void; fail: (reason: string) => void;
}) {
  const [asking, setAsking] = useState(() => !localStorage.getItem('welcomed'));
  const [step, setStep] = useState(guideStep);
  const stored = guideStep();
  if (stored !== step) setStep(stored);
  const go = (to: number) => { setGuideStep(to); setStep(to); };
  // Only in the individual example; anywhere else it waits.
  const sample = tournament?.office?.sample && tournament.system === 'swiss' && tournament.roundsPlanned === 7 ? tournament : undefined;
  useEffect(() => {
    if (sample && step && stepDone(step, sample, { standings: tab === 'standings', printing })) go(step < STEPS_IN_GUIDE ? step + 1 : 0);
  });
  useEffect(() => {
    if (!sample || !step) return;
    const leave = (e: KeyboardEvent) => {
      // A window on top takes its own Escape.
      if (e.key === 'Escape' && !e.defaultPrevented && !document.querySelector('dialog[open], [role="dialog"]')) go(0);
    };
    window.addEventListener('keydown', leave);
    return () => window.removeEventListener('keydown', leave);
  });
  const done = (firstTime: boolean) => {
    setAsking(false);
    if (!firstTime) return;
    openExample('individual', language).then((all) => { go(1); onOpened(all); }, (reason) => fail(String(reason)));
  };
  return (
    <>
      {asking && <Welcome {...{ t, language, onLanguage }} onDone={done} />}
      {sample && step > 0 && (
        <aside className="note guide" data-step={step} aria-live="polite" style={{ display: 'flex', gap: '1em', alignItems: 'center' }}>
          <strong>{step}/{STEPS_IN_GUIDE}</strong>
          <span style={{ flex: 1 }}>{t(`gd${step}` as Key)}</span>
          <Btn variant="ghost" onClick={() => go(0)}>{t('gdSkip')}</Btn>
        </aside>
      )}
    </>
  );
}
