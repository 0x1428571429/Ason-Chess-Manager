import { useEffect, useRef } from 'react';
import { version } from '../../../package.json';
import { Btn } from '../../components/ui';
import type { Key, Translate } from '../../lib/i18n';
import { CHECKED } from '../../lib/rules';
import { RuleTable } from './RuleTable';

export function About({ t, onClose }: { t: Translate; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="confirm wide" aria-label={t('abAbout')} onClose={onClose} style={{ maxWidth: '90vw' }}>
      <h2>{t('abAbout')}</h2>
      <p>Ason Chess Manager · {t('abVersion', version)}</p>
      <p>{t('abLead')}</p>
      <h3>{t('abRules')}</h3>
      <div style={{ maxHeight: '60vh', overflow: 'auto' }}><RuleTable say={(key) => t(key as Key)} /></div>
      <p className="hint">{t('abChecked', CHECKED)}</p>
      <Btn onClick={onClose}>{t('abClose')}</Btn>
    </dialog>
  );
}
