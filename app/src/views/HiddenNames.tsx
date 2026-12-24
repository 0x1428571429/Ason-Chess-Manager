import { useState } from 'react';
import { invoke } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { Btn } from '../components/ui';

interface Listed { name: string; hidden: boolean }

/** Who the phone app gets without a name. */
export function HiddenNames({ t, index }: { t: Translate; index: number }) {
  const [players, setPlayers] = useState<Listed[] | null>(null);
  const [failed, setFailed] = useState('');
  const show = (found: Listed[]) => { setFailed(''); setPlayers(found); };
  const load = () => invoke<Listed[]>('hidden_players', { index });
  const fail = (reason: unknown) => setFailed(String(reason));
  const tick = (place: number, name: string, hidden: boolean) =>
    void invoke<Listed[]>('set_hidden', { index, place, name, hidden }).then(show, (reason) => {
      if (reason !== 'hideNamesChanged') return fail(reason);
      void load().then((found) => { setPlayers(found); setFailed('hideNamesChanged'); }, fail);
    });
  return (
    <>
      <Btn onClick={() => { if (players) setPlayers(null); else void load().then(show, fail); }}>{t('hideNames')}</Btn>
      {players && (
        <>
          <p className="hint">{t('hideNamesHint')}</p>
          {players.map((p, place) => (
            <label className="check" key={place}>
              <input type="checkbox" checked={p.hidden} onChange={(e) => tick(place, p.name, e.target.checked)} />{p.name}
            </label>
          ))}
        </>
      )}
      {failed && <p className="error" role="alert">{failed === 'hideNamesChanged' ? t(failed) : failed}</p>}
    </>
  );
}
