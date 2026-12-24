import { useEffect, useState } from 'react';
import { invoke, type Tournament } from '../lib/api';
import type { Key, Language, Translate } from '../lib/i18n';
import {
  BUILT_IN_PRINT, catalog, columnName, LIST_NAMES, LISTS, make, mapping, mapTemplate, OF_A_ROUND, printPages, storeTemplates, templates,
  type Catalog, type Item, type Layout, type List, type Made, type PrintTemplate,
} from '../lib/print';
import { Btn } from '../components/ui';
import { Preview } from './PrintCenter';

/** A file from someone else: only a print template of this version. Columns the
 *  event does not have are left out and reported. */
export function parsePrintTemplate(text: string, known: Catalog): { template: PrintTemplate; skipped: string[] } | null {
  try {
    const raw = JSON.parse(text) as Partial<PrintTemplate>;
    if (raw.format !== 'open-pairing.print' || raw.version !== 1 || typeof raw.name !== 'string' || !raw.name.trim()) return null;
    const skipped: string[] = [];
    const columns: PrintTemplate['columns'] = {};
    for (const { list, all } of known.lists) {
      const asked = raw.columns?.[list];
      if (!Array.isArray(asked)) continue;
      skipped.push(...asked.filter((c) => !all.includes(c)));
      columns[list] = asked.filter((c) => all.includes(c));
    }
    const layout = { ...BUILT_IN_PRINT.layout };
    for (const key of Object.keys(layout) as (keyof Layout)[]) {
      const value = raw.layout?.[key];
      if (typeof value === typeof layout[key]) Object.assign(layout, { [key]: value });
    }
    return { template: { ...BUILT_IN_PRINT, name: raw.name.trim(), qrText: String(raw.qrText ?? ''), layout, columns }, skipped: [...new Set(skipped)] };
  } catch {
    return null;
  }
}

/** Several lists and rounds as one job. */
function Batch({ t, language, index, tournament, onClose, onOutput }: {
  t: Translate; language: Language; index: number; tournament: Tournament; onClose: () => void; onOutput: (lists: List[], rounds: (number | undefined)[]) => void;
}) {
  const [lists, setLists] = useState<List[]>([]);
  const [rounds, setRounds] = useState<number[]>(() => (tournament.rounds.length ? [tournament.rounds.length] : []));
  const toggle = <T,>(all: T[], one: T) => (all.includes(one) ? all.filter((x) => x !== one) : [...all, one]);
  // Lists of a round come once for every round chosen, the others once.
  // In the order they were checked.
  const items: Item[] = lists.flatMap((list) =>
    (OF_A_ROUND.includes(list) ? [...rounds].sort((a, b) => a - b) : [0]).map((round) => ({ list, round })));
  const [unprintable, setUnprintable] = useState<Made['unprintable']>([]);
  const go = async () => {
    const made = await make(index, tournament, t, language, items, 'html');
    setUnprintable(made.unprintable);
    if (made.unprintable.length) return;
    printPages(made.text);
    onOutput(lists, items.map((item) => item.round));
    onClose();
  };
  return (
    <div className="batch">
      <fieldset>
        <legend>{t('listName')}</legend>
        {LISTS.map((list) => (
          <label key={list}><input type="checkbox" checked={lists.includes(list)} onChange={() => setLists(toggle(lists, list))} />{t(LIST_NAMES[list])}</label>
        ))}
      </fieldset>
      <fieldset>
        <legend>{t('rounds')}</legend>
        {tournament.rounds.map((_, i) => (
          <label key={i}><input type="checkbox" checked={rounds.includes(i + 1)} onChange={() => setRounds(toggle(rounds, i + 1))} />{t('round', i + 1)}</label>
        ))}
      </fieldset>
      {unprintable.map((u) => <p key={u.name} className="error" role="alert">{t('nameUnprintable', u.name, u.row)}</p>)}
      <Btn variant="primary" disabled={!items.length} onClick={() => void go()}>{t('batchPrint')}</Btn>
    </div>
  );
}

const PAPERS = ['', 'A4', 'A5', 'A3', 'Letter'] as const;
const TEXTS = [['headerText', 'headerLine'], ['footerText', 'footerLine']] as const;
const SWITCHES = [
  ['header', 'pageHeader'], ['footer', 'pageFooter'], ['serif', 'serifFont'], ['signature', 'signatureLine'],
  ['pageNumbers', 'pageNumbers'], ['generatedBy', 'generatedByLine'], ['groupPerPage', 'groupPerPage'],
  ['binding', 'printBinding'], ['duplex', 'printDuplex'], ['color', 'printColor'], ['poster', 'printPoster'],
] as const;
const NUMBERS = [['margin', 'margin', 0, 30], ['size', 'fontSize', 7, 24], ['rowsPerPage', 'rowsPerPage', 0, 200]] as const;
const LOGOS = [['logoLeft', 'logoLeft'], ['logoRight', 'logoRight']] as const;

