import { useEffect, useMemo, useRef, useState } from 'react';
import type { Tournament } from '../lib/api';
import { invoke } from '../lib/api';
import type { Key, Language, Translate } from '../lib/i18n';
import {
  catalog, CARDS, columnName, columnsFor, keepColumns, keepLayout, keepOptions, keepPack, layoutFor, LIST_NAMES, make,
  OF_A_RANKING, OF_A_ROUND, options, packFor, PACKS, presetColumns, printPages, save,
  type Catalog, type Item, type Layout, type List, type Made, type Output, type Pack,
} from '../lib/print';
import { Btn } from '../components/ui';

/** What the window was opened for: one list of some, or a whole set. */
export interface Ask { lists: readonly List[]; list: List; round?: number; pack?: Pack }

const OUTPUTS: { value: Output; key: Key }[] = [
  { value: 'printer', key: 'outputPrinter' }, { value: 'pdf', key: 'outputPdf' }, { value: 'html', key: 'outputHtml' },
  { value: 'xlsx', key: 'outputExcel' }, { value: 'text', key: 'outputText' }, { value: 'csv', key: 'outputCsv' },
];
const PRESETS = [['sm', 'columnsSm'], ['compact', 'columnsCompact'], ['full', 'columnsFull']] as const;

/** Every player category the event has, as the core names groups. */
export function groups(tournament: Tournament): string[] {
  const of = (prefix: string, values: (string | undefined)[]) => [...new Set(values.filter(Boolean))].sort().map((v) => `${prefix}:${v}`);
  const year = Number(tournament.info.startDate?.slice(0, 4)) || new Date().getFullYear();
  const ages = tournament.players.map((p) => {
    const born = Number(p.birth?.slice(0, 4));
    if (!born) return undefined;
    const age = year - born;
    return age >= 65 ? 'S65' : age >= 50 ? 'S50' : age < 20 ? `U${Math.max(8, age % 2 ? age + 1 : age + 2)}` : undefined;
  });
  return [
    ...of('sex', tournament.players.map((p) => p.sex)), ...of('age', ages),
    ...of('federation', tournament.players.map((p) => p.federation)), ...of('club', tournament.players.map((p) => p.club)),
  ];
}

/** The columns of one list: which, and in which order. */
function Columns({ t, list, known, onChange }: { t: Translate; list: List; known: Catalog; onChange: () => void }) {
  const entry = known.lists.find((l) => l.list === list)!;
  const kept = columnsFor(list).filter((c) => entry.all.includes(c));
  const chosen = kept.length ? kept : entry.usual;
  const [order, setOrder] = useState(() => [...chosen, ...entry.all.filter((c) => !chosen.includes(c))]);
  const [on, setOn] = useState(() => new Set(chosen));
  const [dragged, setDragged] = useState<string>();
  const keep = (nextOrder: string[], nextOn: Set<string>) => {
    setOrder(nextOrder);
    setOn(nextOn);
    keepColumns(list, nextOrder.filter((c) => nextOn.has(c)));
    onChange();
  };
  const move = (column: string, to: number) => {
    if (to < 0 || to >= order.length) return;
    const next = order.filter((c) => c !== column);
    next.splice(to, 0, column);
    keep(next, on);
  };
  const preset = (name: 'sm' | 'compact' | 'full') => {
    const next = presetColumns(name, entry.all, entry.usual);
    keep([...next, ...entry.all.filter((c) => !next.includes(c))], new Set(next));
  };
  const missing = ['startingList', 'standings', 'crossTable'].includes(list) ? known.missing : [];
  return (
    <fieldset className="columns-pick">
      <legend>{t('columns')}</legend>
      <div className="row">{PRESETS.map(([name, key]) => <Btn key={name} onClick={() => preset(name)}>{t(key)}</Btn>)}</div>
      <ul>
        {order.map((column, i) => (
          <li key={column} data-column={column} draggable onDragStart={() => setDragged(column)} onDragOver={(e) => e.preventDefault()}
            onDrop={() => { if (dragged) move(dragged, i); setDragged(undefined); }}>
            <label>
              <input type="checkbox" checked={on.has(column)} onChange={() => {
                const next = new Set(on);
                if (!next.delete(column)) next.add(column);
                if (next.size) keep(order, next);
              }} />
              {columnName(t, column)}
            </label>
            <Btn variant="ghost" label={`${t('moveUp')} ${columnName(t, column)}`} onClick={() => move(column, i - 1)}>↑</Btn>
            <Btn variant="ghost" label={`${t('moveDown')} ${columnName(t, column)}`} onClick={() => move(column, i + 1)}>↓</Btn>
          </li>
        ))}
        {missing.map((column) => (
          <li key={column} className="off">
            <label><input type="checkbox" disabled />{columnName(t, column)}</label>
            <span className="hint">{t('columnNotKept')}</span>
          </li>
        ))}
      </ul>
    </fieldset>
  );
}

