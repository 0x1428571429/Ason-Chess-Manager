// S29: the pages of the hall's screen, for the desktop window and the network page.
import { useEffect, useState } from 'react';
import { LANGUAGES, translator, type Language } from '../../lib/i18n';
import { playlistOf, remaining, screens, type LiveBoard, type PageKind, type Person, type Settings, type ShowData } from '../../lib/show';
import './show.css';

const SHOWN: Record<string, string> = { whiteWins: '1 – 0', draw: '½ – ½', blackWins: '0 – 1', whiteForfeitWin: '+ – −', blackForfeitWin: '− – +', doubleForfeit: '− – −' };
/** Share of the screen's height a row takes, by size of text. */
const ROW = { standard: 0.05, large: 0.062, xlarge: 0.075 };
const points = (p: number) => (Number.isInteger(p) ? String(p) : `${Math.floor(p) || ''}½`);
const picture = (svg: string) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;

export interface ShowProps {
  data: ShowData;
  settings: Settings;
  language: Language;
  live?: { boards: LiveBoard[]; connected: boolean };
  /** QR codes under every page, as SVG, each with what it is for. */
  footer?: { code: string; caption: string }[];
  /** QR code of the check-in page, as SVG. */
  checkin?: string;
  paused?: boolean;
  /** Counts the arbiter's presses of "next". */
  skip?: number;
}

