import { useEffect, useState } from 'react';
import { invoke } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { Btn } from '../components/ui';

/** Takes the event down on a computer that cannot upload; one that can has `Online`. `made` changes when the event is handed out. */
export function Withdraw({ t, index, made }: { t: Translate; index: number; made: string }) {
  const [down, setDown] = useState<boolean | null>(null);
  const [asking, setAsking] = useState(false);
  const [failed, setFailed] = useState('');
  useEffect(() => {
    let current = true;
    setDown(null);
    setAsking(false);
    setFailed('');
    void invoke<boolean | null>('withdrawn', { index }).then((found) => { if (current) setDown(found); }, () => {});
    return () => { current = false; };
  }, [index, made]);
  const set = (next: boolean) => {
    setAsking(false);
    void invoke<boolean | null>('set_withdrawn', { index, down: next }).then(
      (found) => { setFailed(''); setDown(found); },
      (reason) => setFailed(String(reason)),
    );
  };
  if (down === null) return null;
  return (
    <>
      {down && <><p className="hint" role="status">{t('lanWithdrawn')}</p><Btn onClick={() => set(false)}>{t('lanRestore')}</Btn></>}
      {!down && !asking && <Btn onClick={() => setAsking(true)}>{t('lanWithdraw')}</Btn>}
      {!down && asking && (
        <>
          <p className="hint">{t('lanWithdrawConfirm')}</p>
          <Btn onClick={() => set(true)}>{t('lanWithdraw')}</Btn>
          <Btn onClick={() => setAsking(false)}>{t('back')}</Btn>
        </>
      )}
      {failed && <p className="error" role="alert">{failed}</p>}
    </>
  );
}
