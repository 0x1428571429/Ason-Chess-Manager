import { boardNumber } from './lib/seats';
import { sided } from './lib/sides';
import { withShownNames } from './lib/names';
import { AllGroups, groupsOf } from './views/AllGroups';
import { QualityExits } from './views/quality/Exits'; import { useEntry } from './views/quality/Entry';
import { RatingWindow, type Window as RatingView } from './views/rating/Panel';
import { PrintBar } from './views/PrintBar';
import { done, next, over, STEPS } from './lib/steps';
import { PairWindows } from './views/PairWindows';
import { Tabs } from '@heroui/react';
import { useCallback, useEffect, useEffectEvent, useRef, useState } from 'react';
import { decodeText } from './lib/text';
import { call, invoke, nextRoundNo, type PairOptions, type Tournament, type TrfCheck } from './lib/api';
import { TrfExport, TrfImportDialog, type ReportKind } from './components/TrfDialogs';
import { PrintCenter, type Ask as CenterAsk } from './views/PrintCenter';
import { PrintTemplates } from './views/PrintTemplates';
import { LISTS, make, save as saveMade, TAB_LISTS, type List } from './lib/print';
import { NewTournament } from './views/NewTournament';
import { OrganizeWindows, type Organizing } from './views/organize/Organizing';
import { LANGUAGES, initialLanguage, preference, translator, type Key, type Language } from './lib/i18n';
import { Prefs } from './views/Prefs';
import { actionOf, chordOf, keyOf, loadBindings } from './lib/shortcuts';
import { Absences } from './views/Absences';
import { GearIcon, PlusIcon, RedoIcon, SidebarIcon, UndoIcon } from './components/icons';
import { Players, Rounds, Standings } from './views/team/Tabs';
import { StatusBar } from './views/StatusBar';
import { markPrinted, pairingsKey } from './lib/cycle';
import { keepPairingTime } from './lib/timing';
import type { RankingView } from './views/Standings';
import { PlayerCard } from './views/PlayerCard';
import { Help, openHelp } from './views/Help';
import { Saved } from './views/Saved';
import { Settings } from './views/Settings';
import { Invite } from './views/Invite';
import { ScreenSettings } from './views/ScreenSettings';
import { PhoneSettings } from './views/PhoneSettings';
import { Btn } from './components/ui';
import { Entry } from './views/Entry';
import { UndoList } from './views/UndoList';
import { presetCount } from './lib/adjust';
import { firstAdjourned, pairingBlock } from './lib/entry';
import { minutesSinceBackup, type Finding } from './lib/checks';
import { PairGate, type Gate } from './views/PairGate';
import { unseen } from './lib/signup';
import { Drawers, ShelfButtons, type Drawer } from './views/shelf/Drawers';
import { Banners } from './views/shelf/Banners';
import { TournamentList } from './views/shelf/Sidebar';
import { useShelf } from './views/shelf/useShelf';
import { useSwitch } from './views/shelf/useSwitch';
import { Onboarding } from './views/extras/Onboarding';
import { SettingsExtras } from './views/extras/SettingsExtras';
import { OfficeButtons } from './views/office/Office'; import { ToolsMenu } from './views/checker/Tools';
import { change } from './lib/shelf';
import { firstLive, publishing, recentEvents } from './lib/shelfState';

const outputKey = (name: string) => `standingsOutput:${name}`;

type Tab = 'players' | 'pairings' | 'standings' | 'invite' | 'settings' | 'screen';

