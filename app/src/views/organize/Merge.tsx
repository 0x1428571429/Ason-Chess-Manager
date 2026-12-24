import { useEffect, useState } from 'react';
import type { Tournament } from '../../lib/api';
import { errorText, type Translate } from '../../lib/i18n';
import { organize, organizeRead, type Merging } from '../../lib/organize';
import { change } from '../../lib/shelf';
import { Btn } from '../../components/ui';
import { Window } from './Window';

interface Props { t: Translate; all: Tournament[]; onOpened: (all: Tournament[]) => void; onClose: () => void }

export function Merge({ t, all, onOpened, onClose }: Props) {
  const [indexes, setIndexes] = useState<number[]>([]);
  const [name, setName] = useState('');
  const [found, setFound] = useState<Merging>();
  const [picks, setPicks] = useState<Record<number, number>>({});
  const [error, setError] = useState('');
  const asked = indexes.join();
  useEffect(() => {
    let current = true;
    setFound(undefined);
    setPicks({});
    if (asked.includes(',')) {
      void organizeRead<Merging>({ call: 'mergePreview', indexes: asked.split(',').map(Number) })
        .then((made) => { if (current) setFound(made); }, (e) => { if (current) setError(String(e)); });
    }
    return () => { current = false; };
  }, [asked]);
  const ready = !!found && !!name.trim();
  const run = () => {
    if (!ready) return;
    // The first entry of a duplicate stands unless another is chosen.
    void organize({ call: 'merge', indexes, name, picks: found.duplicates.map((_, i) => picks[i] ?? 0) }).then(async (next) => {
      await change({ born: { index: next.length - 1 } });
      onOpened(next);
    }, (e) => setError(String(e)));
  };
  return (
    <Window title={t('menuMerge')} onClose={onClose} onSubmit={run}>
      <fieldset>
        {all.map((item, i) => !item.trashed && (
          <label key={i} className="check">
            <input type="checkbox" checked={indexes.includes(i)} onChange={(e) => setIndexes(e.target.checked ? [...indexes, i] : indexes.filter((k) => k !== i))} />
            {item.name} · {t('playerCount', item.players.length)}
          </label>
        ))}
      </fieldset>
      <label>{t('name')}<input value={name} onChange={(e) => setName(e.target.value)} /></label>
      <p className="hint">{t('mergeNote')}</p>
      {found && <p role="status">{t('mergeCount', found.players)}</p>}
      {!!found?.duplicates.length && <p className="note">{t('mergeDuplicates', found.duplicates.length)}</p>}
      {found?.duplicates.map((cluster, i) => (
        <fieldset key={i} className="duplicate">
          {cluster.map((one, k) => (
            <label key={k} className="check">
              <input type="radio" name={`duplicate-${i}`} checked={(picks[i] ?? 0) === k} onChange={() => setPicks({ ...picks, [i]: k })} />
              {[one.player.name, one.player.rating, one.player.fideId, one.player.birth, one.player.club, one.eventName].filter(Boolean).join(' · ')}
            </label>
          ))}
        </fieldset>
      ))}
      {error && <p className="error" role="alert">{errorText(t, error)}</p>}
      <div className="actions">
        <Btn onClick={onClose}>{t('cancel')}</Btn>
        <Btn variant="primary" disabled={!ready} onClick={run}>{t('mergeRun')}</Btn>
      </div>
    </Window>
  );
}