export function PrintTemplates({ t, language, index, tournament, onClose, onOutput }: {
  t: Translate; language: Language; index: number; tournament: Tournament; onClose: () => void; onOutput: (lists: List[], rounds: (number | undefined)[]) => void;
}) {
  const [tab, setTab] = useState<'templates' | 'mapping' | 'batch'>('templates');
  const [own, setOwn] = useState(templates);
  const [selected, setSelected] = useState('');
  const [mapped, setMapped] = useState(mapping);
  const [known, setKnown] = useState<Catalog>();
  const [list, setList] = useState<List>('standings');
  const [made, setMade] = useState<Made>();
  const [page, setPage] = useState(1);
  const [notes, setNotes] = useState<{ key: Key; n?: string; path?: string }[]>([]);
  const current = own.find((x) => x.name === selected) ?? BUILT_IN_PRINT;
  const builtIn = current === BUILT_IN_PRINT;
  const shownName = (template: PrintTemplate) => template.name || t('templateStandard');

  useEffect(() => { void catalog(index).then(setKnown); }, [index]);
  useEffect(() => {
    let live = true;
    void make(index, tournament, t, language, [{ list, layout: current.layout, columns: current.columns[list] ?? [] }], 'html', { maxPages: page })
      .then((next) => { if (live) setMade(next); });
    return () => { live = false; };
  // The words change only with the language.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [index, tournament, language, list, page, JSON.stringify(current)]);

  const keep = (next: PrintTemplate[]) => { storeTemplates(next); setOwn(next); };
  const unused = (base: string) => {
    let name = base;
    for (let n = 2; own.some((x) => x.name === name); n++) name = `${base} ${n}`;
    return name;
  };
  const add = (template: PrintTemplate, name: string) => {
    keep([...own, { ...template, name: unused(name) }]);
    setSelected(unused(name));
  };
  const change = (next: Partial<PrintTemplate>) => keep(own.map((x) => (x.name === current.name ? { ...x, ...next } : x)));
  const layout = (next: Partial<Layout>) => change({ layout: { ...current.layout, ...next } });
  const rename = (name: string) => {
    if (!name.trim() || own.some((x) => x.name === name.trim())) return;
    for (const [key, value] of Object.entries(mapped)) if (value === current.name) mapTemplate(key as List, name.trim());
    change({ name: name.trim() });
    setSelected(name.trim());
    setMapped(mapping());
  };
  const bring = async (file: File) => {
    const found = parsePrintTemplate(await file.text(), known!);
    if (!found) { setNotes([{ key: 'notATemplate' }]); return; }
    add(found.template, found.template.name);
    setNotes(found.skipped.map((c) => ({ key: 'columnSkipped', n: columnName(t, c) })));
  };
  const share = () => {
    const template = { ...current, name: shownName(current) };
    void invoke<string>('save_file', { name: template.name, extension: 'json', bytes: Array.from(new TextEncoder().encode(JSON.stringify(template, null, 2))) })
      .then((path) => setNotes([{ key: 'saved', path }]), (e) => setNotes([{ key: 'saved', path: String(e) }]));
  };
  const logo = (side: 'logoLeft' | 'logoRight', file?: File) => {
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => layout({ [side]: String(reader.result) });
    reader.readAsDataURL(file);
  };

  return (
    <div className="ask">
      <div className="print-center print-library" role="dialog" aria-modal="true" aria-label={t('templateLibrary')}
        onKeyDown={(e) => { if (e.key === 'Escape') onClose(); }}>
        <h2>{t('templateLibrary')}</h2>
        <div className="row">
          {(['templates', 'mapping', 'batch'] as const).map((key) => (
            <Btn key={key} selected={tab === key} onClick={() => setTab(key)}>
              {t(key === 'templates' ? 'templateLibrary' : key === 'mapping' ? 'templateMapping' : 'batchPrint')}
            </Btn>
          ))}
        </div>
        {tab === 'batch' ? <Batch {...{ t, language, index, tournament, onClose, onOutput }} /> : tab === 'mapping' ? (
          <div className="mapping">
            {LISTS.map((l) => (
              <label key={l}>{t(LIST_NAMES[l])}
                <select aria-label={t(LIST_NAMES[l])} value={mapped[l] ?? ''} onChange={(e) => { mapTemplate(l, e.target.value); setMapped(mapping()); }}>
                  <option value="">{t('templateStandard')}</option>
                  {own.map((x) => <option key={x.name} value={x.name}>{x.name}</option>)}
                </select>
              </label>
            ))}
          </div>
        ) : (
          <div className="print-body">
            <div className="library">
              <ul role="listbox" aria-label={t('templateLibrary')}>
                {[BUILT_IN_PRINT, ...own].map((x) => (
                  <li key={x.name} role="option" tabIndex={0} aria-selected={x === current}
                    onClick={() => setSelected(x.name)} onKeyDown={(e) => { if (e.key === 'Enter') setSelected(x.name); }}>{shownName(x)}</li>
                ))}
              </ul>
              <div className="row">
                <Btn onClick={() => add(BUILT_IN_PRINT, t('templateNew'))}>{t('templateNew')}</Btn>
                <Btn onClick={() => add(current, shownName(current))}>{t('templateCopy')}</Btn>
                <label className="file button button--sm button--secondary">{t('templateImport')}
                  <input type="file" accept=".json,application/json" disabled={!known}
                    onChange={(e) => { const file = e.target.files?.[0]; e.target.value = ''; if (file) void bring(file); }} />
                </label>
                <Btn onClick={share}>{t('templateExport')}</Btn>
                <Btn variant="danger-soft" disabled={builtIn} onClick={() => {
                  for (const [key, value] of Object.entries(mapped)) if (value === current.name) mapTemplate(key as List, '');
                  keep(own.filter((x) => x.name !== current.name));
                  setSelected('');
                  setMapped(mapping());
                }}>{t('remove')}</Btn>
              </div>
              {notes.map((note, i) => <p key={i} className="hint" role="status">{t(note.key, note.n ?? '')} {note.path}</p>)}
              {builtIn ? <p className="hint">{t('templateLocked')}</p> : (
                <form key={current.name} onSubmit={(e) => e.preventDefault()}>
                  <label>{t('name')}<input defaultValue={current.name} onBlur={(e) => rename(e.target.value)} /></label>
                  <label>{t('paper')}
                    <select aria-label={t('paper')} value={current.layout.paper} onChange={(e) => layout({ paper: e.target.value as Layout['paper'] })}>
                      {PAPERS.map((p) => <option key={p} value={p}>{p || t('paperUsual')}</option>)}
                    </select>
                  </label>
                  <label>{t('orientation')}
                    <select aria-label={t('orientation')} value={current.layout.orientation} onChange={(e) => layout({ orientation: e.target.value as Layout['orientation'] })}>
                      <option value="">{t('paperUsual')}</option>
                      <option value="portrait">{t('portrait')}</option>
                      <option value="landscape">{t('landscape')}</option>
                    </select>
                  </label>
                  {NUMBERS.map(([key, name, min, max]) => (
                    <label key={key}>{t(name)}
                      <input type="number" min={min} max={max} value={current.layout[key]}
                        onChange={(e) => layout({ [key]: Math.max(min, Math.min(max, Number(e.target.value) || 0)) })} />
                    </label>
                  ))}
                  {SWITCHES.map(([key, name]) => (
                    <label key={key}><input type="checkbox" checked={current.layout[key]} onChange={(e) => layout({ [key]: e.target.checked })} />{t(name)}</label>
                  ))}
                  {TEXTS.map(([key, name]) => (
                    <label key={key}>{t(name)}<input value={current.layout[key]} onChange={(e) => layout({ [key]: e.target.value })} /></label>
                  ))}
                  <p className="hint">{t('lineHint', '{name} {round} {date} {city} {qr}')}</p>
                  <label>{t('qrText')}<input value={current.qrText} onChange={(e) => change({ qrText: e.target.value })} /></label>
                  {LOGOS.map(([key, name]) => (
                    <div key={key} className="row">
                      <label className="file button button--sm button--secondary">{t(name)}
                        <input type="file" accept="image/png,image/svg+xml" onChange={(e) => logo(key, e.target.files?.[0])} />
                      </label>
                      {current.layout[key] && <Btn onClick={() => layout({ [key]: '' })}>{t('remove')}</Btn>}
                    </div>
                  ))}
                </form>
              )}
            </div>
            <div>
              <label>{t('listName')}
                <select aria-label={t('listName')} value={list} onChange={(e) => { setList(e.target.value as List); setPage(1); }}>
                  {LISTS.map((l) => <option key={l} value={l}>{t(LIST_NAMES[l])}</option>)}
                </select>
              </label>
              <Preview t={t} made={made} page={page} onPage={setPage} />
            </div>
          </div>
        )}
        <div className="row"><span className="spacer" /><Btn onClick={onClose}>{t('close')}</Btn></div>
      </div>
    </div>
  );
}
