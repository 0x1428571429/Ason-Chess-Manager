import { fontFaces } from '../lib/fonts';
import { chineseName, chineseScreen } from '../lib/names';
import { CategoryPick } from './CategoryPick';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { Tournament } from '../lib/api';
import { invoke } from '../lib/api';
import type { Key, Language, Translate } from '../lib/i18n';
import { POSTERS,
  blurryLogo, catalog, CARDS, columnName, columnsFor, fieldsFor, keepFields, PLAYER_LISTS, PRIVATE_COLUMNS, keepColumns, keepLayout, keepOptions, keepPack, layoutFor, LIST_NAMES, make,
  OF_A_RANKING, OF_A_ROUND, options, packFor, PACKS, presetColumns, printPages, save,
  type Catalog, type Item, type Layout, type List, type Made, type Output, type Pack, type Names,
} from '../lib/print';
import { Btn } from '../components/ui';

/** What the window was opened for: one list of some, or a whole set. */
export interface Ask { lists: readonly List[]; list: List; round?: number; pack?: Pack; group?: string; output?: Output }

const OUTPUTS: { value: Output; key: Key }[] = [
  { value: 'printer', key: 'outputPrinter' }, { value: 'pdf', key: 'outputPdf' }, { value: 'html', key: 'outputHtml' },
  { value: 'xlsx', key: 'outputExcel' }, { value: 'text', key: 'outputText' }, { value: 'csv', key: 'outputCsv' },
];
const PRESETS = [['sm', 'columnsSm'], ['compact', 'columnsCompact'], ['full', 'columnsFull']] as const;

/** The columns of one list: which, and in which order. With a `format` they are
 *  the fields of a saved file, `usual` being those the player table shows. */
