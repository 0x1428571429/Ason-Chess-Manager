import { useEffect, useState } from 'react';
import type { Translate } from '../lib/i18n';
import { Btn } from './ui';

/** Shown while a round is paired. The engine reports no progress, so the bar
 *  only says that it is running and for how long. A quick pairing shows
 *  nothing: the styles hold it back for a moment. */
export function Working({ t, onCancel }: { t: Translate; onCancel: () => void }) {
  const [seconds, setSeconds] = useState(0);
  useEffect(() => {
    const timer = setInterval(() => setSeconds((n) => n + 1), 1000);
    return () => clearInterval(timer);
  }, []);
  return (
    <div className="working" role="status">
      <div>
        <p>{t('pairing')}</p>
        <progress aria-label={t('pairing')} />
        <small>{t('elapsed', seconds)}</small>
        <Btn onClick={onCancel}>{t('cancel')}</Btn>
      </div>
    </div>
  );
}
