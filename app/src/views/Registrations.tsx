import type { ViewProps } from './Players';
import { Btn } from '../components/ui';

/** Players who registered and wait for the arbiter. */
export function Registrations({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  if (!tournament.registrations.length) return null;
  const decide = (place: number, accept: boolean) => void run('decide_registration', { index, place, accept });
  return (
    <section className="registrations">
      <h2>{t('registrations')} · {tournament.registrations.length}</h2>
      <table>
        <tbody>
          {tournament.registrations.map((player, place) => (
            <tr key={place}>
              <td>{player.title && <b className="title">{player.title}</b>}{player.name}</td>
              <td>{player.rating ?? '—'}</td><td>{player.fideId ?? ''}</td><td>{player.federation}</td>
              <td>{player.club}</td><td>{player.birth}</td><td><code>{player.reference}</code></td><td>{[player.contact, ...Object.entries(player.answers).map(([q, a]) => `${q}: ${a}`)].filter(Boolean).join(' · ')}</td>
              <td>
                <Btn variant="primary" onClick={() => decide(place, true)}>{t('accept')}</Btn>
                <Btn onClick={() => decide(place, false)}>{t('reject')}</Btn>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