/** One page of the preview, fitted into its frame. */
export function Preview({ t, made, page, onPage }: { t: Translate; made?: Made; page: number; onPage: (page: number) => void }) {
  const html = useMemo(() => {
    if (!made) return '';
    const widths = [...made.text.matchAll(/<section[^>]*?width:([\d.]+)mm/g)];
    const zoom = Math.min(1, 440 / ((Number(widths.at(-1)?.[1]) || 210) * 96 / 25.4));
    return made.text.replace('</head>', `<style>body{background:#fff}.page{zoom:${zoom.toFixed(3)}}.page:not(:last-of-type){display:none}</style></head>`);
  }, [made]);
  const pages = made?.pages ?? 1;
  return (
    <div className="preview">
      <iframe title={t('preview')} sandbox="allow-same-origin" srcDoc={html} />
      <div className="row">
        <Btn variant="ghost" label={t('previousPage')} disabled={page <= 1} onClick={() => onPage(page - 1)}>‹</Btn>
        <output>{t('footerPage', Math.min(page, pages), pages)}</output>
        <Btn variant="ghost" label={t('nextPage')} disabled={page >= pages} onClick={() => onPage(page + 1)}>›</Btn>
      </div>
    </div>
  );
}

export function PrintCenter({ t, language, index, tournament, ask, onClose, onOutput }: {
  t: Translate; language: Language; index: number; tournament: Tournament; ask: Ask; onClose: () => void;
  /** A list went to paper or into a file. */
  onOutput: (lists: List[]) => void;
}) {
  const [list, setList] = useState(ask.list);
  const [packed, setPacked] = useState(() => (ask.pack ? packFor(ask.pack) : []));
  const rounds = tournament.rounds.length;
  const [round, setRound] = useState(ask.round ?? rounds);
  const [group, setGroup] = useState('');
  const [layout, setLayout] = useState(() => layoutFor(ask.list));
  const [output, setOutput] = useState<Output>(() => options().output);
  const [gbk, setGbk] = useState(() => options().gbk);
  const [comments, setComments] = useState(() => options().comments);
  const [copies, setCopies] = useState(1);
  const [choosing, setChoosing] = useState(false);
  const [changed, setChanged] = useState(0);
  const [known, setKnown] = useState<Catalog>();
  const [printer, setPrinter] = useState(true);
  const [made, setMade] = useState<Made>();
  const [page, setPage] = useState(1);
  const [working, setWorking] = useState(false);
  const [saved, setSaved] = useState('');
  const [error, setError] = useState('');
  const run = useRef(0);
  const dialog = useRef<HTMLDivElement>(null);

  useEffect(() => {
    void catalog(index).then(setKnown, (e) => setError(String(e)));
    void invoke<boolean>('has_printer').then((found) => {
      setPrinter(found);
      if (!found) setOutput((current) => (current === 'printer' ? 'pdf' : current));
    });
    dialog.current?.querySelector<HTMLElement>('select, input')?.focus();
  }, [index]);

  const ofRound = !ask.pack && (OF_A_ROUND.includes(list) || OF_A_RANKING.includes(list));
  const grouped = !ask.pack && !OF_A_ROUND.includes(list) && !['statistics', 'clubStandings', 'crossTable'].includes(list);
  const lists = ask.pack ? PACKS[ask.pack].offered.filter((l) => packed.includes(l)) : [list];
  // With a whole set each list keeps its own paper.
  const items = (): Item[] => lists.map((l) => ({
    list: l, round, group: grouped ? group : '',
    layout: ask.pack ? { ...layoutFor(l), header: layout.header, footer: layout.footer } : layout,
  }));
  const key = JSON.stringify([lists, round, group, layout, changed, language, tournament.rounds, tournament.players.length]);

  useEffect(() => {
    let current = true;
    if (!lists.length) { setMade(undefined); return; }
    void make(index, tournament, t, language, items(), 'html', { maxPages: page }).then(
      (next) => { if (current) { setMade(next); if (page > next.pages) setPage(Math.max(1, next.pages)); } },
      (e) => { if (current) setError(String(e)); },
    );
    return () => { current = false; };
  // `key` stands for everything the pages are made of.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, page, index]);

  const change = (next: Partial<Layout>) => {
    setLayout({ ...layout, ...next });
    if (!ask.pack) keepLayout(list, next);
  };
  const pick = (next: List) => {
    setList(next);
    setLayout(layoutFor(next));
    setPage(1);
    setChoosing(false);
  };

  const go = async () => {
    const mine = ++run.current;
    setError('');
    setSaved('');
    const slow = setTimeout(() => setWorking(true), 1000);
    try {
      const paper = output === 'printer' || output === 'pdf';
      const format = paper ? 'html' : output as 'html' | 'text' | 'csv' | 'xlsx';
      const result = await make(index, tournament, t, language, items(), format, { copies: output === 'printer' ? copies : 1, comments });
      if (mine !== run.current) return;
      keepOptions({ output, gbk, comments });
      if (paper) {
        printPages(result.text);
        onOutput(lists);
        onClose();
        return;
      }
      const name = `${tournament.name}-${ask.pack ? t('printSet') : t(LIST_NAMES[list])}`;
      setSaved(await save(name, result, gbk));
      onOutput(lists);
    } catch (e) {
      setError(String(e));
    } finally {
      clearTimeout(slow);
      setWorking(false);
    }
  };

  const groupName = (value: string) => {
    const [kind, name] = value.split(':');
    const label = kind === 'sex' ? t('sex') : kind === 'age' ? t('colAgeGroup') : kind === 'federation' ? t('federation') : t('club');
    return `${label}: ${name}`;
  };
  const empty = made?.empty;

  return (
    <div className="ask">
      <div ref={dialog} className="print-center" role="dialog" aria-modal="true" aria-label={t('printExport')}
        onKeyDown={(e) => { if (e.key === 'Escape') onClose(); }}>
        <h2>{t('printExport')}</h2>
        <div className="print-body">
          <form onSubmit={(e) => { e.preventDefault(); void go(); }}>
            {ask.pack ? (
              <fieldset>
                <legend>{t('printSet')}</legend>
                {PACKS[ask.pack].offered.map((l) => (
                  <label key={l}>
                    <input type="checkbox" checked={packed.includes(l)} onChange={() => {
                      const next = packed.includes(l) ? packed.filter((x) => x !== l) : [...packed, l];
                      setPacked(next);
                      keepPack(ask.pack!, next);
                      setPage(1);
                    }} />
                    {t(LIST_NAMES[l])}
                  </label>
                ))}
              </fieldset>
            ) : (
              <label>{t('listName')}
                <select aria-label={t('listName')} value={list} onChange={(e) => pick(e.target.value as List)}>
                  {ask.lists.map((l) => <option key={l} value={l}>{t(LIST_NAMES[l])}</option>)}
                </select>
              </label>
            )}
            {(ofRound || ask.pack) && rounds > 0 && (
              <label>{t('roundColumn')}
                <select aria-label={t('roundColumn')} value={round} onChange={(e) => { setRound(Number(e.target.value)); setPage(1); }}>
                  {tournament.rounds.map((_, i) => <option key={i} value={i + 1}>{t('round', i + 1)}</option>)}
                </select>
              </label>
            )}
            {grouped && (
              <label>{t('category')}
                <select aria-label={t('category')} value={group} onChange={(e) => { setGroup(e.target.value); setPage(1); }}>
                  <option value="">{t('everyone')}</option>
                  {groups(tournament).map((g) => <option key={g} value={g}>{groupName(g)}</option>)}
                </select>
              </label>
            )}
            <fieldset>
              <legend>{t('outputTo')}</legend>
              {OUTPUTS.map(({ value, key: name }) => (
                <label key={value}>
                  <input type="radio" name="output" value={value} checked={output === value} disabled={value === 'printer' && !printer}
                    onChange={() => setOutput(value)} />
                  {t(name)}
                </label>
              ))}
            </fieldset>
            {!printer && <p className="error" role="status">{t('noPrinter')}</p>}
            {output === 'pdf' && <p className="hint">{t('pdfHint')}</p>}
            {output === 'text' && <label><input type="checkbox" checked={gbk} onChange={(e) => setGbk(e.target.checked)} />{t('textGbk')}</label>}
            {output === 'csv' && <label><input type="checkbox" checked={comments} onChange={(e) => setComments(e.target.checked)} />{t('csvComments')}</label>}
            {!ask.pack && (
              <>
                <label>{t('paper')}
                  <select aria-label={t('paper')} value={layout.paper} onChange={(e) => change({ paper: e.target.value as Layout['paper'] })}>
                    <option value="">{t('paperUsual')}</option>
                    {['A4', 'A5', 'A3', 'Letter'].map((p) => <option key={p} value={p}>{p}</option>)}
                  </select>
                </label>
                <label>{t('fontSize')}
                  <select aria-label={t('fontSize')} value={layout.size} onChange={(e) => change({ size: Number(e.target.value) })}>
                    {[8, 9, 10, 11, 12, 14].map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </label>
                {!CARDS.includes(list) && <Btn onClick={() => setChoosing(!choosing)}>{t('chooseColumns')}</Btn>}
                {choosing && known && <Columns key={list} t={t} list={list} known={known} onChange={() => setChanged((n) => n + 1)} />}
              </>
            )}
            <label><input type="checkbox" checked={layout.header} onChange={(e) => change({ header: e.target.checked })} />{t('pageHeader')}</label>
            <label><input type="checkbox" checked={layout.footer} onChange={(e) => change({ footer: e.target.checked })} />{t('pageFooter')}</label>
            <label>{t('copies')}
              <input type="number" min={1} max={99} value={copies} disabled={output !== 'printer'}
                onChange={(e) => setCopies(Math.max(1, Math.min(99, Number(e.target.value) || 1)))} />
            </label>
            {empty && <p className="hint" role="status">{t(empty === 'players' ? 'noPlayersYet' : 'noPairingsYet', round || 1)}</p>}
            {error && <p className="error" role="alert">{error}</p>}
            {saved && <p className="hint" role="status">{t('saved')} {saved}</p>}
            {working && (
              <p className="row" role="status">
                <span className="spinner" aria-hidden />{t('generating')}
                <Btn onClick={() => { run.current++; setWorking(false); }}>{t('cancel')}</Btn>
              </p>
            )}
            <div className="row">
              <span className="spacer" />
              <Btn onClick={onClose}>{t('cancel')}</Btn>
              <Btn variant="primary" type="submit" disabled={!lists.length || !!empty}>
                {output === 'printer' || output === 'pdf' ? t('print') : t('save')}
              </Btn>
            </div>
          </form>
          <Preview t={t} made={made} page={page} onPage={setPage} />
        </div>
      </div>
    </div>
  );
}
