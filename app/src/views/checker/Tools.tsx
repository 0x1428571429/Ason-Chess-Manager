import { useState } from 'react';
import type { Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { Btn } from '../../components/ui';
import { CheckDialog } from './Check';
import { GenerateDialog } from './Generate';
import { OpLog } from '../extras/OpLog';
import { About } from '../extras/About';
import { Share } from '../extras/Share';
import { openExample, type ExampleKind } from '../extras/Onboarding';
import { setGuideStep } from '../../lib/guide';

/** The "More" menu: the checker and the generator. */
export function ToolsMenu({ t, language, index, tournament, onData, onOpened }: {
  t: Translate; language: string; index: number; tournament?: Tournament; onData: (all: Tournament[]) => void; onOpened: (all: Tournament[]) => void;
}) {
  const [open, setOpen] = useState<'menu' | 'check' | 'generate' | 'log' | 'share' | 'about'>();
  const close = () => setOpen(undefined);
  const example = (kind: ExampleKind, guide: number) => void openExample(kind, language).then((all) => {
    close();
    if (guide) setGuideStep(guide);
    onData(all);
    onOpened(all);
  }, close);
  const item = (label: string, run: () => void) => <li><button role="menuitem" onClick={run}>{label}</button></li>;
  return (
    <>
      <span className="office-menu">
        <Btn variant="ghost" onClick={() => setOpen(open === 'menu' ? undefined : 'menu')}>{t('ckMenu')}</Btn>
        {open === 'menu' && (
          <ul role="menu" aria-label={t('ckMenu')} onKeyDown={(e) => { if (e.key === 'Escape') close(); }}>
            <li><button role="menuitem" autoFocus onClick={() => setOpen('check')}>{t('ckCheck')}</button></li>
            <li><button role="menuitem" onClick={() => setOpen('generate')}>{t('ckGenerate')}</button></li>
            {tournament && item(t('opTitle'), () => setOpen('log'))}
            {!!tournament?.rounds.length && item(t('shareRound'), () => setOpen('share'))}
            {item(`${t('smTitle')}: ${t('smIndividual')}`, () => example('individual', 0))}
            {item(`${t('smTitle')}: ${t('smTeam')}`, () => example('team', 0))}
            {item(`${t('smTitle')}: ${t('smRobin')}`, () => example('roundRobin', 0))}
            {item(t('gdRestart'), () => example('individual', 1))}
            {item(t('abAbout'), () => setOpen('about'))}
          </ul>
        )}
      </span>
      {open === 'about' && <About t={t} onClose={close} />}
      {open === 'share' && tournament && <Share {...{ t, index, tournament }} onClose={close} />}
      {open === 'log' && <OpLog {...{ t, index }} onClose={close} />}
      {open === 'check' && <CheckDialog {...{ t, index, tournament }} onClose={close} />}
      {open === 'generate' && <GenerateDialog t={t} onClose={close} onMade={(all) => { close(); onData(all); onOpened(all); }} />}
    </>
  );
}
