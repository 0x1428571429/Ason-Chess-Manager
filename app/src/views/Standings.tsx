import { useEffect, useState } from 'react';
import { invoke, points, type Detail, type Standing, type TieBreak, type Tournament } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { label, nameKey, params, column } from '../lib/ties';
import { CrossTable } from './CrossTable';
import { GroupTables } from './Knockout';
import { MatchPoints } from './DoubleSwiss';
import { useCategoryView } from '../lib/categories';
import { PrizeList } from './PrizeList';
import { Statistics } from './Statistics';
import type { Language } from '../lib/i18n';
import type { List } from '../lib/print';
import { usePage } from '../components/Pager';
import type { ViewProps } from './Players';
import { Btn } from '../components/ui';

/** What each round put into one tie-break value. */
function Explain({ t, tournament, index, number, tie, rounds, onClose }: {
  t: Translate; tournament: Tournament; index: number; number: number; tie: number; rounds: number; onClose: () => void;
}) {
  const [details, setDetails] = useState<Detail[]>();
  const spec = tournament.tieBreakList[tie];
  useEffect(() => { void invoke<Detail[]>('explain', { index, number, tie, rounds }).then(setDetails); }, [index, number, tie, rounds, tournament]);
  useEffect(() => {
    const back = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose(); };
    window.addEventListener('keydown', back);
    return () => window.removeEventListener('keydown', back);
  }, [onClose]);
  return (
    <div className="ask">
      <div role="dialog" aria-modal="true" aria-label={label(spec)}>
        <h2>{tournament.players[number - 1].name} · {label(spec)}</h2>
        <p className="hint">{t(nameKey(spec.code))} {params(spec, t)}</p>
        {details?.length ? (
          <table>
            <thead><tr><th>{t('roundColumn')}</th><th>{t('opponent')}</th><th>{t('countedScore')}</th><th>{t('contribution')}</th><th /></tr></thead>
            <tbody>
              {details.map((d) => (
                <tr key={d.round} className={d.cut ? 'cut' : undefined}>
                  <td>{d.round}</td>
                  <td>{d.opponent === null ? '—' : tournament.players[d.opponent - 1].name}</td>
                  <td>{points(d.base)}</td>
                  <td>{points(d.value)}</td>
                  <td>{[d.cut && t('cutValue'), d.rule && t('article', d.rule)].filter(Boolean).join(' · ')}</td>
                </tr>
              ))}
            </tbody>
          </table>
        ) : <p>{details ? t('noBreakdown') : t('updating')}</p>}
        <div className="row"><span className="spacer" /><Btn onClick={onClose}>{t('back')}</Btn></div>
      </div>
    </div>
  );
}

/** What the ranking tab shows. */
export type RankingView = 'ranking' | 'cross' | 'statistics' | 'prizes';

