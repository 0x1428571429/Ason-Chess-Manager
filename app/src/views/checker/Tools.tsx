import { useState } from 'react';
import type { Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { Btn } from '../../components/ui';
import { CheckDialog } from './Check';
import { GenerateDialog } from './Generate';

/** The "More" menu: the checker and the generator. */
export function ToolsMenu({ t, index, tournament, onData, onOpened }: {
  t: Translate; index: number; tournament?: Tournament; onData: (all: Tournament[]) => void; onOpened: (all: Tournament[]) => void;
}) {
  const [open, setOpen] = useState<'menu' | 'check' | 'generate'>();
  const close = () => setOpen(undefined);
  return (
    <>
      <span className="office-menu">
        <Btn variant="ghost" onClick={() => setOpen(open === 'menu' ? undefined : 'menu')}>{t('ckMenu')}</Btn>
        {open === 'menu' && (
          <ul role="menu" aria-label={t('ckMenu')} onKeyDown={(e) => { if (e.key === 'Escape') close(); }}>
            <li><button role="menuitem" autoFocus onClick={() => setOpen('check')}>{t('ckCheck')}</button></li>
            <li><button role="menuitem" onClick={() => setOpen('generate')}>{t('ckGenerate')}</button></li>
          </ul>
        )}
      </span>
      {open === 'check' && <CheckDialog {...{ t, index, tournament }} onClose={close} />}
      {open === 'generate' && <GenerateDialog t={t} onClose={close} onMade={(all) => { close(); onData(all); onOpened(all); }} />}
    </>
  );
}
