import type { Tournament } from '../lib/api';
import { statusOf, unchecked, type Goes } from '../lib/cycle';
import type { Translate } from '../lib/i18n';
import { Btn } from '../components/ui';
import { FilingDeadline } from './filing/marks';
import './cycle.css';

/** The bottom line of the window: what to do next, and the key that does it. */
export function StatusBar({ t, index, tournament, go }: { t: Translate; index: number; tournament: Tournament; go: Record<Goes | 'players', () => void> }) {
  const status = statusOf(tournament);
  if (!status) return null;
  const waiting = unchecked(tournament);
  return (
    <footer className="statusbar">
      <span className="statusbar-text">
        {t(status.text, status.n, status.m)}
        {waiting > 0 && <> <button type="button" className="statusbar-link" onClick={go.players}>{t('cyUnchecked', waiting)}</button></>}
        {tournament.filing?.federation && <FilingDeadline {...{ t, index, tournament }} />}
      </span>
      <Btn onClick={go[status.goes]}>{status.key}</Btn>
    </footer>
  );
}