export function Show({ data, settings, language, live, checkin, footer = [], paused = false, skip = 0 }: ShowProps) {
  const t = translator(language);
  const [at, setAt] = useState(0);
  const [now, setNow] = useState(() => new Date());
  const per = Math.max(3, Math.floor((window.innerHeight * 0.7) / (window.innerHeight * ROW[settings.font])));
  const length: Record<PageKind, number> = {
    pairings: data.games.length + data.sitting.length, finder: Math.ceil(data.seats.length / 3), standings: data.standings.length,
    results: data.games.filter((g) => g.result).length, live: (live?.boards.length ?? 0) * 2, sponsors: settings.sponsors.length * per,
    countdown: 1, notice: 1, checkin: 1,
  };
  // A page with nothing to say is left out.
  const listed = playlistOf(settings, data).filter((s) => !(
    (s.page === 'live' && !live?.boards.length) || (s.page === 'checkin' && !checkin) || (s.page === 'sponsors' && !settings.sponsors.length)
    || (s.page === 'notice' && !settings.announcement) || (s.page === 'countdown' && !settings.startTime)));
  const all = screens(listed, (page) => length[page], per);
  const current = all.length ? all[(at + skip) % all.length] : undefined;
  const seconds = current?.seconds ?? 0;

  useEffect(() => {
    const timer = setInterval(() => setNow(new Date()), 250);
    return () => clearInterval(timer);
  }, []);
  useEffect(() => {
    if (paused || !seconds) return;
    const timer = setTimeout(() => setAt((n) => n + 1), seconds * 1000);
    return () => clearTimeout(timer);
  }, [at, skip, seconds, paused]);

  const from = (current?.part ?? 0) * per;
  const person = (p: Person) => <>{p.name}{p.rating !== null && <small> {p.rating}</small>}{p.unit !== null && <small> {p.unit}</small>}{p.id !== null && <small> #{p.id}</small>}</>;
  const left = remaining(settings.startTime, now);
  const next = data.coming ?? (data.round ?? 0) + 1;
  const title: Record<PageKind, string> = {
    pairings: t('pairings'), finder: t('shFinder'), standings: t('standings'), countdown: t('shCountdown'), notice: t('shNotice'),
    checkin: t('shCheckin'), live: t('shLive'), sponsors: t('shSponsors'), results: t('shResults'),
  };
  const coming = data.coming !== null && <p className="show-big">{t('shComing', data.coming)}</p>;

  const body = (page: PageKind) => {
    if (coming && (page === 'pairings' || page === 'finder' || page === 'results')) return coming;
    if (page === 'pairings') {
      const rows = [
        ...data.games.map((g) => (
          <tr key={g.board}><td>{g.board}</td><td>{person(g.white)}</td><td>{points(g.points[0])}</td><td>{g.result ? SHOWN[g.result] ?? '' : '–'}</td><td>{points(g.points[1])}</td><td>{person(g.black)}</td></tr>
        )),
        ...data.sitting.map((s) => <tr key={s.player.name}><td>—</td><td>{person(s.player)}</td><td colSpan={4}>{t(s.kind === 'pairing' ? 'bye' : s.kind === 'half' ? 'byeHalf' : s.kind === 'full' ? 'byeFull' : 'byeZero')}</td></tr>),
      ];
      return <table><thead><tr><th>{t('board')}</th><th>{t('white')}</th><th>{t('points')}</th><th /><th>{t('points')}</th><th>{t('black')}</th></tr></thead><tbody>{rows.slice(from, from + per)}</tbody></table>;
    }
    if (page === 'finder') {
      return (
        <ul className="finder">
          {data.seats.slice(from * 3, (from + per) * 3).map((s) => <li key={s.name}><span>{s.name}</span><b>{s.board === null ? '—' : `${s.board} ${t(s.white ? 'white' : 'black')}`}</b></li>)}
        </ul>
      );
    }
    if (page === 'standings') {
      const tie = data.standings.some((s) => s.tie_break !== null);
      return (
        <table><thead><tr><th>{t('rank')}</th><th>{t('name')}</th><th>{t('points')}</th>{tie && <th>{t('shTie')}</th>}</tr></thead>
          <tbody>{data.standings.slice(from, from + per).map((s) => <tr key={`${s.rank} ${s.player.name}`}><td>{s.rank}</td><td>{person(s.player)}</td><td>{points(s.points)}</td>{tie && <td>{s.tie_break}</td>}</tr>)}</tbody>
        </table>
      );
    }
    if (page === 'results') {
      return (
        <table><tbody>{data.games.filter((g) => g.result).slice(from, from + per).map((g) => <tr key={g.board}><td>{g.board}</td><td>{person(g.white)}</td><td>{SHOWN[g.result!] ?? ''}</td><td>{person(g.black)}</td></tr>)}</tbody></table>
      );
    }
    if (page === 'countdown') {
      return <p className="show-big">{t('shStartsAt', next, settings.startTime)}{left && <strong>{t('shRemaining', left)}</strong>}</p>;
    }
    if (page === 'notice') return <div className="notice"><p>{settings.announcement}</p></div>;
    if (page === 'checkin') return <p className="show-big">{checkin && <img alt="" src={picture(checkin)} />}{t('shCheckin')}</p>;
    if (page === 'sponsors') return <p className="show-big"><img alt="" src={settings.sponsors[(current?.part ?? 0) % settings.sponsors.length]} /></p>;
    return (
      <div className="live">
        {live?.boards.slice((current?.part ?? 0) * Math.ceil(per / 2), ((current?.part ?? 0) + 1) * Math.ceil(per / 2)).map((b) => (
          <article key={b.id} data-live={b.id}>
            <h3>{t('board')} {b.board}</h3>
            <p><span>{b.white}</span><time>{b.whiteClock}</time></p>
            <p><span>{b.black}</span><time>{b.blackClock}</time></p>
            <p><b>{b.result ? SHOWN[b.result] : b.lastMove}</b>{(!live.connected || !b.found) && <em>{t('shLost')}</em>}</p>
          </article>
        ))}
      </div>
    );
  };

  return (
    <div className={`show show-${settings.theme} show-${settings.font}`} lang={language} dir={LANGUAGES[language].rtl ? 'rtl' : 'ltr'} data-page={current?.page}>
      <header>
        <h1>{data.event}</h1>
        {current && <h2>{title[current.page]}{data.round !== null && ` · ${t('round', data.round)}`}</h2>}
        {current && <span data-count>{((at + skip) % all.length) + 1} / {all.length}</span>}
      </header>
      {current ? body(current.page) : coming}
      {footer.length > 0 && <footer>{footer.map((f) => <span key={f.caption}><img alt="" src={picture(f.code)} /><p>{f.caption}</p></span>)}</footer>}
    </div>
  );
}
