import { useCallback, useEffect, useRef, useState } from 'react';
import type { Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { account, read, send as sendCall, type Send, type Status } from '../../lib/office';
import { Btn } from '../../components/ui';
import { ChessResults } from './ChessResults';
import { Publish } from './Publish';
import { Reports } from './Reports';
import { QualityBell } from '../quality/Bell';
import { QualityGate } from '../quality/Gate';
import { FilingWindow } from '../filing/FilingWindow';
import { FederationOffice } from '../federation/FederationOffice';

type Open = 'menu' | 'publish' | 'chessResults' | 'reports' | 'filing' | 'federation';

/** The 互联网 and 报告 buttons of the top bar, and publication that goes on by
 *  itself: after a change, and when the network is back. */
export function OfficeButtons({ t, index, tournament, onData, exportFile, onSettings, fail, onGo, onRatings }: {
  t: Translate; index: number; tournament: Tournament; onData: (all: Tournament[]) => void;
  exportFile: (kind: string) => void; onSettings: () => void; fail: (reason: string) => void;
  onGo: (tab: 'settings' | 'players' | 'pairings', players?: number[]) => void; onRatings: () => void;
}) {
  const [open, setOpen] = useState<Open>();
  const [status, setStatus] = useState<Status>();
  const [tick, setTick] = useState(0);
  const [failed, setFailed] = useState(false);
  const [final, setFinal] = useState(false);
  // The post-event report is a way out too (S34).
  const [reportable, setReportable] = useState(false);
  useEffect(() => { if (open !== 'reports') setReportable(false); }, [open]);
  const tried = useRef('');
  const wasFinished = useRef<boolean>(undefined);
  const send = useCallback<Send>((call) => sendCall(index, call, onData), [index, onData]);
  const refresh = useCallback(() => setTick((n) => n + 1), []);

  useEffect(() => {
    let current = true;
    const look = async () => {
      // Tests only: the stand-in for the service that is not there yet.
      if (localStorage.getItem('publish.fake')) {
        Object.assign(window, { __publish: (call: Record<string, unknown>) => read(index, call) });
        await read(index, { op: 'connect' });
        await read(index, { op: 'network', online: navigator.onLine });
      }
      const now = await read<Status>(index, { op: 'status' });
      if (!current) return;
      setStatus(now);
      if (now.refused) return;
      const auto = !!tournament.office?.online?.auto;
      const waiting = now.queued > 0 && !now.offline;
      const due = auto && (!!now.number || now.queued > 0) && !now.upToDate && now.state !== 'withdrawn';
      // Once for each state of the event, so that a refusal is not sent again and again.
      const state = `${now.digest} ${now.offline}`;
      if ((due || waiting) && tried.current !== state) {
        tried.current = state;
        const answer = await send({ op: 'publish', account: account(), at: Date.now() });
        setFailed(!!answer.refused);
        setTick((n) => n + 1);
      }
      if (now.finished && !tournament.test && wasFinished.current === false && now.number && !auto && !now.upToDate) setFinal(true);
      wasFinished.current = now.finished;
    };
    void look().catch((reason) => fail(String(reason)));
    return () => { current = false; };
  }, [index, tournament, tick, send, fail]);

  useEffect(() => {
    window.addEventListener('online', refresh);
    window.addEventListener('offline', refresh);
    return () => { window.removeEventListener('online', refresh); window.removeEventListener('offline', refresh); };
  }, [refresh]);

  const shown = !status || status.refused ? undefined
    : status.offline ? { tone: 'waiting', text: t('ofOffline') }
      : failed ? { tone: 'failed', text: t('ofFailed') }
        : !status.number ? undefined
          : status.state === 'withdrawn' ? { tone: 'waiting', text: t('ofWithdrawn') }
            : status.upToDate ? { tone: 'synced', text: '✓' } : { tone: 'changed', text: t('ofChanges', status.changes) };
  const pick = (next: Open) => () => setOpen(next);
  return (
    <>
      <span className="office-menu">
        <Btn variant="ghost" onClick={() => setOpen(open === 'menu' ? undefined : 'menu')}>{t('ofMenu')}</Btn>
        {open === 'menu' && (
          <ul role="menu" aria-label={t('ofMenu')} onKeyDown={(e) => { if (e.key === 'Escape') setOpen(undefined); }}>
            <li><button role="menuitem" autoFocus disabled={!!(tournament.test || tournament.seats)} title={tournament.test ? t('testEvent') : tournament.seats ? t('seatsBroken') : undefined} onClick={pick('publish')}>{t('ofPublish')}</button></li>
            <li><button role="menuitem" onClick={pick('chessResults')}>{t('crTitle')}</button></li>
          </ul>
        )}
      </span>
      {shown && <button type="button" className={`cloud ${shown.tone}`} onClick={pick('publish')}>☁ {shown.text}</button>}
      <QualityBell {...{ t, tournament }} hands={{ index, onData, fail, go: onGo, ratings: onRatings }} />
      <Btn variant="ghost" onClick={pick('reports')}>{t('ofReports')}</Btn>
      {open === 'publish' && <Publish {...{ t, index, tournament, status, send, refresh, onData, onGo, onRatings, fail }} onClose={() => setOpen(undefined)} />}
      {open === 'chessResults' && <ChessResults {...{ t, index, tournament, send, onData, fail, onGo, onRatings }} onClose={() => setOpen(undefined)} />}
      {open === 'reports' && !reportable && (
        <QualityGate {...{ t, tournament }} exit="export" label={t('qcContinue')} onContinue={() => setReportable(true)} onCancel={() => setOpen(undefined)}
          hands={{ index, onData, fail, go: (to, players) => { setOpen(undefined); onGo(to, players); }, ratings: () => { setOpen(undefined); onRatings(); } }} />
      )}
      {open === 'reports' && reportable && (
        <Reports {...{ t, index, tournament, exportFile, fail }} onSettings={() => { setOpen(undefined); onSettings(); }} onClose={() => setOpen(undefined)}
          onFiling={() => setOpen('filing')} onFederation={() => setOpen('federation')} />
      )}
      {open === 'filing' && (
        <FilingWindow {...{ t, index, tournament, onData, fail }} onGo={(players) => { setOpen(undefined); onGo('players', players); }} onClose={() => setOpen(undefined)} />
      )}
      {open === 'federation' && <FederationOffice t={t} onClose={() => setOpen(undefined)} />}
      {final && (
        <div className="ask">
          <div role="alertdialog" aria-modal="true" aria-label={t('ofFinalAsk')}>
            <p>{t('ofFinalAsk')}</p>
            <div className="row">
              <Btn onClick={() => setFinal(false)}>{t('ofLater')}</Btn>
              <Btn variant="primary" autoFocus onClick={() => { setFinal(false); void send({ op: 'publish', account: account(), at: Date.now() }).then(refresh); }}>{t('ofPublishFinal')}</Btn>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
