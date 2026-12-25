import { useState, type ReactNode } from 'react';
import type { Tournament } from '../../lib/api';
import type { Key, Translate } from '../../lib/i18n';
import { statusOf, type Status } from '../../lib/shelfState';
import { Btn } from '../../components/ui';

const STATUS: Record<Status, Key> = { preparing: 'statusPreparing', running: 'statusRunning', over: 'statusOver', archived: 'statusArchived' };
/** How many recently opened events are listed first. */
const RECENT = 3;

interface Props {
  t: Translate; all: Tournament[]; current?: number; recent: string[];
  onShow: (index: number) => void; onBin: () => void; children?: ReactNode;
}

/** The tournaments of the sidebar: recent first, by group, searched and filtered. */
export function TournamentList({ t, all, current, recent, onShow, onBin, children }: Props) {
  const [find, setFind] = useState('');
  const [status, setStatus] = useState('');
  const live = all.map((item, index) => ({ item, index })).filter(({ item }) => !item.trashed);
  const many = live.length > 5;
  const shown = live.filter(({ item }) => (!many || item.name.toLowerCase().includes(find.trim().toLowerCase()))
    && (status ? statusOf(item) === status : !item.archived));
  const archived = live.some(({ item }) => item.archived);
  const groups = [...new Set(shown.map(({ item }) => item.group ?? ''))].sort();
  const row = ({ item, index }: (typeof live)[number]) => (
    <Btn key={index} variant="ghost" className={`row${index === current ? ' current' : ''}${item.cancelled ? ' off' : ''}`} onClick={() => onShow(index)}>
      {item.test && <span className="badge">{t('ckTestTag')}</span>}
      <span className="clip">{item.name}</span>
    </Btn>
  );
  const latest = many && !find && !status ? recent.flatMap((id) => shown.filter(({ item }) => item.id === id)).slice(0, RECENT) : [];
  const binned = all.length - live.length;
  return (
    <>
      <h2>{t('tournaments')}</h2>
      {many && <input type="search" aria-label={t('findTournament')} placeholder={t('findTournament')} value={find} onChange={(e) => setFind(e.target.value)} />}
      {(many || archived) && (
        <select aria-label={t('statusFilter')} value={status} onChange={(e) => setStatus(e.target.value)}>
          <option value="">{t('filterAll')}</option>
          {(Object.keys(STATUS) as Status[]).map((key) => <option key={key} value={key}>{t(STATUS[key])}</option>)}
        </select>
      )}
      <nav>
        {latest.length > 0 && <section aria-label={t('recentTournaments')}><h3>{t('recentTournaments')}</h3>{latest.map(row)}</section>}
        {groups.map((group) => (
          <section key={group} aria-label={group || t('tournaments')}>
            {group && <h3>{group}</h3>}
            {shown.filter(({ item }) => (item.group ?? '') === group && !latest.some((l) => l.item === item)).map(row)}
          </section>
        ))}
      </nav>
      {binned > 0 && <Btn variant="ghost" className="row" onClick={onBin}>{t('recycleBin', binned)}</Btn>}
      {children}
    </>
  );
}
