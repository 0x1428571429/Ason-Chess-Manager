import { useEffect, useRef, useState } from 'react';
import type { Translate } from '../../lib/i18n';
import { look } from '../../lib/shelf';
import { operationsCsv, type Operation } from '../../lib/oplog';
import { saveText } from '../../lib/office';
import { Btn } from '../../components/ui';

/** Who did what in this event, filtered by round, by whom and by kind. */
export function OpLog({ t, index, onClose }: { t: Translate; index: number; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [entries, setEntries] = useState<Operation[]>([]);
  const [filter, setFilter] = useState({ round: '', by: '', action: '' });
  const [saved, setSaved] = useState('');
  useEffect(() => {
    dialog.current?.showModal();
    void look<Operation[]>({ log: { index } }).then((found) => setEntries(found ?? []), () => setEntries([]));
  }, [index]);
  const who = (by: string) => (by === 'local' ? t('opLocal') : by);
  const shown = entries.filter((e) => (!filter.round || String(e.round) === filter.round) && (!filter.by || e.by === filter.by) && (!filter.action || e.action === filter.action));
  const pick = (key: keyof typeof filter, all: string, values: string[], say: (v: string) => string) => (
    <select aria-label={all} value={filter[key]} onChange={(e) => setFilter({ ...filter, [key]: e.target.value })}>
      <option value="">{all}</option>
      {[...new Set(values)].filter(Boolean).map((v) => <option key={v} value={v}>{say(v)}</option>)}
    </select>
  );
  const heads = (['opTime', 'opWho', 'opDevice', 'opEvent', 'opAction', 'opRound', 'opTarget', 'opBefore', 'opAfter', 'opReason'] as const).map((k) => t(k));
  return (
    <dialog ref={dialog} className="confirm wide" aria-label={t('opTitle')} onClose={onClose} style={{ maxWidth: '90vw' }}>
      <h2>{t('opTitle')}</h2>
      {pick('round', t('opAllRounds'), entries.map((e) => String(e.round || '')), (v) => v)}
      {pick('by', t('opAllWho'), entries.map((e) => e.by), who)}
      {pick('action', t('opAllActions'), entries.map((e) => e.action), (v) => v)}
      <div style={{ maxHeight: '60vh', overflow: 'auto' }}>
        <table>
          <thead><tr>{heads.filter((_, i) => i !== 3).map((h) => <th key={h}>{h}</th>)}</tr></thead>
          <tbody>
            {[...shown].reverse().map((e) => (
              <tr key={e.seq}>
                <td>{new Date(e.at).toLocaleString()}</td><td>{who(e.by)}</td><td>{e.device}</td><td>{e.action}</td><td>{e.round || ''}</td>
                <td>{e.target}</td><td>{e.before}</td><td>{e.after}</td><td>{e.reason}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {saved && <p>{saved}</p>}
      <div>
        <Btn onClick={onClose}>{t('psCancel')}</Btn>
        <Btn onClick={() => void saveText(`log-${new Date().toISOString().slice(0, 10)}`, 'csv', operationsCsv(shown, heads)).then(setSaved, () => {})}>{t('opCsv')}</Btn>
      </div>
    </dialog>
  );
}
