import { useEffect, useEffectEvent, useState } from 'react';
import { points } from '../lib/api';
import { CrossTable } from './CrossTable';
import { usePage } from '../components/Pager';
import type { ViewProps } from './Players';
import { Btn } from '../components/ui';

export function Standings({ t, tournament, exportFile, onPrinted, printNow, onPrintNow }: ViewProps & { onPrinted: () => void; printNow: boolean; onPrintNow: () => void }) {
  const { shown, pager, print } = usePage(tournament.standings);
  const [crossed, setCrossed] = useState(false);
  const adjourned = tournament.rounds.reduce((sum, r) => sum + r.boards.filter((b) => b.result === 'adjourned').length, 0);
  const printRanking = () => { onPrinted(); print(); };
  // Asked for from the pairing question: print as soon as the table is there.
  const start = useEffectEvent(() => { onPrintNow(); printRanking(); });
  useEffect(() => { if (printNow) start(); }, [printNow]);
  const toggle = <Btn selected={crossed} onClick={() => setCrossed(!crossed)}>{t('crossTable')}</Btn>;
  if (crossed) return <section><CrossTable t={t} tournament={tournament} toggle={toggle} /></section>;
  return (
    <section>
      <h2 className="print-only">{tournament.name} · {t('standings')} · {t('round', tournament.rounds.length)}</h2>
      <div className="toolbar">
        {toggle}
        <span className="spacer" />
        <Btn variant="primary" onClick={() => exportFile('page')}>{t('publishPage')}</Btn>
        <Btn onClick={() => exportFile('standings')}>{t('exportCsv')}</Btn>
        <Btn onClick={printRanking}>{t('print')}</Btn>
      </div>
      {adjourned > 0 && <p className="hint">{t('adjournedNote', adjourned)}</p>}
      <table>
        <thead>
          <tr>
            <th>{t('rank')}</th><th>#</th><th>{t('name')}</th><th>{t('rating')}</th><th>{t('points')}</th>
            {tournament.tieBreakList.map((key) => <th key={key}>{t(key)}</th>)}
          </tr>
        </thead>
        <tbody>
          {shown.map((row) => (
            <tr key={row.number}>
              <td>{row.rank}</td><td>{row.number}</td>
              <td>{tournament.players[row.number - 1].name}{tournament.players[row.number - 1].withdrawnFromRound !== undefined && <span className="mark">{t('outMark')}</span>}</td>
              <td>{tournament.players[row.number - 1].rating ?? '—'}</td>
              <td><b>{points(row.points)}</b></td>
              {row.values.map((value, i) => <td key={i}>{points(value)}</td>)}
            </tr>
          ))}
        </tbody>
      </table>
      {pager}
    </section>
  );
}
