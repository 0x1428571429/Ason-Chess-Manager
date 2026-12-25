import { useEffect, useState } from 'react';
import type { Tournament } from '../../lib/api';
import { errorText, type Key, type Translate } from '../../lib/i18n';
import { organize, organizeRead, type Cut, type Part, type SplitBy, type SplitPlan } from '../../lib/organize';
import { change } from '../../lib/shelf';
import { Btn } from '../../components/ui';
import { Window } from './Window';

const BASES: [SplitBy['by'], Key][] = [['rating', 'splitByRating'], ['birth', 'splitByAge'], ['group', 'splitByGroup'], ['sex', 'splitBySex'], ['level', 'splitByLevel'], ['grade', 'splitByGrade']];

interface Props { t: Translate; index: number; tournament: Tournament; onData: (all: Tournament[]) => void; onClose: () => void }

export function Split({ t, index, tournament, onData, onClose }: Props) {
  const [snake, setSnake] = useState(false);
  const [basis, setBasis] = useState<Exclude<SplitBy['by'], 'snake'>>('rating');
  const [bounds, setBounds] = useState(['2000']);
  const [years, setYears] = useState(2);
  const [groups, setGroups] = useState(2);
  const [apart, setApart] = useState(false);
  const [bands, setBands] = useState('2-3, 4-6, 7-定级');
  const [chosen, setChosen] = useState<Record<number, number>>({});
  const [keep, setKeep] = useState(true);
  const [named, setNamed] = useState<Record<string, string>>({});
  const [shown, setShown] = useState(false);
  const [answer, setAnswer] = useState<{ cut?: Cut; error?: string }>({});
  const [failed, setFailed] = useState('');

  const by: SplitBy = snake ? { by: 'snake', groups, apart }
    : basis === 'rating' ? { by: 'rating', bounds: bounds.map(Number).filter((n) => n > 0) }
      : basis === 'birth' ? { by: 'birth', years }
        : basis === 'level' ? { by: 'level', bands: bands.split(/[,，;；]/).map((b) => b.trim()).filter(Boolean) } : { by: basis };
  const plan: SplitPlan = { ...by, chosen };
  const asked = JSON.stringify(plan);
  useEffect(() => {
    let current = true;
    void organizeRead<Cut>({ call: 'splitPreview', index, plan: JSON.parse(asked) as SplitPlan }).then(
      (cut) => { if (current) setAnswer({ cut }); },
      (e) => { if (current) setAnswer({ error: String(e) }); });
    return () => { current = false; };
  }, [index, asked, tournament]);
  // Groups chosen by hand belong to one way of splitting.
  const reset = (set: () => void) => { set(); setChosen({}); setNamed({}); setFailed(''); };

  const { cut } = answer;
  const lettered = snake || basis === 'rating';
  const nameOf = (part: Part) => named[part.label]
    ?? (lettered ? t('splitName', tournament.name, part.label) : `${tournament.name} · ${part.label}`);
  const full = cut?.parts.filter((p) => p.players.length) ?? [];
  const unusable = !cut || cut.unassigned.length > 0 || full.length < 2 || full.some((p) => p.players.length < 2);
  const run = () => {
    if (unusable) return;
    void organize({ call: 'split', index, plan, names: cut.parts.map(nameOf), keep }).then(async (all) => {
      // The settings of the new events are not undo steps.
      const first = keep ? index + 1 : index;
      for (let i = 0; i < full.length; i++) await change({ born: { index: first + i } });
      onData(all);
      onClose();
    }, (e) => setFailed(String(e)));
  };
  // Those placed by hand stay listed, so that the choice can be changed.
  const waiting = cut ? [...new Set([...cut.unassigned, ...Object.keys(chosen).map(Number)])].sort((a, b) => a - b) : [];

  return (
    <Window title={t('menuSplit')} onClose={onClose} onSubmit={run}>
      <label>{t('splitMethod')}
        <select autoFocus value={snake ? 'snake' : 'bounds'} onChange={(e) => reset(() => setSnake(e.target.value === 'snake'))}>
          <option value="bounds">{t('splitByBounds')}</option>
          <option value="snake">{t('splitSnake')}</option>
        </select>
      </label>
      {snake ? (
        <>
          <label>{t('splitCount')}<input type="number" min={2} max={26} value={groups} onChange={(e) => reset(() => setGroups(Number(e.target.value)))} /></label>
          <label className="check"><input type="checkbox" checked={apart} onChange={(e) => reset(() => setApart(e.target.checked))} />{t('clubsApart')}</label>
        </>
      ) : (
        <>
          <label>{t('splitBasis')}
            <select value={basis} onChange={(e) => reset(() => setBasis(e.target.value as typeof basis))}>
              {BASES.map(([value, label]) => <option key={value} value={value}>{t(label)}</option>)}
            </select>
          </label>
          {basis === 'rating' && (
            <div className="row">
              {bounds.map((bound, i) => (
                <input key={i} type="number" className="number" min={1} max={4000} aria-label={`${t('splitBound')} ${i + 1}`} value={bound}
                  onChange={(e) => reset(() => setBounds(bounds.map((b, k) => (k === i ? e.target.value : b))))} />
              ))}
              <Btn onClick={() => reset(() => setBounds([...bounds, String(Math.max(1, Number(bounds.at(-1) || 2000) - 400))]))}>{t('splitAddBound')}</Btn>
              {bounds.length > 1 && <Btn onClick={() => reset(() => setBounds(bounds.slice(0, -1)))}>{t('remove')}</Btn>}
            </div>
          )}
          {basis === 'level' && <label>{t('splitBands')}<input value={bands} onChange={(e) => reset(() => setBands(e.target.value))} /></label>}
          {basis === 'birth' && <label>{t('splitYears')}<input type="number" min={1} max={26} value={years} onChange={(e) => reset(() => setYears(Number(e.target.value)))} /></label>}
        </>
      )}
      {cut && (
        <table className="split-preview">
          <thead><tr><th>{t('splitHeadName')}</th><th>{t('splitHeadCount')}</th><th>{t('splitAverage')}</th><th>{t('splitHighest')}</th><th>{t('splitLowest')}</th></tr></thead>
          <tbody>
            {cut.parts.map((part) => (
              <tr key={part.label}>
                <td><input aria-label={`${t('splitHeadName')} ${part.label}`} value={nameOf(part)} onChange={(e) => setNamed({ ...named, [part.label]: e.target.value })} /></td>
                <td>{part.players.length}</td><td>{part.average ?? '—'}</td><td>{part.highest ?? '—'}</td><td>{part.lowest ?? '—'}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {cut?.crowded && <p className="note" role="status">{t('splitCrowded', cut.crowded[0], cut.crowded[1])}</p>}
      {cut && waiting.length > 0 && (
        <div>
          {cut.unassigned.length > 0 && (
            <>
              <p className="error" role="alert">{t('splitUnassigned', cut.unassigned.length)} <Btn onClick={() => setShown(!shown)}>{t('splitView')}</Btn></p>
              <p className="hint">{t(basis === 'birth' && !snake ? 'splitNeedBirth' : 'splitNeedGroup', cut.unassigned.length)}</p>
            </>
          )}
          {shown && waiting.map((number) => (
            <label key={number}>{number}. {tournament.players[number - 1]?.name}
              <select value={chosen[number] ?? ''} onChange={(e) => {
                const next = { ...chosen };
                if (e.target.value === '') delete next[number];
                else next[number] = Number(e.target.value);
                setChosen(next);
              }}>
                <option value="">{t('splitUndecided')}</option>
                {cut.parts.map((part, i) => <option key={part.label} value={i}>{part.label}</option>)}
              </select>
            </label>
          ))}
        </div>
      )}
      <label className="check"><input type="checkbox" checked={keep} onChange={(e) => setKeep(e.target.checked)} />{t('splitKeep')}</label>
      {(answer.error || failed || (cut && !cut.unassigned.length && unusable)) && <p className="error" role="alert">{errorText(t, answer.error || failed || 'cannotSplit')}</p>}
      <div className="actions">
        <Btn onClick={onClose}>{t('cancel')}</Btn>
        <Btn variant="primary" disabled={unusable} onClick={run}>{t('splitRun')}</Btn>
      </div>
    </Window>
  );
}
