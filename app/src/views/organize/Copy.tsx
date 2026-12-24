import { useState } from 'react';
import type { Tournament } from '../../lib/api';
import { errorText, type Translate } from '../../lib/i18n';
import { organize } from '../../lib/organize';
import { change } from '../../lib/shelf';
import { Btn } from '../../components/ui';
import { Window } from './Window';

interface Props { t: Translate; index: number; all: Tournament[]; onOpened: (all: Tournament[]) => void; onClose: () => void }

/** Which event, what goes with it, and its name. */
export function Copy({ t, index, all, onOpened, onClose }: Props) {
  const [from, setFrom] = useState(all[index] && !all[index].trashed ? index : all.findIndex((x) => !x.trashed));
  const [typed, setTyped] = useState<string>();
  const [players, setPlayers] = useState(true);
  const [results, setResults] = useState(false);
  const [error, setError] = useState('');
  const name = typed ?? t('copyName', all[from]?.name ?? '');
  const run = () => void organize({ call: 'copy', index: from, name, players, results: players && results }).then(async (next) => {
    await change({ born: { index: next.length - 1 } });
    onOpened(next);
  }, (e) => setError(String(e)));
  return (
    <Window title={t('menuCopy')} onClose={onClose} onSubmit={run}>
      <label>{t('menuCopy')}
        <select value={from} onChange={(e) => { setFrom(Number(e.target.value)); setTyped(undefined); }}>
          {all.map((item, i) => !item.trashed && <option key={i} value={i}>{item.name}</option>)}
        </select>
      </label>
      <label>{t('name')}<input autoFocus value={name} onChange={(e) => setTyped(e.target.value)} /></label>
      <label className="check"><input type="checkbox" checked={players} onChange={(e) => setPlayers(e.target.checked)} />{t('copyPlayers')}</label>
      <label className="check"><input type="checkbox" checked={players && results} disabled={!players} onChange={(e) => setResults(e.target.checked)} />{t('copyResults')}</label>
      {error && <p className="error" role="alert">{errorText(t, error)}</p>}
      <div className="actions">
        <Btn onClick={onClose}>{t('cancel')}</Btn>
        <Btn variant="primary" onClick={run}>{t('create')}</Btn>
      </div>
    </Window>
  );
}
