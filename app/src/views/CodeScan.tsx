// A personal check-in code, typed or read by a keyboard scanner (S21, 5).
import { useState } from 'react';
import { checkInCode, localNow } from '../lib/signup';
import type { ViewProps } from './Players';

export function CodeScan({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  const [code, setCode] = useState('');
  // Kept as a key, so that a change of language reaches it.
  const [said, setSaid] = useState<{ key: 'suAlready' | 'suCheckedIn'; n: string }>();
  const scan = () => {
    const found = tournament.players.find((p) => p.signup && checkInCode(p.signup) === code.trim());
    if (found?.signup?.arrivedAt) {
      setSaid({ key: 'suAlready', n: found.signup.arrivedAt.slice(11, 16) });
      return setCode('');
    }
    void run('signup', { index, action: { do: 'scan', code: code.trim(), now: localNow() } }).then((ok) => {
      if (!ok) return;
      setSaid(found && { key: 'suCheckedIn', n: found.name });
      setCode('');
    });
  };
  return (
    <form className="scan" onSubmit={(e) => { e.preventDefault(); if (code.trim()) scan(); }}>
      <input aria-label={t('suCode')} placeholder={t('suCode')} value={code} dir="ltr" autoComplete="off" onChange={(e) => setCode(e.target.value)} />
      {said && <span role="status">{t(said.key, said.n)}</span>}
    </form>
  );
}
