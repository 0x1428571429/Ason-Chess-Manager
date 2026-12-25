import { useEffect, useState } from 'react';
import { invoke } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { saveText } from '../../lib/office';
import { Btn } from '../../components/ui';

interface Deviation { round: number; board: number; operator: string; reason: string }

/** Pairings changed by hand, said on the report page; nothing when there are none. */
export function Deviations({ t, index, rounds }: { t: Translate; index: number; rounds: number }) {
  const [found, setFound] = useState<[Deviation[], string]>([[], '']);
  const [shown, setShown] = useState(false);
  const [saved, setSaved] = useState('');
  useEffect(() => { void invoke<[Deviation[], string]>('deviations', { index }).then(setFound, () => {}); }, [index, rounds]);
  const [list, text] = found;
  if (!list?.length) return null;
  return (
    <div className="deviations">
      <p>{t('devCount', list.length)} <Btn onClick={() => setShown(!shown)}>{t('xpSee')}</Btn>
        <Btn onClick={() => void saveText('deviations', 'txt', text).then(setSaved, () => {})}>{t('devSave')}</Btn>
      </p>
      {saved && <p>{saved}</p>}
      {shown && <pre style={{ overflow: 'auto' }}>{text}</pre>}
    </div>
  );
}
