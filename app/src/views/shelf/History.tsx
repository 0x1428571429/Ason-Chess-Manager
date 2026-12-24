import { useCallback, useEffect, useState } from 'react';
import type { Tournament } from '../../lib/api';
import { errorText, type Key, type Translate } from '../../lib/i18n';
import { change, history, look, moment, type Listing, type Preview as Looked, type Snapshot, type Step, type Warning } from '../../lib/shelf';
import { Btn } from '../../components/ui';
import { Modal } from './Modal';
import { Preview } from './Preview';
import { Snapshots } from './Snapshots';
import { Versions } from './Versions';
import { Warnings } from './Warnings';

interface Props {
  t: Translate; index: number; tournament: Tournament; locked: boolean;
  onData: (all: Tournament[]) => void; onClose: () => void;
}

/** A question before a change: the words, and what agreeing does. */
type Ask = { body: [Key, ...number[]] | [Key, string]; yes: Key; run: () => Promise<unknown> };

/** 历史与恢复: the copies kept and every step made (S14). */
export function History({ t, index, tournament, locked, onData, onClose }: Props) {
  const [tab, setTab] = useState<'snapshots' | 'versions'>('versions');
  const [listing, setListing] = useState<Listing>();
  const [failed, setFailed] = useState(false);
  const [error, setError] = useState('');
  const [preview, setPreview] = useState<{ at: string; looked: Looked }>();
  const [ask, setAsk] = useState<Ask>();
  const [warned, setWarned] = useState<{ step: Step; warnings: Warning[] }>();

  const load = useCallback(() => {
    history(index).then((next) => { setListing(next); setFailed(false); }, () => setFailed(true));
  }, [index]);
  useEffect(load, [load, tournament]);

  const act = (call: unknown) => change(call).then(
    (all) => { onData(all); setPreview(undefined); setError(''); load(); },
    (reason) => setError(String(reason)),
  );
  const peek = (at: number, call: unknown) => void look<Looked>(call).then(
    (looked) => setPreview({ at: moment(at), looked }), (reason) => setError(String(reason)));

  const goTo = async (step: Step, before: boolean) => {
    const to = { index, seq: step.seq, before };
    const looked = await look<Looked>({ preview: to });
    if (!looked.steps) return;
    const run = () => act({ go_to: to });
    // Deleting a round says what goes with it.
    const paired = before ? step.items.find((item) => item.kind === 'paired') : undefined;
    const body: Ask['body'] = paired?.kind === 'paired' ? ['rollbackConfirm', paired.round]
      : looked.rounds.length ? ['goToConfirmPaired', looked.steps, looked.rounds[0]!] : ['goToConfirm', looked.steps];
    setAsk({ body, yes: before ? 'beforeStep' : 'restoreVersion', run });
  };
  const revert = async (step: Step) => {
    const warnings = await look<Warning[]>({ warnings: { index, seq: step.seq } });
    if (warnings.length) setWarned({ step, warnings });
    else await act({ revert: { index, seq: step.seq } });
  };
  const restore = (copy: Snapshot) => setAsk({
    body: ['restoreConfirm', moment(copy.at)], yes: 'restore', run: () => act({ restore: { index, id: copy.id } }),
  });

  const escape = (event: KeyboardEvent) => {
    if (event.key !== 'Escape') return false;
    if (ask) setAsk(undefined);
    else if (warned) setWarned(undefined);
    else if (preview) setPreview(undefined);
    else return false;
    return true;
  };
  return (
    <Modal title={t('historyTitle')} onClose={onClose} onKey={escape}>
      <div role="tablist" className="row-end">
        {(['snapshots', 'versions'] as const).map((key) => (
          <button key={key} type="button" role="tab" className="shelf-tab" aria-selected={tab === key} onClick={() => { setTab(key); setPreview(undefined); }}>
            {t(key === 'snapshots' ? 'snapshotsTab' : 'versionsTab')}
          </button>
        ))}
      </div>
      {error && <p className="error" role="alert">{errorText(t, error)}</p>}
      {(failed || (tab === 'versions' && listing?.damaged)) && <><p className="error" role="alert">{t('historyReadError')}</p><Btn onClick={load}>{t('retry')}</Btn></>}
      {listing && tab === 'snapshots' && (
        <Snapshots t={t} snapshots={listing.snapshots} locked={locked} onRestore={restore}
          onLook={(copy) => peek(copy.at, { preview_snapshot: { index, id: copy.id } })} />
      )}
      {listing && !failed && !listing.damaged && tab === 'versions' && (
        <Versions t={t} tournament={tournament} steps={listing.steps} locked={locked} actions={{
          look: (step, before) => peek(step.at, { preview: { index, seq: step.seq, before } }),
          goTo: (step, before) => void goTo(step, before),
          revert: (step) => void revert(step),
          name: (step, name) => void act({ label: { seq: step.seq, name } }),
        }} />
      )}
      {preview && <Preview t={t} {...preview} onBack={() => setPreview(undefined)} />}
      {warned && (
        <Warnings t={t} tournament={tournament} warnings={warned.warnings} onCancel={() => setWarned(undefined)}
          onAnyway={() => { const { seq } = warned.step; setWarned(undefined); void act({ revert: { index, seq } }); }}
          onBeforePairing={(round) => {
            const paired = listing?.steps.find((s) => !s.undone && s.items.some((i) => i.kind === 'paired' && i.round === round));
            setWarned(undefined);
            if (paired) void goTo(paired, true);
          }} />
      )}
      {ask && (
        <div className="warnings" role="alertdialog" aria-label={t(ask.yes)}>
          <p>{t(...(ask.body as [Key, number]))}</p>
          <div className="row-end">
            <Btn variant="danger-soft" onClick={() => { setAsk(undefined); void ask.run(); }}>{t(ask.yes)}</Btn>
            <Btn autoFocus onClick={() => setAsk(undefined)}>{t('cancel')}</Btn>
          </div>
        </div>
      )}
      <div className="column"><Btn onClick={onClose}>{t('close')}</Btn></div>
    </Modal>
  );
}
