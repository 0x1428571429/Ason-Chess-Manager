import { useState } from 'react';
import type { Translate } from '../../lib/i18n';
import { moment, WHY, type Snapshot } from '../../lib/shelf';
import { Btn } from '../../components/ui';

/** The copies kept, the latest first. ↑↓ look through them, Enter restores. */
export function Snapshots({ t, snapshots, locked, onLook, onRestore }: {
  t: Translate; snapshots: Snapshot[]; locked: boolean; onLook: (copy: Snapshot) => void; onRestore: (copy: Snapshot) => void;
}) {
  const [at, setAt] = useState<string>();
  // They come the latest first.
  const rows = snapshots;
  const look = (copy: Snapshot) => { setAt(copy.id); onLook(copy); };
  if (!rows.length) return <p className="hint">{t('noHistory')}</p>;
  return (
    <ol className="steps shelf-steps" aria-label={t('snapshotsTab')}>
      {rows.map((copy, i) => (
        <li key={copy.id} tabIndex={0} aria-current={copy.id === at || undefined}
          onClick={() => look(copy)}
          onKeyDown={(e) => {
            const move = e.key === 'ArrowDown' ? 1 : e.key === 'ArrowUp' ? -1 : 0;
            if (move && rows[i + move]) {
              e.preventDefault();
              look(rows[i + move]!);
              (e.currentTarget.parentElement!.children[i + move] as HTMLElement).focus();
            } else if (e.key === 'Enter' && !locked) { e.preventDefault(); onRestore(copy); }
          }}>
          <span>{moment(copy.at)} · {t(WHY[copy.why], copy.round)} · {t('snapshotSummary', copy.players, copy.entered, copy.boards)}</span>
          <Btn disabled={locked} onClick={() => onRestore(copy)}>{t('restore')}</Btn>
        </li>
      ))}
    </ol>
  );
}
