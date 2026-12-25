// The page a helper opens from the chief arbiter's invitation link (S31), on the
// same local network. It asks the desktop every second, and keeps what is
// entered while it cannot be reached.
import { StrictMode, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { isRtl, resolveLanguage, type Language } from '../src/lib/languages';
import { ar } from '../src/locales/memberPage/ar';
import { de } from '../src/locales/memberPage/de';
import { en } from '../src/locales/memberPage/en';
import { es } from '../src/locales/memberPage/es';
import { fr } from '../src/locales/memberPage/fr';
import { hi } from '../src/locales/memberPage/hi';
import { ru } from '../src/locales/memberPage/ru';
import { zh } from '../src/locales/memberPage/zh';
import { zhHant } from '../src/locales/memberPage/zh-Hant';
import { SHOWN, type Result } from '../pages/phone/server';
import './page.css';

type Words = typeof en.memberPage;
const WORDS: Record<Language, Words> = { en: en.memberPage, zh: zh.memberPage, 'zh-Hant': zhHant.memberPage, es: es.memberPage, ru: ru.memberPage, de: de.memberPage, fr: fr.memberPage, ar: ar.memberPage, hi: hi.memberPage };

interface Game { board: number; white: string; black: string; result: Result | null; mine: boolean }
interface View { event: string; name: string; role: 'deputy' | 'reviewer' | 'registrar' | 'viewer' | 'chief'; round: number; boards: Game[]; results: boolean }
interface Entry { round: number; board: number; result: Result }

/** The server's reason, or "offline" when it was not reached. */
class Refused extends Error {}

async function ask<T>(path: string, body: unknown): Promise<T> {
  let response: Response;
  try {
    // Short: the page says within three seconds that it has lost the desktop.
    response = await fetch(path, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body), signal: AbortSignal.timeout(2000) });
  } catch {
    throw new Refused('offline');
  }
  const answer = await response.json().catch(() => null) as { error?: string } | null;
  if (!response.ok) throw new Refused(answer?.error ?? 'offline');
  return answer as T;
}

const invite = location.hash.slice(1);
const kept = (name: string) => `ason-member-${name}:${invite}`;
const queue = () => JSON.parse(localStorage.getItem(kept('queue')) ?? '[]') as Entry[];
const keep = (entries: Entry[]) => localStorage.setItem(kept('queue'), JSON.stringify(entries));
const same = (a: Entry) => (b: Entry) => a.round === b.round && a.board === b.board;

function Member() {
  const lang = resolveLanguage(new URLSearchParams(location.search).get('lang') ?? navigator.language);
  const words = WORDS[lang];
  const say = (key: keyof Words, values: Record<string, string | number> = {}) => words[key].replace(/\{(\w+)\}/g, (_, name) => String(values[name]));
  const [view, setView] = useState<View>();
  const [trouble, setTrouble] = useState('');
  const [waiting, setWaiting] = useState(queue);
  const [pending, setPending] = useState<number[]>([]);
  const [lost, setLost] = useState<number>();
  const busy = useRef(false);

  async function turn() {
    if (busy.current) return;
    busy.current = true;
    try {
      let key = localStorage.getItem(kept('key'));
      if (!key) {
        key = (await ask<{ key: string }>('/team/join', { invite })).key;
        localStorage.setItem(kept('key'), key);
      }
      for (const entry of queue()) {
        try {
          const { answer } = await ask<{ answer: string }>('/team/apply', { key, request: { do: 'result', ...entry } });
          if (answer === 'pending') setPending((all) => [...all, entry.board]);
        } catch (e) {
          const why = (e as Error).message;
          // Kept for another try; anything else is an answer about this entry.
          if (why === 'offline' || why === 'busy') throw e;
          setLost(entry.board);
        }
        keep(queue().filter((other) => !(same(entry)(other) && other.result === entry.result)));
        setWaiting(queue());
      }
      setView(await ask<View>('/team/apply', { key, request: { do: 'look' } }));
      setTrouble('');
    } catch (e) {
      setTrouble((e as Error).message);
    } finally {
      busy.current = false;
    }
  }
  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = isRtl(lang) ? 'rtl' : 'ltr';
    void turn();
    const timer = setInterval(() => void turn(), 1000);
    return () => clearInterval(timer);
  }, []);

  function enter(board: number, result: Result) {
    const entry = { round: view!.round, board, result };
    keep([...queue().filter((other) => !same(entry)(other)), entry]);
    setWaiting(queue());
    setLost(undefined);
    void turn();
  }

  const message = trouble === 'offline' || trouble === 'busy' ? say('offline') : trouble === 'inviteExpired' ? say('expired') : trouble === 'collabOff' ? say('closed') : trouble ? say('refused') : '';
  return (
    <>
      <h1>{view ? view.event : say('title')}</h1>
      {message && <p className="offline" role="status">{message}</p>}
      {view && (
        <>
          <p>{say('you', { name: view.name })}{view.role !== 'chief' && ` · ${say(view.role)}`}</p>
          <p>{view.round ? say('round', { n: view.round }) : say('noRound')}</p>
          {lost !== undefined && <p role="alert">{say('failed', { n: lost })}</p>}
          <ul>
            {view.boards.map((game) => {
              const unsent = waiting.find((e) => e.round === view.round && e.board === game.board);
              const shown = unsent?.result ?? game.result;
              return (
                <li key={game.board}>
                  <b>{say('board', { n: game.board })}</b>
                  <span>{game.white} – {game.black}</span>
                  {view.results && game.mine ? (
                    <select aria-label={say('result', { n: game.board })} value={shown ?? ''} onChange={(e) => enter(game.board, e.target.value as Result)}>
                      <option value="" disabled>{say('none')}</option>
                      {(Object.keys(SHOWN) as Result[]).map((r) => <option key={r} value={r}>{SHOWN[r]}</option>)}
                    </select>
                  ) : <span>{shown ? SHOWN[shown] : ''}</span>}
                  {unsent ? <small>{say('waiting')}</small> : pending.includes(game.board) && <small>{say('pending')}</small>}
                </li>
              );
            })}
          </ul>
        </>
      )}
    </>
  );
}

createRoot(document.getElementById('root')!).render(<StrictMode><Member /></StrictMode>);
