import { boardNumber } from './lib/seats';
import { RatingMenu, RatingWindow, type Window as RatingView } from './views/rating/Panel';
import { done, next, over, STEPS } from './lib/steps';
import { Working } from './components/Working';
import { Tabs } from '@heroui/react';
import { useCallback, useEffect, useEffectEvent, useRef, useState } from 'react';
import { decodeText } from './lib/text';
import { call, invoke, type Tournament, type TrfCheck } from './lib/api';
import { TrfExport, TrfImportDialog, type ReportKind } from './components/TrfDialogs';
import { PrintCenter, type Ask as CenterAsk } from './views/PrintCenter';
import { PrintTemplates } from './views/PrintTemplates';
import { CHECK_LISTS, LIST_NAMES, LISTS, make, PACKS, save as saveMade, TAB_LISTS, type List } from './lib/print';
import { NewTournament } from './views/NewTournament';
import { fromTournament, savedTemplates, storeTemplates } from './lib/templates';
import { LANGUAGES, initialLanguage, preference, translator, type Key, type Language } from './lib/i18n';
import { Prefs } from './views/Prefs';
import { actionOf, chordOf, keyOf, loadBindings } from './lib/shortcuts';
import { Absences } from './views/Absences';
import { GearIcon, PlusIcon, RedoIcon, SidebarIcon, UndoIcon } from './components/icons';
import { Players } from './views/Players';
import { Rounds } from './views/Rounds';
import { keepPairingTime } from './lib/timing';
import { Standings, type RankingView } from './views/Standings';
import { PlayerCard } from './views/PlayerCard';
import { Settings } from './views/Settings';
import { Invite } from './views/Invite';
import { ScreenSettings } from './views/ScreenSettings';
import { Btn } from './components/ui';
import { Ask, type Choice } from './components/Ask';
import { Entry } from './views/Entry';
import { UndoList } from './views/UndoList';
import { presetCount } from './lib/adjust';
import { firstAdjourned, pairingBlock } from './lib/entry';
import { say, type Finding } from './lib/checks';
import { PairChecks } from './views/PairChecks';

/** Why F6 is held back: what `pairingBlock` found, or a ranking not yet put out. */
type Gate = { adjourned: { round: number; board: number } } | { findings: Finding[] } | { print: true } | { unchecked: number } | { presets: number };
const outputKey = (name: string) => `standingsOutput:${name}`;
const pairingsKey = (name: string) => `pairingsOutput:${name}`;

type Tab = 'players' | 'pairings' | 'standings' | 'invite' | 'settings' | 'screen';

