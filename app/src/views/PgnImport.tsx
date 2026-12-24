import { useEffect, useRef, useState } from 'react';
import { readText } from '../lib/text';
import { invoke, type Tournament } from '../lib/api';
import { pastCase } from '../lib/entry';
import type { Translate } from '../lib/i18n';
import { shownPgn, type PgnChoice, type PgnRow } from '../lib/pgn';
import { boardNumber } from '../lib/seats';
import { Ask } from '../components/Ask';
import { usePage } from '../components/Pager';
import { Btn } from '../components/ui';

/** `round`: the round the import was started from, if from one. */
export function PgnImport({ t, index, tournament, run, round, onClose }: {
  t: Translate; index: number; tournament: Tournament; round?: number;
  run: (command: string, args?: Record<string, unknown>) => Promise<unknown>; onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [text, setText] = useState<string | null>(null);
  const [lenient, setLenient] = useState(false);
  const [fillResults, setFill] = useState(false);
  const [replaceTags, setReplace] = useState(false);
  const [choices, setChoices] = useState<Record<number, PgnChoice>>({});
  const [target, setTarget] = useState(round ?? tournament.rounds.length - 1);
  const [rows, setRows] = useState<PgnRow[] | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  // Rounds whose recorded results are about to change and were not asked yet.
  const [asking, setAsking] = useState<number[]>([]);
  useEffect(() => dialog.current?.showModal(), []);

  const options = { round, lenient, fillResults, replaceTags, choices };
  const sent = JSON.stringify(options);
  useEffect(() => {
    if (text === null) return;
    let current = true;
    invoke<PgnRow[]>('pgn_preview', { index, text, options: JSON.parse(sent) as object }).then(
      (next) => { if (current) { setRows(next); setError(''); } },
      (reason) => { if (current) { setRows(null); setError(String(reason)); } },
    );
    return () => { current = false; };
  }, [index, text, sent]);

  const choose = (row: number, choice: PgnChoice) => setChoices((all) => ({ ...all, [row]: { ...all[row], ...choice } }));
  const listed = (rows ?? []).flatMap((row, i) => (row.problems.length || choices[i]?.at ? [i] : []));
  const { shown, pager } = usePage(listed);
  const count = rows?.filter((row) => row.import).length ?? 0;
  const matched = rows?.filter((row) => row.at).length ?? 0;
  const differing = rows?.filter((row) => row.problems.some((p) => p.kind === 'result')).length ?? 0;
  const unconfirmed = (rows ?? []).flatMap((row, i) => (row.problems.some((p) => p.kind === 'variant' || (lenient && p.kind === 'round')) && !choices[i]?.confirm ? [i] : []));
  const name = (n: number) => tournament.players[n - 1].name;

  const send = async () => {
    setBusy(true);
    if (await run('pgn_import', { index, text, options })) onClose();
    setBusy(false);
  };
  const submit = () => {
    const past = (rows ?? []).flatMap((row, i) => (row.import && choices[i]?.takeResult && row.at && row.at[0] < tournament.rounds.length - 1
      && tournament.rounds[row.at[0]].boards[row.at[1]].result ? [row.at[0]] : []));
    if (past.length) setAsking([...new Set(past)].sort((a, b) => a - b));
    else void send();
  };

  const radios = (i: number, key: 'useTable' | 'takeResult', off: string, on: string) => (
    <span className="pgn-choice">
      {[false, true].map((value) => (
        <label key={String(value)}>
          <input type="radio" name={`${key}-${i}`} checked={!!choices[i]?.[key] === value} onChange={() => choose(i, { [key]: value })} />
          {value ? on : off}
        </label>
      ))}
    </span>
  );
  const box = (i: number, key: 'confirm' | 'tagsOnly', label: string) => (
    <label className="pgn-choice">
      <input type="checkbox" checked={!!choices[i]?.[key]} onChange={(e) => choose(i, { [key]: e.target.checked })} />{label}
    </label>
  );
  const assign = (i: number) => (
    <label className="pgn-choice">
      {t('pgnAssign')}
      <input className="number" type="number" min={1} onChange={(e) => {
        const games = tournament.rounds[target];
        const board = games?.boards.findIndex((_, b) => boardNumber(games, b) === Number(e.target.value)) ?? -1;
        choose(i, { at: board < 0 ? undefined : [target, board] });
      }} />
    </label>
  );

  const problems = (row: PgnRow, i: number) => {
    const [r, b] = row.at ?? [0, 0];
    const table = row.table ?? 0;
    return row.problems.map((p) => {
      const said = (() => {
        switch (p.kind) {
          case 'colours': return t('pgnColours', r + 1, name(row.paired![0]), name(row.paired![1]));
          case 'result': return t('pgnResultAt', r + 1, table) + t('pgnResultDiff', shownPgn(row.result), shownPgn(p.recorded));
          case 'round': return t('pgnWrongRound', p.tagged, r + 1);
          case 'noGame': return t('pgnNoGame', undefined, row.white || '?', row.black || '?');
          case 'illegal': return t('pgnIllegal', p.number, t(p.white ? 'white' : 'black'), p.san);
          case 'broken': return t('pgnBroken');
          case 'badFen': return t('pgnBadFen');
          case 'variant': return t('pgnVariant', r + 1, table, `${row.white} – ${row.black}`);
          case 'duplicate': return t('pgnDuplicate', r + 1, boardNumber(tournament.rounds[r], b));
        }
      })();
      return (
        <li key={p.kind}>
          <span className={p.kind === 'illegal' || p.kind === 'broken' || p.kind === 'badFen' ? 'error' : undefined}>{said}</span>
          {p.kind === 'colours' && radios(i, 'useTable', t('pgnSkip'), t('pgnUseTable'))}
          {p.kind === 'result' && radios(i, 'takeResult', t('pgnKeep'), t('pgnTake'))}
          {(p.kind === 'variant' || (p.kind === 'round' && lenient)) && box(i, 'confirm', t('pgnConfirm'))}
          {p.kind === 'round' && !lenient && <em>{t('pgnStrictSkips')}</em>}
          {p.kind === 'noGame' && assign(i)}
          {(p.kind === 'illegal' || p.kind === 'broken' || p.kind === 'badFen') && box(i, 'tagsOnly', t('pgnTagsOnly'))}
        </li>
      );
    });
  };

  return (
    <dialog ref={dialog} className="confirm pgn-dialog" aria-label={t('pgnImportTitle')} onClose={onClose}>
      <h2>{t('pgnImportTitle')}{round !== undefined && ` · ${t('round', round + 1)}`}</h2>
      <div className="toolbar">
        <span className="file button button--sm button--secondary">{t('pgnFile')}<input type="file" accept=".pgn,.txt" onChange={(e) => {
          const file = e.target.files?.[0];
          e.target.value = '';
          if (file) void readText(file).then((read) => { setChoices({}); setRows(null); setText(read); });
        }} /></span>
        <label><input type="checkbox" checked={lenient} onChange={(e) => setLenient(e.target.checked)} /> {t('pgnLenient')}</label>
      </div>
      {error && <p className="error" role="alert">{error === 'badFile' ? t('badFile') : error}</p>}
      {rows && (
        <>
          <p role="status">{t('pgnSummary', matched, rows.length - matched, differing)}</p>
          {listed.some((i) => !rows[i].at) && (
            <label>{t('pgnTargetRound')} <select value={target} onChange={(e) => setTarget(Number(e.target.value))}>
              {tournament.rounds.map((_, r) => <option key={r} value={r}>{t('round', r + 1)}</option>)}
            </select></label>
          )}
          {unconfirmed.length > 1 && <Btn onClick={() => unconfirmed.forEach((i) => choose(i, { confirm: true }))}>{t('pgnConfirmAll')}</Btn>}
          <ul className="pgn-problems">
            {shown.map((i) => <li key={i}><ul>{problems(rows[i], i)}</ul></li>)}
          </ul>
          {pager}
          <label className="pgn-choice"><input type="checkbox" checked={fillResults} onChange={(e) => setFill(e.target.checked)} />{t('pgnFill')}</label>
          <label className="pgn-choice"><input type="checkbox" checked={replaceTags} onChange={(e) => setReplace(e.target.checked)} />{t('pgnReplaceTags')}</label>
        </>
      )}
      <div>
        <Btn onClick={onClose}>{t('cancel')}</Btn>
        <Btn variant="primary" disabled={!count || busy} onClick={submit}>{t('pgnImportCount', count)}</Btn>
      </div>
      {asking.length > 0 && (
        <Ask title={t('changePast', asking[0] + 1)} body={(() => {
          const which = pastCase(tournament.rounds, asking[0]);
          return t(`changePast${which}`, asking[0] + 1, which === 2 ? tournament.rounds.length + 1 : tournament.rounds.length);
        })()}
          choices={[
            { label: t('change'), run: () => { setAsking(asking.slice(1)); if (asking.length === 1) void send(); } },
            { label: t('cancel'), run: () => setAsking([]) },
          ]} />
      )}
    </dialog>
  );
}