function Columns({ t, list, known, format, usual, onChange }: { t: Translate; list: List; known: Catalog; format?: string; usual?: string[]; onChange: () => void }) {
  const entry = known.lists.find((l) => l.list === list)!;
  const kept = (format ? fieldsFor(format, list) : columnsFor(list)).filter((c) => entry.all.includes(c));
  const chosen = kept.length ? kept : usual ?? entry.usual;
  const [order, setOrder] = useState(() => [...chosen, ...entry.all.filter((c) => !chosen.includes(c))]);
  const [on, setOn] = useState(() => new Set(chosen));
  const [dragged, setDragged] = useState<string>();
  const keep = (nextOrder: string[], nextOn: Set<string>) => {
    setOrder(nextOrder);
    setOn(nextOn);
    const picked = nextOrder.filter((c) => nextOn.has(c));
    if (format) keepFields(format, list, picked);
    else keepColumns(list, picked);
    onChange();
  };
  const move = (column: string, to: number) => {
    if (to < 0 || to >= order.length) return;
    const next = order.filter((c) => c !== column);
    next.splice(to, 0, column);
    keep(next, on);
  };
  const preset = (name: 'sm' | 'compact' | 'full') => {
    // A preset never takes contact details along by itself.
    const next = presetColumns(name, entry.all, entry.usual).filter((c) => !PRIVATE_COLUMNS.includes(c) || entry.usual.includes(c));
    keep([...next, ...entry.all.filter((c) => !next.includes(c))], new Set(next));
  };
  const missing = ['startingList', 'standings', 'crossTable'].includes(list) ? known.missing : [];
  return (
    <fieldset className="columns-pick">
      <legend>{t(format ? 'exportFields' : 'columns')}</legend>
      <div className="row">
        {format
          ? <Btn onClick={() => keep(order, new Set(entry.all))}>{t('exportAllFields')}</Btn>
          : PRESETS.map(([name, key]) => <Btn key={name} onClick={() => preset(name)}>{t(key)}</Btn>)}
      </div>
      {PRIVATE_COLUMNS.some((c) => on.has(c)) && <p className="note" role="status">{t('exportPrivate')}</p>}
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
    return made.text.replace('</head>', `<style>${fontFaces(document.documentElement.lang)}body{background:#fff}.page{zoom:${zoom.toFixed(3)}}.page:not(:last-of-type){display:none}</style></head>`);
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
  onOutput: (lists: List[], rounds: (number | undefined)[]) => void;
}) {
  const [list, setList] = useState(ask.list);
  const [packed, setPacked] = useState(() => (ask.pack ? packFor(ask.pack) : []));
  const rounds = tournament.rounds.length;
  const [round, setRound] = useState(ask.round ?? rounds);
  const [group, setGroup] = useState(ask.group ?? '');
  const [layout, setLayout] = useState(() => layoutFor(ask.list));
  const [output, setOutput] = useState<Output>(() => ask.output ?? options().output);
  const [gbk, setGbk] = useState(() => options().gbk);
  const [comments, setComments] = useState(() => options().comments);
  const [machine, setMachine] = useState(() => options().machine);
  const [names, setNames] = useState<Names>(() => options().names ?? (language.startsWith('zh') ? 'local' : 'latin'));
  const [copies, setCopies] = useState(1);
  const [choosing, setChoosing] = useState(false);
  const [changed, setChanged] = useState(0);
  const [known, setKnown] = useState<Catalog>();
  const [printer, setPrinter] = useState(true);
  const [made, setMade] = useState<Made>();
  const [blurry, setBlurry] = useState(false);
  const [page, setPage] = useState(1);
  const [working, setWorking] = useState(false);
  const [saved, setSaved] = useState('');
  const [error, setError] = useState('');
  const run = useRef(0);
  const dialog = useRef<HTMLDivElement>(null);

  useEffect(() => {
        void invoke<boolean>('has_printer').then((found) => {
      setPrinter(found);
      if (!found) setOutput((current) => (current === 'printer' ? 'pdf' : current));
    });
    dialog.current?.querySelector<HTMLElement>('select, input')?.focus();
  }, [index]);

  useEffect(() => { void catalog(index).then(setKnown, (e) => setError(String(e))); }, [index, tournament]);

  const ofRound = !ask.pack && (OF_A_ROUND.includes(list) || OF_A_RANKING.includes(list));
  const grouped = !ask.pack && !OF_A_ROUND.includes(list) && !['statistics', 'clubStandings', 'crossTable'].includes(list);
  const lists = ask.pack ? PACKS[ask.pack].offered.filter((l) => packed.includes(l)) : [list];
  // A saved player list has fields of its own, not the printed columns.
  const data = !ask.pack && (output === 'csv' || output === 'xlsx') && PLAYER_LISTS.includes(list) ? output : undefined;
  const shownFields = ['number', 'title', 'name', 'rating', 'federation', 'club', ...(tournament.players.some((p) => p.fideId) ? ['fideId'] : [])];
  const fields = () => {
    const kept = fieldsFor(data!, list);
    return kept.length ? kept : shownFields;
  };
  // With a whole set each list keeps its own paper.
  const items = (): Item[] => lists.map((l) => ({
    list: l, round, group: grouped ? group : '', ...(data && { columns: fields() }),
    layout: ask.pack ? {
      ...layoutFor(l), header: layout.header, footer: layout.footer,
      color: layout.color, binding: layout.binding, duplex: layout.duplex, poster: layout.poster,
    } : layout,
  }));
  const key = JSON.stringify([lists, round, group, layout, changed, data, language, tournament.rounds, tournament.players.length]);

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

  const logos = items().flatMap((item) => [item.layout!.logoLeft, item.layout!.logoRight]).filter(Boolean).join('\n');
  useEffect(() => {
    let current = true;
    void Promise.all(logos.split('\n').map(blurryLogo)).then((found) => { if (current) setBlurry(found.includes(true)); });
    return () => { current = false; };
  }, [logos]);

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
      const result = await make(index, tournament, t, language, items(), format, { copies: output === 'printer' ? copies : 1, comments, names, machine: output === 'csv' && machine });
      if (mine !== run.current) return;
      keepOptions({ output, gbk, comments, machine });
      if (paper) {
        if (result.unprintable.length) return;
        const of = OF_A_ROUND.includes(list) || OF_A_RANKING.includes(list) || ask.pack;
        printPages(result.text, [tournament.name, ask.pack ? t('printSet') : t(LIST_NAMES[list]), of && round ? t('round', round) : ''].filter(Boolean).join('_'));
        onOutput(lists, items().map((item) => item.round));
        onClose();
        return;
      }
      const name = `${tournament.name}-${ask.pack ? t('printSet') : t(LIST_NAMES[list])}`;
      setSaved(await save(name, result, gbk));
      onOutput(lists, items().map((item) => item.round));
    } catch (e) {
      setError(String(e));
    } finally {
      clearTimeout(slow);
      setWorking(false);
    }
  };

  const groupName = (value: string) => {
    const [kind, name] = value.split(':');
    if (kind === 'player') return tournament.players[Number(name) - 1].name;
    if (kind === 'category') return tournament.categories?.list.find((c) => String(c.id) === name)?.name ?? '';
    const label = kind === 'sex' ? t('sex') : kind === 'age' ? t('colAgeGroup') : kind === 'federation' ? t('federation') : t('club');
    return `${label}: ${name}`;
  };
  const empty = made?.empty;

  return (
    <div className="ask">
      <div ref={dialog} className="print-center" data-help="print" role="dialog" aria-modal="true" aria-label={t('printExport')}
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
                  {tournament.rounds.map((_, i) => <option key={i} value={i + 1}>{t(!ask.pack && OF_A_RANKING.includes(list) ? 'afterRound' : 'round', i + 1)}</option>)}
                </select>
              </label>
            )}
            {grouped && <CategoryPick {...{ t, tournament, list, known, groupName }} asked={ask.group} value={group} onChange={(next) => { setGroup(next); setPage(1); }} />}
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
            {chineseScreen(tournament, language) && tournament.players.some(chineseName) && (
              <label>{t('namesPrinted')}
                <select value={names} onChange={(e) => { const next = e.target.value as Names; setNames(next); keepOptions({ names: next }); }}>
                  <option value="local">{t('namesLocal')}</option>
                  <option value="latin">{t('namesLatin')}</option>
                  <option value="both">{t('namesBoth')}</option>
                </select>
              </label>
            )}
            {output === 'text' && <label><input type="checkbox" checked={gbk} onChange={(e) => setGbk(e.target.checked)} />{t('textGbk')}</label>}
            {output === 'csv' && <label><input type="checkbox" checked={comments} onChange={(e) => setComments(e.target.checked)} />{t('csvComments')}</label>}
            {output === 'csv' && <label><input type="checkbox" checked={machine} onChange={(e) => setMachine(e.target.checked)} />{t('csvMachine')}</label>}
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
                    {[7, 8, 8.5, 9, 10, 11, 12, 14].map((n) => <option key={n} value={n}>{n}</option>)}
                  </select>
                </label>
                {!data && !CARDS.includes(list) && <Btn onClick={() => setChoosing(!choosing)}>{t('chooseColumns')}</Btn>}
                {!data && choosing && known && <Columns key={list} t={t} list={list} known={known} onChange={() => setChanged((n) => n + 1)} />}
                {data && known && <Columns key={`${list}-${data}`} t={t} list={list} known={known} format={data} usual={shownFields} onChange={() => setChanged((n) => n + 1)} />}
              </>
            )}
            <label><input type="checkbox" checked={layout.header} onChange={(e) => change({ header: e.target.checked })} />{t('pageHeader')}</label>
            <label><input type="checkbox" checked={layout.footer} onChange={(e) => change({ footer: e.target.checked })} />{t('pageFooter')}</label>
            {([['binding', 'printBinding'], ['duplex', 'printDuplex'], ['color', 'printColor'], ['poster', 'printPoster']] as const)
              .filter(([name]) => name !== 'poster' || lists.some((l) => POSTERS.includes(l)))
              .map(([name, label]) => (
                <label key={name}><input type="checkbox" checked={layout[name]} onChange={(e) => change({ [name]: e.target.checked })} />{t(label)}</label>
              ))}
            <label>{t('copies')}
              <input type="number" min={1} max={99} value={copies} disabled={output !== 'printer'}
                onChange={(e) => setCopies(Math.max(1, Math.min(99, Number(e.target.value) || 1)))} />
            </label>
            {blurry && <p className="hint" role="status">{t('logoLow')}</p>}
            {empty && <p className="hint" role="status">{empty}</p>}
            {made?.unprintable.map((u) => <p key={u.name} className="error" role="alert">{t('nameUnprintable', u.name, u.row)}</p>)}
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
              <Btn variant="primary" type="submit" disabled={!lists.length || !!empty || (!!made?.unprintable.length && (output === 'printer' || output === 'pdf'))}>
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
