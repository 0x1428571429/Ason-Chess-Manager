import { useEffect, useState } from 'react';
import type { Tournament } from '../../lib/api';
import type { Key, Translate } from '../../lib/i18n';
import { Deviations } from '../extras/Deviations';
import { postReport, saveText, signed, type Norm, type PostReport } from '../../lib/office';
import { Btn } from '../../components/ui';
import { arbiterNorms, earned, escape, it1, it3, page } from './forms';

const MISSED: Record<string, Key> = {
  games: 'rpGames_', score: 'rpScore_', performance: 'rpPerformance_', average: 'rpAverage_', foreign: 'rpForeign_',
  ownFederation: 'rpOwn_', oneFederation: 'rpOne_', titled: 'rpTitled_', level: 'rpLevel_',
};

const reasons = (t: Translate, n: Norm) => [
  n.needed && t('rpNeeded', n.needed.points, n.needed.games, n.title),
  ...n.missed.map((m) => t(MISSED[m.item]!, m.actual, m.required)),
].filter(Boolean).join('; ');

function changeTable(t: Translate, title: string, r: PostReport) {
  const head = (['rpName', 'rpRatingBefore', 'rpGames', 'rpScore', 'rpExpected'] as const).map((k) => t(k)).concat('K', t('rpChange'), t('rpPerf'));
  const lines = r.changes.map((c) => [c.name, c.rating ?? '—', c.games, c.score, c.expected?.toFixed(2) ?? '—', c.k ?? '—', signed(c.change), c.performance ?? '—']);
  const cells = (tag: string, list: unknown[]) => `<tr>${list.map((v) => `<${tag}>${escape(v)}</${tag}>`).join('')}</tr>`;
  return page(title, `<h1>${escape(`${title} · ${t('rpChanges')}`)}</h1><table><thead>${cells('th', head)}</thead><tbody>${lines.map((l) => cells('td', l)).join('')}</tbody></table>`,
    document.documentElement.dir || 'ltr', document.documentElement.lang || 'en');
}

/** The report centre (S18, part 4). */
export function Reports({ t, index, tournament, exportFile, onSettings, onClose, onFiling, onFederation, fail }: {
  t: Translate; index: number; tournament: Tournament; exportFile: (kind: string) => void;
  onSettings: () => void; onClose: () => void; onFiling: () => void; onFederation: () => void; fail: (reason: string) => void;
}) {
  const [report, setReport] = useState<PostReport>();
  const [picked, setPicked] = useState<string[]>([]);
  const [saved, setSaved] = useState<string[]>([]);
  useEffect(() => { void postReport(index).then(setReport, (reason) => fail(String(reason))); }, [index, tournament, fail]);

  const norms = report ? earned(report).length : 0;
  const deputies = report?.deputies.length ?? 0;
  const offered = [
    { id: 'trf', label: t('rpTrf'), none: false },
    { id: 'it3', label: t('rpIt3'), none: false },
    { id: 'it1', label: t('rpIt1', norms), none: !norms },
    { id: 'ia', label: t('rpIa', deputies), none: !deputies },
    { id: 'changes', label: t('rpChanges'), none: false },
  ];
  const html = (id: string, r: PostReport) => (id === 'it3' ? it3(tournament, r) : id === 'it1' ? it1(tournament, r)
    : id === 'ia' ? arbiterNorms(tournament, r) : changeTable(t, tournament.name, r));
  const make = async (r: PostReport) => {
    const made: string[] = [];
    for (const id of picked.filter((p) => p !== 'trf')) made.push(await saveText(`${tournament.name} ${id.toUpperCase()}`, 'html', html(id, r)));
    setSaved(made);
    if (picked.includes('trf')) { onClose(); exportFile('trf16'); }
  };
  return (
    <div className="ask wide">
      <div role="dialog" aria-modal="true" aria-label={t('rpTitle')} onKeyDown={(e) => { if (e.key === 'Escape') onClose(); }}>
        <h2>{t('rpTitle')}</h2>
        <div className="row">
          <Btn onClick={onFiling}>{t('flReportButton')}</Btn>
          <Btn onClick={onFederation}>{t('fdTitle')}</Btn>
        </div>
        <Deviations {...{ t, index }} rounds={tournament.rounds.length} />
        {!report ? <p>{t('updating')}</p> : (
          <>
            {report.unrecorded > 0 && <p role="alert">{t('rpUnrecorded', report.unrecorded)}</p>}
            {report.rulesOutdated && <p role="alert">{t('rpOutdated', report.rulesVersion)}</p>}
            {report.missingIds.length > 0 && (
              <p role="alert" className="row">{t('rpMissingId', report.missingIds.filter(Boolean).join(', '))}<Btn onClick={onSettings}>{t('rpFill')}</Btn></p>
            )}
            {offered.map((o) => (
              <label key={o.id} className="row">
                <input type="checkbox" disabled={o.none} checked={picked.includes(o.id)}
                  onChange={(e) => setPicked(e.target.checked ? [...picked, o.id] : picked.filter((p) => p !== o.id))} />
                {o.label}
              </label>
            ))}
            <p className="hint">{t('rpBlank')}</p>
            {saved.map((path) => <p key={path} role="status">{t('ofSaved', path)}</p>)}
            <h3>{t('rpNorms')}</h3>
            <div className="scroll">
              <table aria-label={t('rpNorms')}>
                <thead>
                  <tr>
                    <th>{t('rpName')}</th><th>{t('rpGames')}</th><th>{t('rpScore')}</th><th>{t('rpAverage')}</th><th>{t('rpPerf')}</th>
                    {report.norms[0]?.norms.map((n) => <th key={n.title}>{n.title}</th>)}<th>{t('rpRemarks')}</th>
                  </tr>
                </thead>
                <tbody>
                  {report.norms.map((row) => (
                    <tr key={row.number}>
                      <td>{row.name}</td><td>{row.games}</td><td>{row.score}</td><td>{row.average}</td><td>{row.performance}</td>
                      {row.norms.map((n) => <td key={n.title}>{n.met ? '✓' : '✕'}</td>)}
                      <td>{row.norms.filter((n) => !n.met).map((n) => <div key={n.title}>{n.title}: {reasons(t, n)}</div>)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}
        <div className="row">
          <span className="spacer" />
          <Btn autoFocus onClick={onClose}>{t('close')}</Btn>
          <Btn variant="primary" disabled={!report || !picked.length} onClick={() => report && void make(report).catch((reason) => fail(String(reason)))}>{t('rpMake')}</Btn>
        </div>
      </div>
    </div>
  );
}
