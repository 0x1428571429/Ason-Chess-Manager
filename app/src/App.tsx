import { done, next, over, STEPS } from './lib/steps';
import { Working } from './components/Working';
import { Tabs } from '@heroui/react';
import { useCallback, useEffect, useState } from 'react';
import { call, invoke, type Tournament } from './lib/api';
import { NewTournament } from './views/NewTournament';
import { fromTournament, savedTemplates, storeTemplates } from './lib/templates';
import { LANGUAGES, initialLanguage, translator, type Key, type Language } from './lib/i18n';
import { Prefs } from './views/Prefs';
import { GearIcon, PlusIcon, RedoIcon, SidebarIcon, UndoIcon } from './components/icons';
import { Players } from './views/Players';
import { Rounds } from './views/Rounds';
import { Standings } from './views/Standings';
import { Settings } from './views/Settings';
import { Invite } from './views/Invite';
import { ScreenSettings } from './views/ScreenSettings';
import { Btn } from './components/ui';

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

  const pair = useCallback(async () => {
    setBusy(true);
    // Let the bar reach the screen first: the web demo pairs on this thread.
    await new Promise((done) => requestAnimationFrame(() => setTimeout(done)));
    if (await run('pair', { index })) setTab('pairings');
    else setTab((current) => (current === 'players' ? 'pairings' : current));
    setBusy(false);
  }, [run, index]);

  const exportFile = (kind: string) => {
    invoke<string>('export', { index, kind }).then(
      (path) => { setNotice({ key: 'saved', path }); setError(''); },
      (reason) => setError(String(reason)),
    );
  };

  // The shortcuts arbiters know: F5 ranking, F6 pair, F7 results.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      // The desktop's own shortcut for settings.
      if (event.key === ',' && (event.metaKey || event.ctrlKey)) { setConfiguring(true); event.preventDefault(); return; }
      const key = event.key.toLowerCase();
      if ((event.metaKey || event.ctrlKey) && (key === 'z' || key === 'y')) {
        // Text being typed keeps the field's own undo.
        const at = event.target;
        if (at instanceof Element && at.matches('textarea, input:not([type=checkbox]):not([type=radio])')) return;
        void step(key === 'y' || event.shiftKey ? 'redo' : 'undo');
        event.preventDefault();
        return;
      }
      if (!tournament) return;
      if (event.key === 'F5') setTab('standings');
      else if (event.key === 'F6') void pair();
      else if (event.key === 'F7') setTab('pairings');
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [tournament, pair, step]);

  const openFile = (file: File) => void file.text().then((text) => run('import_tournament', { text })).then(opened);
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

  const message = error && (error in LANGUAGES.en.text ? t(error as Key) : error);

  const shown = configuring ? undefined : adding || !all.length ? undefined : tournament;
  const show = (i: number) => { setIndex(i); setAdding(false); setConfiguring(false); setError(''); setNotice(undefined); };
  const toggle = (
    <Btn variant="ghost" className="icon" label={t('sidebar')} onClick={() => setCollapsed(!collapsed)}><SidebarIcon /></Btn>
  );

  return (
    <div className={collapsed ? 'layout collapsed' : 'layout'}>
      <aside>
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
      <main>
        <header className="topbar" data-tauri-drag-region>
          {collapsed && toggle}
          <h1 data-tauri-drag-region>{shown?.name ?? 'Open Pairing'}</h1>
          {shown?.cancelled && <span className="badge">{t('cancelledBadge')}</span>}
          {shown && (
            <>
              <Btn variant="ghost" className="icon" label={t('undo')} onClick={() => void step('undo')}><UndoIcon /></Btn>
              <Btn variant="ghost" className="icon" label={t('redo')} onClick={() => void step('redo')}><RedoIcon /></Btn>
              <Btn variant="ghost" onClick={keepTemplate}>{t('saveAsTemplate')}</Btn>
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
              {notice && <p className="hint" role="status">{t(notice.key)} {notice.path}</p>}
              {(() => {
                const props = { t, index, tournament, run, exportFile, fail: setError };
                if (tab === 'players') return <Players key={index} {...props} />;
                if (tab === 'pairings') return <Rounds key={`${index}-${tournament.rounds.length}`} {...props} />;
                if (tab === 'standings') return <Standings key={index} {...props} />;
                if (tab === 'invite') return <Invite key={index} {...props} {...{ language }} />;
                if (tab === 'settings') return <Settings key={`${index}-${tournament.name}`} {...props} onDelete={() => void remove()} />;
                return <ScreenSettings {...props} {...{ registering, setRegistering }} />;
              })()}
            </>
          )}
        </div></div>
      </main>
      {busy && <Working t={t} />}
    </div>
  );
}
