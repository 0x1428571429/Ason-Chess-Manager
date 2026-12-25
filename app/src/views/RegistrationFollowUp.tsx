// What stays open once a player is entered: fees, and changes asked online (S21).
import type { Player } from '../lib/api';
import { money } from '../lib/signup';
import type { ViewProps } from './Players';
import { PAY } from './Registrations';
import { Btn } from '../components/ui';

const LABEL = { group: 'suGroup', club: 'club', contact: 'contact' } as const;

export function RegistrationFollowUp({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  const everyone = [...tournament.players, ...tournament.registrations];
  const changed = everyone.filter((p) => p.signup?.change);
  const owing = tournament.players.filter((p) => p.signup?.dueCents);
  const act = (action: Record<string, unknown>) => void run('signup', { index, action });
  const asked = (p: Player) => {
    const change = p.signup!.change!;
    if (change.withdraw) return [{ label: t('suWithdraw'), online: '', here: '' }];
    return (['group', 'club', 'contact'] as const).flatMap((key) => {
      const online = change[key];
      return typeof online === 'string' && online !== (p[key] ?? '') ? [{ label: t(LABEL[key]), online, here: p[key] ?? '' }] : [];
    });
  };
  return (
    <>
      {changed.length > 0 && (
        <section className="changes">
          <h2>{t('suChanges')} · {changed.length}</h2>
          {changed.map((p) => (
            <details key={p.signup!.number}>
              <summary><b className="error">{t('suConflict')}</b> {p.name}</summary>
              {asked(p).map((row) => (
                <p key={row.label}>{row.label}{row.online || row.here ? `: ${t('suOnline')} “${row.online}” · ${t('suHere')} “${row.here}”` : ''}</p>
              ))}
              <Btn onClick={() => act({ do: 'change', number: p.signup!.number, apply: true })}>{t('suApply')}</Btn>
              <Btn variant="primary" onClick={() => act({ do: 'change', number: p.signup!.number, apply: false })}>{t('suKeep')}</Btn>
            </details>
          ))}
        </section>
      )}
      {owing.length > 0 && (
        <details className="fees">
          <summary>{t('suFees')} · {owing.length}</summary>
          <table>
            <tbody>
              {owing.map((p) => {
                const s = p.signup!;
                return (
                  <tr key={s.number}>
                    <td>{p.name}</td><td>{money(s.dueCents)}</td><td>{t(PAY[s.pay])}</td>
                    <td>{s.pay === 'paid'
                      ? <Btn onClick={() => act({ do: 'refunded', number: s.number })}>{t('suMarkRefunded')}</Btn>
                      : <Btn onClick={() => act({ do: 'paid', number: s.number })}>{t('suMarkPaid')}</Btn>}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </details>
      )}
    </>
  );
}