export function App() {
  const [language, setLanguage] = useState<Language>(initialLanguage);
  const [all, setAll] = useState<Tournament[]>([]);
  const [index, setIndex] = useState(0);
  const [tab, setTab] = useState<Tab>('players');
  const [error, setError] = useState('');
  const [notice, setNotice] = useState<{ key: Key; path?: string }>();
  const [busy, setBusy] = useState(false);
  const [adding, setAdding] = useState(false);
  const [configuring, setConfiguring] = useState(false);
  const [collapsed, setCollapsed] = useState(false);
  const [find, setFind] = useState('');
  // Tournaments are told apart by place; after a deletion the views start over.
  const [epoch, setEpoch] = useState(0);
  // Whether the shared address takes registrations; kept here across sections.
  const [registering, setRegistering] = useState(false);
  // The result entry window, and where it was asked to open.
  const [entering, setEntering] = useState<{ start?: { round: number; missing: boolean; board?: number } }>();
  const [gate, setGate] = useState<Gate>();
  /** The players a finding was about, listed alone. */
  const [only, setOnly] = useState<number[]>();
  // The absences window; without a number it first asks for the player.
  const [absent, setAbsent] = useState<{ number?: number }>();
  // The print window: what it was opened for, or the template library.
  const [center, setCenter] = useState<CenterAsk | 'templates'>();
  const [printMenu, setPrintMenu] = useState(false);
  const [ratings, setRatings] = useState<RatingView | null>(null);
  // The adjourned game that stops a report from being written.
  const [unreported, setUnreported] = useState<{ round: number; board: number } | null>(null);
  // A report being checked, a report being read, and a pairing that failed.
  const [report, setReport] = useState<{ kind: ReportKind; check: TrfCheck }>();
  const [incoming, setIncoming] = useState<{ text: string; legacy: boolean }>();
  // Why the engine gave up, and its own words about it.
  const [stuck, setStuck] = useState<{ code: Key; says: string }>();
  const [byHand, setByHand] = useState(0);
  const t = translator(language);
  const tournament = all[index];

  const run = useCallback(async (command: string, args?: Record<string, unknown>) => {
    try {
      const next = await call(command, args);
      setAll(next);
      setError('');
      return next;
    } catch (reason) {
      setError(String(reason));
      return undefined;
    }
  }, []);

  useEffect(() => { void run('list'); }, [run]);

  // Registrations arrive from phones while the window is open.
  useEffect(() => {
    if (tab !== 'players' || !registering) return;
    const timer = setInterval(() => void call('list').then(setAll, () => {}), 4000);
    return () => clearInterval(timer);
  }, [tab, registering]);

  useEffect(() => {
    document.documentElement.lang = language;
    document.documentElement.dir = LANGUAGES[language].rtl ? 'rtl' : 'ltr';
  }, [language]);

  const step = useCallback(async (command: 'undo' | 'redo') => {
    const next = await run(command);
    if (!next) return;
    if (next.length !== all.length) {
      setIndex((current) => Math.max(0, Math.min(current, next.length - 1)));
      setRegistering(false);
    }
    // Forms keep what was typed into them; these start over from the data.
    if (next.length !== all.length || tab === 'settings' || tab === 'invite') setEpoch((n) => n + 1);
  }, [run, all.length, tab]);

  // The warnings passed over on the way to this round, for its log.
  const ignored = useRef<string[]>([]);
  const pairNow = useCallback(async () => {
    setBusy(true);
    // Let the bar reach the screen first: the web demo pairs on this thread.
    await new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
    try {
      const begun = performance.now();
      const paired = await call('pair', { index, ignored: ignored.current, at: new Date().toLocaleString() });
      keepPairingTime(paired[index].name, paired[index].rounds.length, performance.now() - begun);
      setAll(paired);
      setError('');
      setTab('pairings');
    } catch (reason) {
      setError(String(reason));
      if (reason === 'noValidPairing' || reason === 'engine') {
        setStuck({ code: reason, says: await invoke<string>('engine_says', { index }).catch(() => '') });
      }
      setTab((current) => (current === 'players' ? 'pairings' : current));
    }
    setBusy(false);
  }, [index]);

  /** The ranking of the last round has been printed or saved, or given up on. */
  const putOut = useCallback(() => {
    if (tournament) localStorage.setItem(outputKey(tournament.name), String(tournament.rounds.length));
  }, [tournament]);

  /** Games set by hand make the round not wholly the engine's: said first (FIDE events). */
  const proceed = useCallback(async () => {
    const presets = tournament ? presetCount(tournament) : 0;
    if (presets && !tournament?.desk.casual) setGate({ presets });
    else await pairNow();
  }, [tournament, pairNow]);

  /** `anyway`: the organizer has been told of the unchecked games and goes on. */
  const pair = useCallback(async (anyway = false, past = false) => {
    if (!tournament || tournament.cancelled) return;
    const held = pairingBlock(tournament.rounds);
    if (held && 'adjourned' in held) { setGate(held); return; }
    if (!anyway && !past) {
      ignored.current = [];
      const over = tournament.system === 'swiss' && tournament.rounds.length >= tournament.roundsPlanned;
      const known = { printed: localStorage.getItem(pairingsKey(tournament.name)) === String(tournament.rounds.length) };
      const findings = over && !held ? [] : await invoke<Finding[]>('checks', { index, known });
      if (findings.some((f) => f.level !== 'info') || (findings.length && preference('showChecks') === '1')) { setGate({ findings }); return; }
    }
    const unchecked = !anyway && preference('requireCheck') === '1'
      ? (tournament.rounds.at(-1)?.boards.filter((b) => b.result !== 'adjourned' && b.verified !== true).length ?? 0)
      : 0;
    if (unchecked) setGate({ unchecked });
    else if (tournament.rounds.length && localStorage.getItem(outputKey(tournament.name)) !== String(tournament.rounds.length)) setGate({ print: true });
    else await proceed();
  }, [tournament, index, proceed]);

  const enterResults = useCallback((start?: { round: number; missing: boolean; board?: number }) => {
    if (!tournament?.rounds.length) { setError('noRoundsYet'); return; }
    setError('');
    setEntering({ start });
  }, [tournament]);
  // What was asked for on the way out runs after the new results have arrived.
  const [listing, setListing] = useState(false);
  const [after, setAfter] = useState<'standings' | 'pair'>();
  const leaveEntry = useCallback((next?: 'standings' | 'pair') => { setEntering(undefined); setAfter(next); }, []);
  const followUp = useEffectEvent((next: 'standings' | 'pair') => {
    setAfter(undefined);
    if (next === 'pair') void pair();
    else setTab('standings');
  });
  useEffect(() => { if (after) followUp(after); }, [after]);

  const save = (kind: string) => {
    invoke<string>('export', { index, kind }).then(
      (path) => { setNotice({ key: 'saved', path }); setError(''); },
      (reason) => setError(String(reason)),
    );
  };
  /** A report is saved at once when there is nothing to say about it. */
  const checkReport = (kind: ReportKind) => void invoke<TrfCheck>('trf_check', { index }).then((check) => {
    const open = firstAdjourned(tournament.rounds);
    setUnreported(open || null);
    const clean = !check.missingLatin.length && !check.unfinished && !check.noArbiterId && !check.noFederation
      && !check.truncated.length && check.mismatch === null;
    if (open) setReport(undefined);
    else if (clean) { setReport(undefined); save(kind); }
    else setReport({ kind, check });
  }, (reason) => setError(String(reason)));
  const exportFile = (kind: string) => {
    if (kind === 'trf16' || kind === 'trf26') return checkReport(kind);
    if (kind === 'standings' || kind === 'page') putOut();
    save(kind);
  };

  /** The lists of the tab on screen, or every list there is. */
  const openCenter = useCallback((list?: List, round?: number) => {
    const here = tab === 'players' || tab === 'pairings' || tab === 'standings' ? TAB_LISTS[tab] : undefined;
    const lists: readonly List[] = here && (!list || (here as List[]).includes(list)) ? here : LISTS;
    setPrintMenu(false);
    setCenter({ lists, list: list ?? lists[0], round });
  }, [tab]);

  const [ranking, setRanking] = useState<RankingView>('ranking');
  /** The player whose card is open, and who was last clicked in a list. */
  const [card, setCard] = useState<number>();
  const pointed = useRef<number | undefined>(undefined);
  const openCard = useCallback(() => {
    if (!tournament?.players.length) return;
    const row = document.activeElement?.closest<HTMLElement>('[data-player]');
    const number = Number(row?.dataset.player ?? pointed.current);
    setListsMenu(false);
    setCard(number >= 1 && number <= tournament.players.length ? number : tournament.standings[0]?.number ?? 1);
  }, [tournament]);
  const turnCard = useCallback((number: number) => { pointed.current = number; setCard(number); }, []);
  const closeCard = useCallback(() => setCard(undefined), []);
  const [listsMenu, setListsMenu] = useState(false);
  const showRanking = (view: RankingView) => { setListsMenu(false); setRanking(view); setTab('standings'); };

  /** The ranking on paper or in a file counts as put out. */
  const printed = useCallback((lists: List[], rounds: (number | undefined)[]) => {
    if (tournament && (lists.includes('pairings') || lists.includes('alphaPairings')) && rounds.some((r) => (r ?? tournament.rounds.length) === tournament.rounds.length)) {
      localStorage.setItem(pairingsKey(tournament.name), String(tournament.rounds.length));
    }
    if (lists.includes('standings') || lists.includes('crossTable')) putOut();
  }, [putOut, tournament]);

  // The shortcuts arbiters know: F5 ranking, F6 pair, F7 results.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // The app prints its own lists, never a picture of its window.
      if (actionOf(loadBindings(), chordOf(event)) === 'print') event.preventDefault();
      // The result window, the questions and the PGN windows have their own keys.
      if (listing || entering || gate || absent || report || incoming || stuck || center || card || document.querySelector('.pgn-dialog[open]')) return;
      // The desktop's own shortcut for settings.
      const chord = chordOf(event);
      const action = actionOf(loadBindings(), chord);
      if (!action) return;
      // Text being typed keeps its letters, and the field's own undo.
      const at = event.target;
      const typing = at instanceof Element && at.matches('textarea, select, input:not([type=checkbox]):not([type=radio])');
      if (typing && (action === 'undo' || action === 'redo' || chord!.length === 1)) return;
      if (action === 'settings') { setConfiguring(true); event.preventDefault(); return; }
      if (action === 'undo' || action === 'redo') {
        void step(action);
        event.preventDefault();
        return;
      }
      if (!tournament) return;
      if (action === 'print') openCenter();
      else if (action === 'playerCard') openCard();
      else if (action === 'standings') setTab('standings');
      else if (action === 'pair') void pair();
      else if (action === 'results') enterResults();
      else if (action === 'absences') { if (tournament.players.length) setAbsent({}); }
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [tournament, pair, step, listing, entering, gate, absent, center, enterResults, openCenter, openCard, card, report, incoming, stuck]);

  /** A saved event is opened at once; a report is shown first. */
  const openFile = (file: File) => void file.arrayBuffer().then(async (bytes) => {
    const { text, legacy } = decodeText(bytes);
    setError('');
    if (/^\ufeff?\s*[[{]/.test(text)) opened(await run('import_tournament', { text }));
    else setIncoming({ text, legacy });
  });
  const opened = (next?: Tournament[]) => {
    if (!next) return;
    setAll(next);
    setIndex(next.length - 1);
    setTab('players');
    setAdding(false);
    setConfiguring(false);
  };
  const remove = async () => {
    if (!await run('delete_tournament', { index })) return;
    setIndex(0);
    setTab('players');
    setRegistering(false);
    setNotice(undefined);
    setEpoch((n) => n + 1);
  };
  const keepTemplate = () => {
    storeTemplates([...savedTemplates().filter((item) => item.name !== tournament.name), fromTournament(tournament)]);
    setError('');
    setNotice({ key: 'templateSaved' });
  };

  // The one message here that names a key.
  const message = error && (error in LANGUAGES.en.text ? t(error as Key, error === 'noRoundsYet' ? keyOf(loadBindings(), 'pair') : undefined) : error);

  const shown = configuring ? undefined : adding || !all.length ? undefined : tournament;
  const show = (i: number) => { setIndex(i); setAdding(false); setConfiguring(false); setError(''); setNotice(undefined); };
  const toggle = (
    <Btn variant="ghost" className="icon" label={t('sidebar')} onClick={() => setCollapsed(!collapsed)}><SidebarIcon /></Btn>
  );

  return (
    <div className={collapsed ? 'layout collapsed' : 'layout'}>
      <aside inert={!!(listing || entering || gate || report || incoming || stuck || center || card)}>
        <div className="side-top" data-tauri-drag-region>{toggle}</div>
        <Btn variant="ghost" className={adding && !configuring ? 'row current' : 'row'} onClick={() => { setAdding(true); setConfiguring(false); }}>
          <PlusIcon />{t('newTournament')}
        </Btn>
        <h2>{t('tournaments')}</h2>
        {all.length > 5 && <input type="search" aria-label={t('findTournament')} placeholder={t('findTournament')} value={find} onChange={(e) => setFind(e.target.value)} />}
        <nav>
          {all.map((item, i) => item.name.toLowerCase().includes(all.length > 5 ? find.trim().toLowerCase() : '') && (
            <Btn key={i} variant="ghost" className={`row${shown && i === index ? ' current' : ''}${item.cancelled ? ' off' : ''}`} onClick={() => show(i)}>
              <span className="clip">{item.name}</span>
            </Btn>
          ))}
        </nav>
        <Btn variant="ghost" className={configuring ? 'row current' : 'row'} onClick={() => setConfiguring(true)}>
          <GearIcon />{t('appSettings')}
        </Btn>
      </aside>
      <main onClickCapture={(e) => { const row = (e.target as Element).closest<HTMLElement>('[data-player]'); if (row) pointed.current = Number(row.dataset.player); }} inert={!!(listing || entering || gate || report || incoming || stuck || center || card)}>
        <header className="topbar" data-tauri-drag-region>
          {collapsed && toggle}
          <h1 data-tauri-drag-region>{shown?.name ?? 'Ason Chess Manager'}</h1>
          {shown?.cancelled && <span className="badge">{t('cancelledBadge')}</span>}
          {shown && (
            <>
              <Btn variant="ghost" className="icon" label={t('undo')} onClick={() => void step('undo')}><UndoIcon /></Btn>
              <Btn variant="ghost" className="icon" label={t('redo')} onClick={() => void step('redo')}><RedoIcon /></Btn>
              <Btn variant="ghost" onClick={() => setListing(true)}>{t('undoList')}</Btn>
              <Btn variant="ghost" onClick={keepTemplate}>{t('saveAsTemplate')}</Btn>
              <Btn variant="ghost" onClick={() => setCenter({ lists: LISTS, list: 'startingList' })}>{t('allLists')}</Btn>
              {!over(shown) && !next(shown).pair && (
                <Btn disabled={busy || shown.cancelled} onClick={() => void pair()}>{t('pairNext', shown.rounds.length + 1)}</Btn>
              )}
            </>
          )}
        </header>
        <div className="content"><div className="page" key={epoch}>
          {configuring ? <Prefs t={t} onChange={() => setLanguage(initialLanguage())} /> : adding || !all.length ? (
            <>
              {message && <p className="error" role="alert">{message}</p>}
              <NewTournament {...{ t, language }} tournaments={all} onCreated={opened} onOpenFile={openFile} fail={setError}
                onClose={all.length ? () => setAdding(false) : undefined} />
            </>
          ) : tournament && (
            <>
              <div className="print-bar">
                <Btn onClick={() => { setPrintMenu(false); setListsMenu(!listsMenu); }}>{t('listsMenu')} ▾</Btn>
                {listsMenu && (
                  <ul role="menu" aria-label={t('listsMenu')} onKeyDown={(e) => { if (e.key === 'Escape') setListsMenu(false); }}>
                    <li role="none"><button type="button" role="menuitem" onClick={() => showRanking('cross')}>{t('crossTable')}</button></li>
                    <li role="none"><button type="button" role="menuitem" onClick={openCard}>{t('listPlayerCards')}</button></li>
                    <li role="none"><button type="button" role="menuitem" onClick={() => showRanking('statistics')}>{t('listStatistics')}</button></li>
                    <li role="none"><ul role="group" aria-label={t('checkLists')} className="submenu"><li role="none" className="hint">{t('checkLists')}</li>
                      {CHECK_LISTS.map((list) => (
                        <li key={list} role="none"><button type="button" role="menuitem" onClick={() => { setListsMenu(false); setCenter({ lists: CHECK_LISTS, list }); }}>{t(LIST_NAMES[list])}</button></li>
                      ))}
                    </ul></li>
                  </ul>
                )}
                <RatingMenu t={t} canAdd={!tournament.rounds.length || tournament.system === 'swiss'} onOpen={setRatings} />
                <Btn onClick={() => { setListsMenu(false); setPrintMenu(!printMenu); }}>{t('print')} ▾</Btn>
                {printMenu && (
                  <ul role="menu" onKeyDown={(e) => { if (e.key === 'Escape') setPrintMenu(false); }}>
                    {(tab === 'players' || tab === 'pairings' || tab === 'standings' ? TAB_LISTS[tab] : LISTS).map((list) => (
                      <li key={list} role="none"><button type="button" role="menuitem" onClick={() => openCenter(list)}>{t(LIST_NAMES[list])}</button></li>
                    ))}
                    {(tab === 'pairings' || tab === 'standings') && (
                      <li role="none"><button type="button" role="menuitem" onClick={() => {
                        setPrintMenu(false);
                        setCenter({ lists: PACKS[tab].offered, list: PACKS[tab].offered[0], pack: tab });
                      }}>{t(tab === 'pairings' ? 'printRoundSet' : 'printRankingSet')}</button></li>
                    )}
                    <li role="none"><button type="button" role="menuitem" onClick={() => { setPrintMenu(false); setCenter('templates'); }}>{t('templateLibrary')}</button></li>
                  </ul>
                )}
              </div>
              <Tabs selectedKey={tab} onSelectionChange={(key) => setTab(key as Tab)}>
                <Tabs.ListContainer>
                  <Tabs.List aria-label={tournament.name}>
                    {([...STEPS, 'screen'] as const).map((key, i) => (
                      <Tabs.Tab key={key} id={key}>
                        {key !== 'screen' && <span className={done(tournament, key) ? 'step done' : 'step'} aria-hidden>{done(tournament, key) ? '✓' : i + 1}</span>}
                        {t(key)}<Tabs.Indicator />
                      </Tabs.Tab>
                    ))}
                  </Tabs.List>
                </Tabs.ListContainer>
              </Tabs>
              {(() => {
                const { text, n, goto, pair: pairs } = next(tournament);
                return (
                  <div className="next">
                    <span>{t(text, n)}</span>
                    {pairs ? <Btn variant="primary" disabled={busy} onClick={() => void pair()}>{t('pairNext', tournament.rounds.length + 1)}</Btn>
                      : goto && goto !== tab && <Btn variant="primary" onClick={() => setTab(goto)}>{t(goto)}</Btn>}
                  </div>
                );
              })()}
              {message && <p className="error" role="alert">{message}</p>}
              {unreported && <p className="error" role="alert">{t('cannotExportAdjourned', unreported.round + 1, boardNumber(tournament.rounds[unreported.round], unreported.board))}</p>}
              {notice && <p className="hint" role="status">{t(notice.key)} {notice.path}</p>}
              {(() => {
                const props = { t, index, tournament, run, exportFile, fail: setError };
                const csv = () => void make(index, tournament, t, language, [{ list: 'standings' }], 'csv')
                  .then((made) => saveMade(`${tournament.name}-${t('standings')}`, made))
                  .then((path) => { putOut(); setNotice({ key: 'saved', path }); setError(''); }, (e) => setError(String(e)));
                if (tab === 'players') return <Players key={index} {...props} only={only} onAll={() => setOnly(undefined)} onAbsences={(number) => setAbsent({ number })} />;
                if (tab === 'pairings') return <Rounds key={`${index}-${tournament.rounds.length}-${byHand}`} byHand={byHand > 0} {...props} onPair={() => void pair()} onForbid={() => setTab('settings')} onEnter={(round) => enterResults({ round, missing: false })} onPrint={openCenter} />;
                if (tab === 'standings') return <Standings key={index} {...props} language={language} onSettings={() => setTab('settings')} onPrint={openCenter} onCsv={csv} view={ranking} onView={setRanking} onCard={openCard} onGame={(round, board) => enterResults({ round: round - 1, missing: false, board })} />;
                if (tab === 'invite') return <Invite key={index} {...props} {...{ language }} />;
                if (tab === 'settings') return <Settings key={`${index}-${tournament.name}`} {...props} onDelete={() => void remove()} onImport={openFile} />;
                return <ScreenSettings {...props} {...{ registering, setRegistering }} />;
              })()}
            </>
          )}
        </div></div>
      </main>
      {ratings && tournament && <RatingWindow {...{ t, index, tournament }} open={ratings} onData={() => run('list')} onClose={() => setRatings(null)} />}
      {listing && tournament && <UndoList {...{ t, index, tournament }} onClose={() => setListing(false)} />}
      {entering && tournament && (
        <Entry {...{ t, index, tournament }} start={entering.start} onData={setAll} onClose={leaveEntry}
          onPair={() => void pair()} blocked={!!(gate || stuck)} />
      )}
      {absent && tournament && (
        <Absences {...{ t, index, tournament }} number={absent.number} onData={setAll} onClose={() => setAbsent(undefined)} />
      )}
      {card && tournament && card <= tournament.players.length && !center && (
        <PlayerCard {...{ t, index, tournament }} number={card} onNumber={turnCard} onClose={closeCard}
          onPrint={() => setCenter({ lists: TAB_LISTS.standings, list: 'playerCards', round: tournament.rounds.length, group: `player:${card}` })} />
      )}
      {center && center !== 'templates' && tournament && (
        <PrintCenter {...{ t, language, index, tournament }} ask={center} onClose={() => setCenter(undefined)} onOutput={printed} />
      )}
      {center === 'templates' && tournament && (
        <PrintTemplates {...{ t, language, index, tournament }} onClose={() => setCenter(undefined)} onOutput={printed} />
      )}
      {gate && tournament && (() => {
        const n = tournament.rounds.length;
        const then = (run?: () => void) => () => { setGate(undefined); run?.(); };
        const close: Choice = { label: t('close'), run: then() };
        if ('unchecked' in gate) {
          return <Ask title={t('nextPairing', n + 1)} body={t('unchecked', n, gate.unchecked)} choices={[
            { label: t('goVerify'), run: then(() => enterResults({ round: n - 1, missing: false })) },
            { label: t('pairAnyway'), run: then(() => void pair(true)) },
            { label: t('cancel'), run: then() },
          ]} />;
        }
        if ('presets' in gate) {
          return <Ask title={t('nextPairing', n + 1)} body={t('presetAsk', gate.presets)} choices={[
            { label: t('pairRound'), run: then(() => void pairNow()) },
            { label: t('cancel'), run: then() },
          ]} />;
        }
        if ('print' in gate) {
          return <Ask title={t('nextPairing', n + 1)} body={t('printFirst', n + 1, n)} choices={[
            { label: t('printBefore'), run: then(() => { setTab('standings'); setCenter({ lists: TAB_LISTS.standings, list: 'standings' }); }) },
            { label: t('pairAnyway'), run: then(() => { putOut(); void proceed(); }) },
            { label: t('cancel'), run: then() },
          ]} />;
        }
        if ('findings' in gate) {
          const { findings } = gate;
          return <PairChecks {...{ t, language, tournament, findings }} onBack={then()}
            onFix={(f) => then(() => {
              if (f.id === 'missing_result') enterResults({ round: f.round - 1, missing: true });
              else if (f.id === 'unknown_absence') setAbsent({ number: f.players[0] });
              else if (f.id === 'forbidden_conflict') setTab('settings');
              else if (f.id === 'unprinted_prev') { setTab('pairings'); setCenter({ lists: TAB_LISTS.pairings, list: 'pairings', round: f.round }); }
              else { setOnly(f.players); setTab('players'); }
            })()}
            onPair={then(() => {
              ignored.current = findings.filter((f) => f.level === 'warn').map((f) => say(f, t, tournament, language));
              void pair(false, true);
            })} />;
        }
        const { round, board } = gate.adjourned;
        const body = t('cannotPairAdjourned', round + 1, boardNumber(tournament.rounds[round], board), n + 1);
        return <Ask title={t('nextPairing', n + 1)} body={body}
          choices={[{ label: t('withKey', t('goEnter'), keyOf(loadBindings(), 'results')), run: then(() => enterResults({ round, missing: false })) }, close]} />;
      })()}
      {report && tournament && (
        <TrfExport t={t} {...report} onClose={() => setReport(undefined)}
          onGenerate={() => void run('generate_latin', { index }).then((ok) => { if (ok) checkReport(report.kind); })}
          onFix={() => { setReport(undefined); setTab('players'); }}
          onExport={(kind) => { setReport(undefined); save(kind); }} />
      )}
      {incoming && (
        <TrfImportDialog t={t} {...incoming} current={shown && { index, name: shown.name }}
          onClose={() => setIncoming(undefined)} onError={setError}
          onDone={(next, added) => {
            setIncoming(undefined);
            if (!added) return opened(next);
            setAll(next);
            setTab('players');
          }} />
      )}
      {stuck && tournament && (
        <Ask title={t('pairFailed')} body={t('pairFailedBody', stuck.says || t(stuck.code).replace(/[.。।]$/, ''))} choices={[
          { label: t('retry'), run: () => { setStuck(undefined); void pairNow(); } },
          { label: t('stuckByHand'), run: () => { setStuck(undefined); setError(''); setByHand((n) => n + 1); setTab('pairings'); } },
          { label: t('exportDiagnostics'), run: () => save('diagnostics') },
          { label: t('close'), run: () => setStuck(undefined) },
        ]} />
      )}
      {busy && <Working t={t} />}
    </div>
  );
}
