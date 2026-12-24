import { boardNumber } from '../lib/seats';
import { useEffect, useState } from 'react';
import { call, invoke, points, shownResult, type Tournament } from '../lib/api';
import { LANGUAGES, screenLanguage, translator } from '../lib/i18n';
import { loadPromo } from '../lib/promo';

const SECONDS = 10;
const ROW = 0.062; // share of the screen height one row takes

const picture = (svg: string) => `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
const rowsPerPage = () => Math.max(5, Math.floor((window.innerHeight * 0.68) / (window.innerHeight * ROW)));

/** What the hall sees: pairings and standings, turning pages on their own. */
export function Screen({ index }: { index: number }) {
  const [tournament, setTournament] = useState<Tournament>();
  const [tick, setTick] = useState(0);
  const [code, setCode] = useState('');
  const [shared, setShared] = useState('');
  // Followed on every refresh, so a change in settings reaches an open screen.
  const [language, setLanguage] = useState(screenLanguage);
  const t = translator(language);
  const promo = loadPromo(t('promoCaption'));

  useEffect(() => {
    const load = () => {
      setLanguage(screenLanguage());
      void call('list').then((all) => setTournament(all[index]));
      // Shown only while the arbiter shares this tournament on the local network.
      void invoke<string | null>('sharing', { index })
        .then((url) => (url ? invoke<string>('qr_code', { text: url }) : ''))
        .then(setShared);
    };
    load();
    const refresh = setInterval(load, 3000);
    const turn = setInterval(() => setTick((n) => n + 1), SECONDS * 1000);
    return () => { clearInterval(refresh); clearInterval(turn); };
  }, [index]);

  useEffect(() => {
    if (promo.show && promo.link) void invoke<string>('qr_code', { text: promo.link }).then(setCode, () => setCode(''));
    else setCode('');
  }, [promo.show, promo.link]);

  if (!tournament) return null;
  const name = (number: number) => tournament.players[number - 1].name;
  const round = tournament.rounds[tournament.rounds.length - 1];
  const size = rowsPerPage();
  const pagesOf = (length: number) => Math.ceil(length / size);
  // Players with a bye get a row too, so that everyone finds their name.
  const seats = round ? [
    ...round.boards.map((b, i) => [String(boardNumber(round, i)), name(b.white), b.result ? shownResult(b.result, t('adjournedMark')) : '–', name(b.black)]),
    ...round.byes.map((b) => ['—', name(b.player), t(b.kind === 'pairing' ? 'bye' : b.kind === 'half' ? 'byeHalf' : b.kind === 'full' ? 'byeFull' : 'byeZero'), '']),
  ] : [];
  const pairingPages = pagesOf(seats.length);
  const total = Math.max(1, pairingPages + pagesOf(tournament.standings.length));
  const page = tick % total;
  const pairing = page < pairingPages;
  const start = (pairing ? page : page - pairingPages) * size;
  return (
    <div className="screen" lang={language} dir={LANGUAGES[language].rtl ? 'rtl' : 'ltr'}>
      <header>
        <h1>{tournament.name}</h1>
        <h2>{pairing ? `${t('pairings')} · ${t('round', tournament.rounds.length)}` : t('standings')}</h2>
        <span>{page + 1} / {total}</span>
      </header>
      <table>
        {pairing && round ? (
          <>
            <thead><tr><th>{t('board')}</th><th>{t('white')}</th><th>{t('result')}</th><th>{t('black')}</th></tr></thead>
            <tbody>
              {seats.slice(start, start + size).map((cells) => (
                <tr key={cells[1]}>{cells.map((cell, i) => <td key={i}>{cell}</td>)}</tr>
              ))}
            </tbody>
          </>
        ) : (
          <>
            <thead><tr><th>{t('rank')}</th><th>{t('name')}</th><th>{t('rating')}</th><th>{t('points')}</th></tr></thead>
            <tbody>
              {tournament.standings.slice(start, start + size).map((s) => (
                <tr key={s.number}>
                  <td>{s.rank}</td><td>{name(s.number)}</td>
                  <td>{tournament.players[s.number - 1].rating ?? '—'}</td><td>{points(s.points)}</td>
                </tr>
              ))}
            </tbody>
          </>
        )}
      </table>
      {(code || shared) && (
        <footer>
          {shared && <><img alt="" src={picture(shared)} /><p>{t('shareCaption')}</p></>}
          {code && <><img alt="" src={picture(code)} /><p>{promo.caption}</p></>}
        </footer>
      )}
    </div>
  );
}