export function Standings({ t, index, tournament, run, exportFile, onPrint, onCsv, language, onSettings, onGame, view, onView, onCard, fail }: ViewProps & { view: RankingView; onView: (view: RankingView) => void; onCard: () => void; onGame: (round: number, board: number) => void; onPrint: (list: List, round?: number, group?: string) => void; onCsv: () => void; language: Language; onSettings: () => void }) {
  const finished = tournament.rounds.filter((r) => r.boards.every((b) => b.result !== null)).length;
  const entered = tournament.rounds.at(-1)?.boards.filter((b) => b.result !== null).length ?? 0;
  const provisional = tournament.rounds.length > finished && entered > 0;
  const [picked, setPicked] = useState<number>();
  // By default the last finished round; none yet shows the starting ranking.
  const after = picked !== undefined && picked <= tournament.rounds.length ? picked : finished || tournament.rounds.length;
  const [earlier, setEarlier] = useState<{ after: number; rows: Standing[] }>();
  useEffect(() => {
    if (after >= tournament.rounds.length) return;
    let current = true;
    void invoke<Standing[]>('standings_after', { index, rounds: after }).then((rows) => { if (current) setEarlier({ after, rows }); });
    return () => { current = false; };
  }, [after, index, tournament]);
  const waiting = after < tournament.rounds.length && earlier?.after !== after;
  const everyone = after >= tournament.rounds.length || waiting ? tournament.standings : earlier!.rows;

  const categories = tournament.categories?.list ?? [];
  const [chosen, setChosen] = useState(0);
  const chosenAt = categories.findIndex((c) => c.id === chosen);
  const byCategory = useCategoryView(index, after, tournament);
  const members = chosenAt < 0 ? undefined : byCategory?.members[chosenAt];
  // One category: its own places, in the order of the whole ranking.
  const places = new Map(members?.map((m) => [m.number, m.rank]));
  const rows = chosenAt < 0 ? everyone : everyone.filter((row) => places.has(row.number));

  const { shown, pager } = usePage(rows);
  const [explained, setExplained] = useState<{ number: number; tie: number }>();
  const adjourned = tournament.rounds.reduce((sum, r) => sum + r.boards.filter((b) => b.result === 'adjourned').length, 0);
  const toggle = (
    <>
      <Btn selected={view === 'ranking'} onClick={() => onView('ranking')}>{t('standings')}</Btn>
      <Btn selected={view === 'cross'} onClick={() => onView('cross')}>{t('crossTable')}</Btn>
      <Btn disabled={!tournament.players.length} onClick={onCard}>{t('listPlayerCards')}</Btn>
      <Btn selected={view === 'statistics'} onClick={() => onView('statistics')}>{t('listStatistics')}</Btn>
      <Btn selected={view === 'prizes'} onClick={() => onView('prizes')}>{t('prizeTab')}</Btn>
    </>
  );
  const rounds = finished + Number(provisional) > 0 ? (
    <select name="after" aria-label={t('standingsAfter')} value={after} onChange={(e) => setPicked(Number(e.target.value))}>
      {Array.from({ length: finished }, (_, i) => <option key={i + 1} value={i + 1}>{t('afterRound', i + 1)}</option>)}
      {provisional && (
        <option value={tournament.rounds.length}>{t('roundInProgress', tournament.rounds.length, entered, tournament.rounds.at(-1)!.boards.length)}</option>
      )}
    </select>
  ) : <span className="hint">{t('noFinishedRound')}</span>;
  if (view === 'statistics') return <section><Statistics {...{ t, index, tournament, toggle }} onPrint={() => onPrint('statistics', tournament.rounds.length)} /></section>;
  if (view === 'prizes') return <section><PrizeList {...{ t, index, tournament, language, after, rounds, toggle, onPrint, onSettings, fail }} /></section>;
  if (view === 'cross') return <section><CrossTable {...{ t, tournament, language, toggle, rounds, after, onGame }} ranking={rows} onPrint={() => onPrint('crossTable', after)} /></section>;

  const tied = rows === tournament.standings && !waiting ? rows.filter((r) => r.tied) : [];
  const groups = new Set(tied.map((r) => [r.points, ...r.values].join('/'))).size;
  const toDraw = !tournament.ranking.sharedPlaces && finished > 0 && groups > 0;
  const full = (spec: TieBreak) => [t(nameKey(spec.code)), params(spec, t)].filter(Boolean).join(' · ');
  const draw = () => void run('draw_lots', { index, at: Date.now(), seed: crypto.getRandomValues(new Uint32Array(1))[0] });
  return (
    <section>
      <div className="toolbar">
        {toggle}
        {rounds}
        {!!categories.length && (
          <label>{t('category')}
            <select aria-label={t('category')} value={chosenAt < 0 ? 0 : chosen} onChange={(e) => setChosen(Number(e.target.value))}>
              <option value={0}>{t('everyone')}</option>
              {categories.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
            </select>
          </label>
        )}
        {provisional && after === tournament.rounds.length && <span className="mark">{t('provisional')}</span>}
        {waiting && <span className="mark">{t('updating')}</span>}
        <span className="spacer" />
        {tournament.lots && <Btn onClick={() => void run('undo_lots', { index })}>{t('undoLots')}</Btn>}
        <Btn variant="primary" onClick={() => exportFile('page')}>{t('publishPage')}</Btn>
        <Btn onClick={onCsv}>{t('exportCsv')}</Btn>
        <Btn onClick={() => onPrint('standings', after, chosenAt < 0 ? undefined : `category:${chosen}`)}>{t('print')}</Btn>
      </div>
      {toDraw && (
        <div className="toolbar banner" role="status">
          <span>{t('lotsNeeded', groups)}</span>
          <Btn variant="primary" onClick={draw}>{t('drawLots')}</Btn>
        </div>
      )}
      {adjourned > 0 && <p className="hint">{t('adjournedNote', adjourned)}</p>}
      {tournament.droppedTieBreaks.length > 0 && <p className="hint">{t('droppedNote', tournament.droppedTieBreaks.map(label).join(', '))}</p>}
      <MatchPoints t={t} tournament={tournament} />
      <GroupTables {...{ t, index, tournament, run }} />
      <table>
        <thead>
          <tr>
            <th>{t('rank')}</th>{chosenAt >= 0 && <th>{t('colOverall')}</th>}<th>#</th><th>{t('title')}</th><th>{t('name')}</th><th>{t('federation')}</th><th>{t('rating')}</th><th>{t('points')}</th>
            {tournament.tieBreakList.map((spec, i) => { const head = column(spec, t, language, full(spec)); return <th key={i} title={head.title}>{head.text}</th>; })}
            {tournament.droppedTieBreaks.map((spec, i) => <th key={`x${i}`} className="dropped" title={t('unratedDrop')}>{label(spec)}</th>)}
          </tr>
        </thead>
        <tbody>
          {shown.map((row) => {
            const player = tournament.players[row.number - 1];
            return (
              <tr key={row.number} data-player={row.number}>
                <td>{chosenAt < 0 ? row.rank : places.get(row.number)}{toDraw && row.tied && <span className="mark">?</span>}</td>
                {chosenAt >= 0 && <td>{row.rank}</td>}<td>{row.number}</td>
                <td>{player.title}</td>
                <td>{player.name}{player.withdrawnFromRound !== undefined && <span className="mark">{t('outMark')}</span>}</td>
                <td>{player.federation}</td>
                <td>{player.rating ?? '—'}</td>
                <td><b>{points(row.points)}</b></td>
                {row.values.map((value, i) => (
                  <td key={i}><button type="button" className="value" onClick={() => setExplained({ number: row.number, tie: i })}>{points(value)}</button></td>
                ))}
                {tournament.droppedTieBreaks.map((_, i) => <td key={`x${i}`} className="dropped">—</td>)}
              </tr>
            );
          })}
        </tbody>
      </table>
      {pager}
      {explained && <Explain t={t} tournament={tournament} index={index} rounds={after} {...explained} onClose={() => setExplained(undefined)} />}
    </section>
  );
}