export function App() {
  const [language, setLanguage] = useState<Language>(initialLanguage);
  const [all, setAll] = useState<Tournament[]>([]);
  const [index, setIndex] = useState(0);
  const [tab, setTab] = useState<Tab>('players');
  const [allGroups, setAllGroups] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState<{ key: Key; path?: string }>();
  const [busy, setBusy] = useState(false);
  const [asking, setAsking] = useState(false);
  const options = useRef<PairOptions>(undefined);
  const [adding, setAdding] = useState(false);
  const [configuring, setConfiguring] = useState(false);
  const [collapsed, setCollapsed] = useState(false);
  // 历史与恢复, 赛事文件 or the recycle bin.
  const [drawer, setDrawer] = useState<Drawer>();
  const [organizing, setOrganizing] = useState<Organizing>();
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
  const tournament = all[index];
  const t = sided(translator(language), tournament?.discipline, language);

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
    if (!entering && (tab !== 'players' || !registering)) return;
    const timer = setInterval(() => void call('list').then(setAll, () => {}), entering ? 2000 : 4000);
    return () => clearInterval(timer);
  }, [tab, registering, entering]);

  useEffect(() => {
    document.documentElement.lang = language;
    document.documentElement.dir = LANGUAGES[language].rtl ? 'rtl' : 'ltr';
  }, [language]);

  const entry = useEntry(run);
  const [guard, setGuard] = useState<'pairing' | ReportKind>();
  const shelf = useShelf({ t, index, tournament, setAll, fail: setError });
  const step = useCallback(async (command: 'undo' | 'redo') => {
    const next = await shelf.step(command);
    if (!next) return;
    if (next.length !== all.length) {
      setIndex((current) => Math.max(0, Math.min(current, next.length - 1)));
      setRegistering(false);
    }
    // Forms keep what was typed into them; these start over from the data.
    if (next.length !== all.length || tab === 'settings' || tab === 'invite') setEpoch((n) => n + 1);
  }, [shelf.step, all.length, tab]);

  // The warnings passed over on the way to this round, for its log.
  const ignored = useRef<string[]>([]);
  const pairNow = useCallback(async () => {
    setBusy(true);
    // Let the bar reach the screen first: the web demo pairs on this thread.
    await new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
    try {
      const begun = performance.now();
      const paired = await call('pair', { index, ignored: ignored.current, at: new Date().toLocaleString(), options: options.current });
      keepPairingTime(paired[index].name, paired[index].rounds.length, performance.now() - begun);
      setAll(paired);
      setError('');
      setTab('pairings');
    } catch (reason) {
      if (reason === 'pairingStopped') return setBusy(false); // the arbiter's own choice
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
    // The rest of a part-paired round (S10, 2.3) was checked when its top was paired.
    if (tournament.rounds.at(-1)?.partial) return pairNow();
    const held = pairingBlock(tournament.rounds);
    if (held && 'adjourned' in held) { setGate(held); return; }
    if (!anyway && !past) {
      ignored.current = [];
      const over = tournament.system === 'swiss' && tournament.rounds.length >= tournament.roundsPlanned;
      const printed = localStorage.getItem(pairingsKey(tournament.name)) === String(tournament.rounds.length);
      const findings = over && !held ? [] : await invoke<Finding[]>('checks', { index, known: { printed, backupMinutes: await minutesSinceBackup() } });
      if (findings.some((f) => f.level !== 'info') || (findings.length && preference('showChecks') === '1')) { setGate({ findings }); return; }
    }
    const unchecked = !anyway && preference('requireCheck') === '1'
      ? (tournament.rounds.at(-1)?.boards.filter((b) => b.result !== 'adjourned' && b.verified !== true).length ?? 0)
      : 0;
    if (unchecked) setGate({ unchecked });
    else if (unseen(tournament)) setGate({ unseen: unseen(tournament) });
    else if (tournament.rounds.length && localStorage.getItem(outputKey(tournament.name)) !== String(tournament.rounds.length)) setGate({ print: true });
    else await proceed();
  }, [tournament, index, proceed, pairNow]);

  // A Swiss round is asked about first; a round robin has nothing to ask.
  const askNow = useCallback(() => (options.current = undefined, tournament?.system === 'swiss' && !tournament.teams && !tournament.cancelled && !pairingBlock(tournament.rounds.filter((r) => !r.partial)) ? setAsking(true) : void pair()), [tournament, pair]);
  // P09: a round beyond the plan is asked about before anything else.
  const ask = useCallback(() => setGuard('pairing'), []);

  const enterResults = useCallback((start?: { round: number; missing: boolean; board?: number }) => {
    if (!tournament?.rounds.length || tournament.seats) { setError(tournament?.seats ? 'seatsBroken' : 'noRoundsYet'); return; }
    setError('');
    setEntering({ start });
  }, [tournament]);
  // What was asked for on the way out runs after the new results have arrived.
  const [listing, setListing] = useState(false);
  const [after, setAfter] = useState<'standings' | 'pair'>();
  const leaveEntry = useCallback((next?: 'standings' | 'pair') => { setEntering(undefined); setAfter(next); }, []);
  const followUp = useEffectEvent((next: 'standings' | 'pair') => {
    setAfter(undefined);
    if (next === 'pair') ask();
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
    if (kind === 'trf16' || kind === 'trf26') return setGuard(kind);
    // A list of players with contact details is chosen field by field (S11).
    if (kind === 'players') return setCenter({ lists: LISTS, list: 'startingList', output: 'csv' });
    if (kind === 'standings' || kind === 'page') putOut();
    if (kind === 'page') publishing(tournament.id);
    save(kind);
  };

  /** The lists of the tab on screen, or every list there is. */
  const openCenter = useCallback((list?: List, round?: number, group?: string) => {
    const here = tab === 'players' || tab === 'pairings' || tab === 'standings' ? TAB_LISTS[tab] : undefined;
    const lists: readonly List[] = here && (!list || (here as List[]).includes(list)) ? here : LISTS;
    setPrintMenu(false);
    setCenter({ lists, list: list ?? lists[0], round, group });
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
    if (lists.includes('standings') || lists.includes('crossTable')) putOut();
    if (tournament) void markPrinted(index, tournament, lists, rounds).then((next) => { if (next) setAll(next); });
  }, [index, putOut, tournament]);

  // The shortcuts arbiters know: F5 ranking, F6 pair, F7 results.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // The app prints its own lists, never a picture of its window.
      if (actionOf(loadBindings(), chordOf(event)) === 'print') event.preventDefault();
      // The result window, the questions and the PGN windows have their own keys.
      if (drawer || organizing || listing || entering || gate || asking || absent || report || incoming || stuck || center || card || document.querySelector('.pgn-dialog[open]')) return;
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
      else if (action === 'pair') ask();
      else if (action === 'results') enterResults();
      else if (action === 'absences') { if (tournament.players.length) setAbsent({}); }
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [drawer, organizing, tournament, ask, asking, step, listing, entering, gate, absent, center, enterResults, openCenter, openCard, card, report, incoming, stuck]);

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
    try {
      const next = await change({ trash: { index } });
      setAll(next);
      setIndex(firstLive(next));
    } catch (reason) {
      setError(String(reason));
      return;
    }
    setTab('players');
    setRegistering(false);
    setNotice(undefined);
    setEpoch((n) => n + 1);
  };
  // The one message here that names a key.
  const message = error && (error in LANGUAGES.en.text ? t(error as Key, error === 'noRoundsYet' ? keyOf(loadBindings(), 'pair') : undefined) : error);

  const empty = all.every((item) => item.trashed);
  const shown = configuring || adding || empty || tournament?.trashed ? undefined : tournament;
  const show = (i: number) => { setIndex(i); setAdding(false); setConfiguring(false); setError(''); setNotice(undefined); };
  const go = useSwitch({ all, index, tab, setTab, setIndex, show });
  const toggle = (
    <Btn variant="ghost" className="icon" label={t('sidebar')} onClick={() => setCollapsed(!collapsed)}><SidebarIcon /></Btn>
  );

  return (
    <div className={collapsed ? 'layout collapsed' : 'layout'}>
      <aside inert={!!(listing || entering || gate || asking || report || incoming || stuck || center || card)}>
        <div className="side-top" data-tauri-drag-region>{toggle}</div>
        <Btn variant="ghost" className={adding && !configuring ? 'row current' : 'row'} onClick={() => { setAdding(true); setConfiguring(false); }}>
          <PlusIcon />{t('newTournament')}
        </Btn>
        <TournamentList t={t} all={all} current={shown ? index : undefined} recent={recentEvents()} onShow={go} onBin={() => setDrawer('bin')}>
          <Btn variant="ghost" className="row" onClick={() => setDrawer('files')}>{t('fileMenu')}</Btn>
          <Btn variant="ghost" className={configuring ? 'row current' : 'row'} onClick={() => setConfiguring(true)}>
            <GearIcon />{t('appSettings')}
          </Btn>
        </TournamentList>
      </aside>
      <main onClickCapture={(e) => { const row = (e.target as Element).closest<HTMLElement>('[data-player]'); if (row) pointed.current = Number(row.dataset.player); }} inert={!!(listing || entering || gate || asking || report || incoming || stuck || center || card)}>
        <header className="topbar" data-tauri-drag-region>
          {collapsed && toggle}
          <h1 data-tauri-drag-region>{shown?.name ?? 'Ason Chess Manager'}</h1>
          {shown?.cancelled && <span className="badge">{t('cancelledBadge')}</span>}
          {shown && (
            <>
              <Btn variant="ghost" className="icon" label={t('undo')} onClick={() => void step('undo')}><UndoIcon /></Btn>
              <Btn variant="ghost" className="icon" label={t('redo')} onClick={() => void step('redo')}><RedoIcon /></Btn>
              <Btn variant="ghost" onClick={() => setListing(true)}>{t('undoList')}</Btn>
              <ShelfButtons t={t} index={index} tournament={shown} onOpen={setDrawer} onData={setAll} fail={setError} />
              <OfficeButtons key={shown.id} t={t} index={index} tournament={shown} onData={setAll} exportFile={exportFile} onSettings={() => setTab('settings')} fail={setError}
                onGo={(to, players) => { setOnly(players); setTab(to); }} onRatings={() => setRatings('update')} />
              <Btn variant="ghost" onClick={() => setOrganizing('saveTemplate')}>{t('saveAsTemplate')}</Btn>
              <Btn variant="ghost" onClick={() => setCenter({ lists: LISTS, list: 'startingList' })}>{t('allLists')}</Btn>
              {!over(shown) && !next(shown).pair && (
                <Btn disabled={busy || shown.cancelled || shown.archived} onClick={ask}>{t('pairNext', nextRoundNo(shown))}</Btn>
              )}
            </>
          )}
          <ToolsMenu {...{ t, language, index }} tournament={shown} onData={setAll} onOpened={opened} /><Btn variant="ghost" aria-keyshortcuts="F1" onClick={() => openHelp()}>?</Btn></header>
        <Onboarding {...{ t, language, tab }} tournament={shown} printing={!!center || printMenu} onLanguage={() => setLanguage(initialLanguage())} onOpened={opened} fail={setError} />
        <Banners t={t} index={index} tournament={shown} status={shelf.status} said={shelf.said} redoKey={keyOf(loadBindings(), 'redo')}
          onRedo={() => void step('redo')} onData={setAll} onSettings={() => setConfiguring(true)} fail={setError} />
        <div className="content"><div className="page" key={epoch}>
          {configuring ? <Prefs t={t} onChange={() => setLanguage(initialLanguage())} /> : adding || empty ? (
            <>
              {message && <p className="error" role="alert">{message}</p>}
              <NewTournament {...{ t, language }} tournaments={all} onCreated={opened} onOpenFile={openFile} fail={setError}
                onClose={empty ? undefined : () => setAdding(false)} />
            </>
          ) : tournament && (
            <>
              <PrintBar {...{ t, tab, tournament, listsMenu, setListsMenu, printMenu, setPrintMenu, openCard, showRanking, openCenter, setCenter, setRatings }} />
              <QualityExits {...{ t, index, tournament, tab, entry, guard }} onData={setAll} fail={setError} undo={() => void step('undo')}
                go={(to, players) => { setOnly(players); setTab(to); }} ratings={() => setRatings('update')}
                pair={() => { setGuard(undefined); askNow(); }} report={(kind) => { setGuard(undefined); checkReport(kind); }} cancel={() => setGuard(undefined)} />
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
                    {pairs ? <Btn variant="primary" disabled={busy} onClick={ask}>{t('pairNext', nextRoundNo(tournament))}</Btn>
                      : goto && goto !== tab && <Btn variant="primary" onClick={() => setTab(goto)}>{t(goto)}</Btn>}
                  </div>
                );
              })()}
              {message && <p className="error" role="alert">{message}</p>}
              {unreported && <p className="error" role="alert">{t('cannotExportAdjourned', unreported.round + 1, boardNumber(tournament.rounds[unreported.round], unreported.board))}</p>}
              {notice && <p className="hint" role="status">{t(notice.key)} {notice.path}</p>}
              {(() => {
                const props = { t, index, tournament, run: entry.save, exportFile, fail: setError };
                const csv = () => void make(index, tournament, t, language, [{ list: 'standings' }], 'csv')
                  .then((made) => saveMade(`${tournament.name}-${t('standings')}`, made))
                  .then((path) => { putOut(); setNotice({ key: 'saved', path }); setError(''); }, (e) => setError(String(e)));
                if (tab === 'players') return <Players key={index} {...props} only={only} onAll={() => setOnly(undefined)} onAbsences={(number) => setAbsent({ number })} />;
                // S33: pairings and standings read the names as the screen's language does.
                const seen = { ...props, tournament: withShownNames(tournament, language) };
                const grouped = groupsOf(all, index).length > 1;
                const toggle = grouped && <label className="check"><input type="checkbox" checked={allGroups} onChange={(e) => setAllGroups(e.target.checked)} />{t('allGroups')}</label>;
                if (tab === 'pairings' && grouped && allGroups) return <>{toggle}<AllGroups {...{ t, all, language, run }} at={index} onOpen={(to) => { setAllGroups(false); setIndex(to); }} /></>;
                if (tab === 'pairings') return <>{toggle}<Rounds key={`${index}-${tournament.rounds.length}-${byHand}`} byHand={byHand > 0} {...seen} onPair={ask} onForbid={() => setTab('settings')} onCheckIn={() => setTab('players')} onAbsences={() => setAbsent({})} onEnter={(round) => enterResults({ round, missing: false })} onPrint={openCenter} /></>;
                if (tab === 'standings') return <Standings key={index} {...seen} language={language} onSettings={() => setTab('settings')} onPrint={openCenter} onCsv={csv} view={ranking} onView={setRanking} onCard={openCard} onGame={(round, board) => enterResults({ round: round - 1, missing: false, board })} />;
                if (tab === 'invite') return <Invite key={index} {...props} {...{ language }} />;
                if (tab === 'settings') return <><Settings key={`${index}-${tournament.name}`} {...props} onDelete={() => void remove()} onImport={openFile} onKeepTemplate={() => setOrganizing('saveTemplate')} /><PhoneSettings key={`phone-${index}`} {...props} /><SettingsExtras key={`extras-${index}`} {...props} language={language} onData={setAll} /></>;
                return <ScreenSettings {...props} {...{ registering, setRegistering }} />;
              })()}
            </>
          )}
        </div></div>
        {tournament && <StatusBar {...{ t, index, tournament }} go={{ pair: ask, results: () => enterResults(), print: () => openCenter(), standings: () => setTab('standings'), players: () => setTab('players') }} />}
      </main>
      <Saved t={t} />
      <Help {...{ t, language, index, tournament }} onData={setAll} tab={tournament && !adding && !configuring ? tab : undefined} onGo={setTab} />
      {ratings && tournament && <RatingWindow {...{ t, index, tournament }} open={ratings} onData={() => run('list')} onClose={() => setRatings(null)} />}
      {listing && tournament && <UndoList {...{ t, index, tournament }} onClose={() => setListing(false)} />}
      <OrganizeWindows {...{ t, all, index, onOpened: opened }} open={organizing} onData={setAll} onClose={() => setOrganizing(undefined)} onSaved={() => { setOrganizing(undefined); setError(''); setNotice({ key: 'templateSaved' }); }} />
      <Drawers {...{ t, all, index }} onOrganize={(next) => { setDrawer(undefined); setOrganizing(next); }} open={drawer} tournament={shown} readOnly={shelf.readOnly} onData={setAll} onOpened={opened} onClose={() => setDrawer(undefined)} />
      {entering && tournament && (
        <Entry {...{ t, index, tournament }} start={entering.start} onData={setAll} onClose={leaveEntry}
          onPair={ask} blocked={!!(gate || asking || stuck)} />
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
      {gate && tournament && (
        <PairGate {...{ t, index, options, language, tournament, gate, ignored, setGate, pair, pairNow, proceed, putOut, enterResults, setTab, setCenter, setAbsent, setOnly }} />
      )}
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
      {tournament && <PairWindows {...{ t, index, tournament, asking, stuck, busy, options, run, pair, pairNow, setAsking, setStuck }}
        byHand={() => { setError(''); setByHand((n) => n + 1); setTab('pairings'); }} exportDiagnostics={() => save('diagnostics')} />}
    </div>
  );
}
