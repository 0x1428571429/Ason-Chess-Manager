import { useEffect, useState } from 'react';
import { invoke, type Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { account, saveText, setAccount, type Answer, type Send, type Status } from '../../lib/office';
import { Btn } from '../../components/ui';
import { Refused } from './Refused';
import { QualityGate } from '../quality/Gate';
import { findings, sentence } from '../../lib/quality';
import { Corrections } from '../quality/Corrections';

const clock = (at: number) => new Date(at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });

/** Publication in the AsonChess App (S17, part 6). */
export function Publish({ t, index, tournament, status, send, refresh, onData, onClose, onGo, onRatings, fail }: {
  t: Translate; index: number; tournament: Tournament; status?: Status; send: Send; refresh: () => void;
  onData: (all: Tournament[]) => void; onClose: () => void;
  onGo: (tab: 'settings' | 'players' | 'pairings', players?: number[]) => void; onRatings: () => void; fail: (reason: string) => void;
}) {
  const [name, setName] = useState(account);
  const [refusal, setRefusal] = useState<Answer>();
  const [busy, setBusy] = useState(false);
  const [withdrawing, setWithdrawing] = useState(false);
  const [checked, setChecked] = useState(false);
  const [qr, setQr] = useState('');
  const [gate, setGate] = useState(false);
  const [behind, setBehind] = useState('');
  // Why a published result is being changed; it goes out with the correction.
  const [reason, setReason] = useState('');
  const service = !!status && !status.refused;
  const online = tournament.office?.online;
  const settings = { auto: !!online?.auto, birthYear: !!online?.birthYear, minorInitials: !!online?.minorInitials, bothNames: !!online?.bothNames };

  const run = async (call: Record<string, unknown>) => {
    setBusy(true);
    setChecked(false);
    const answer = await send({ account: name.trim(), at: Date.now(), ...call });
    setRefusal(answer.refused && answer.refused !== 'quality' ? answer : undefined);
    if (answer.refused === 'quality') setGate(true);
    setBusy(false);
    refresh();
    return answer;
  };
  const publish = () => run({ op: 'publish', reason: reason.trim() });
  // Every press of the button goes past the data checks (S34).
  const check = () => { setRefusal(undefined); setGate(true); };
  useEffect(() => {
    void findings(index).then((all) => {
      const late = all.find((f) => f.id === 'p18');
      setBehind(late ? sentence(t, late, tournament) : '');
    }, () => setBehind(''));
  }, [tournament, status?.digest, status?.upToDate]);
  const set = async (change: Partial<typeof settings>) => {
    await send({ op: 'set', ...settings, ...change });
    // Turning automatic publication on sends at once, so that nobody has to wait for a change.
    if (change.auto && service) await publish();
    else refresh();
  };
  const rename = async (title: string) => {
    onData(await invoke<Tournament[]>('rename_tournament', { index, name: title }));
    await publish();
  };
  const published = !!status?.number;
  const download = async () => {
    const data = await send({ op: 'data', number: status?.number });
    if (data.refused) return setRefusal(data);
    await saveText(`${status?.number}-osm-publish`, 'json', `${JSON.stringify(data, null, 2)}\n`).catch((reason) => fail(String(reason)));
  };
  const remote = status?.remote;
  return (
    <div className="ask wide">
      <div role="dialog" aria-modal="true" aria-label={t('ofPublishTitle')} onKeyDown={(e) => { if (e.key === 'Escape') onClose(); }}>
        <h2>{t('ofPublishTitle')}</h2>
        {!service && <p role="status">{t('ofNoService')}</p>}
        {service && <label className="typed">{t('ofAccount')}<input value={name} onChange={(e) => { setName(e.target.value); setAccount(e.target.value.trim()); }} /></label>}
        <p className="hint">{t('ofShown')}</p>
        {status?.team && <p role="alert">{t('ofTeam')}</p>}
        {(['birthYear', 'minorInitials', 'bothNames', 'auto'] as const).map((key) => (
          <label key={key} className="row">
            <input type="checkbox" checked={settings[key]} onChange={(e) => void set({ [key]: e.target.checked })} />
            {t(key === 'birthYear' ? 'ofBirthYear' : key === 'minorInitials' ? 'ofInitials' : key === 'bothNames' ? 'bothNames' : 'ofAuto')}
          </label>
        ))}
        {published && (
          <p className="row">
            {t('ofLink')}: <span className="link">{status.link}</span>
            <Btn onClick={() => void navigator.clipboard.writeText(status.link)}>{t('ofCopy')}</Btn>
            <Btn onClick={() => void invoke<string>('qr_code', { text: status.link }).then(setQr)}>QR</Btn>
          </p>
        )}
        {qr && <img className="qr" alt={status?.link} src={`data:image/svg+xml;utf8,${encodeURIComponent(qr)}`} width={160} height={160} />}
        <p role="status" className={`publish-status ${busy ? '' : status?.queued ? 'waiting' : status?.state === 'withdrawn' ? '' : remote ? 'synced' : ''}`}>
          {busy ? t('ofSending')
            : status?.queued ? t('ofQueued', status.queued)
              : status?.state === 'withdrawn' ? t('ofWithdrawn')
                : remote ? t('ofSynced', remote.round, remote.seq) : ''}
        </p>
        {behind && <p className="hint">{behind}</p>}
        {published && !status.upToDate && <label className="typed">{t('qcReason')}<input value={reason} onChange={(e) => setReason(e.target.value)} /></label>}
        <Corrections t={t} tournament={tournament} />
        {checked && remote && (status.upToDate ? <p>{t('ofLatest', remote.round, clock(remote.sentAt))}</p> : (
          <p className="row">{t('ofBehind', remote.round)}<Btn onClick={check}>{t('ofPublishNow')}</Btn></p>
        ))}
        {refusal && <Refused {...{ t, tournament, refusal, rename, run }} onCancel={() => setRefusal(undefined)} />}
        {withdrawing && (
          <div role="alertdialog" aria-label={t('ofWithdraw')}>
            <p>{t('ofWithdrawAsk')}</p>
            <div className="row">
              <Btn onClick={() => setWithdrawing(false)}>{t('ofCancel')}</Btn>
              <Btn variant="danger-soft" onClick={() => { setWithdrawing(false); void run({ op: 'withdraw' }); }}>{t('ofWithdraw')}</Btn>
            </div>
          </div>
        )}
        <div className="row">
          {published && status.state === 'live' && <Btn onClick={() => setWithdrawing(true)}>{t('ofWithdraw')}</Btn>}
          {published && <Btn onClick={() => { refresh(); setChecked(true); }}>{t('ofCheck')}</Btn>}
          {published && status.state === 'live' && <Btn onClick={() => void download()}>{t('qcData')}</Btn>}
          <span className="spacer" />
          <Btn onClick={onClose}>{t('close')}</Btn>
          <Btn variant="primary" autoFocus disabled={!service || busy} onClick={check}>{t(published ? 'ofUpdate' : 'ofPublish')}</Btn>
        </div>
      </div>
      {gate && (
        <QualityGate {...{ t, tournament }} exit="publish" label={t(published ? 'ofUpdate' : 'ofPublish')}
          hands={{ index, onData, fail, go: (to, players) => { onClose(); onGo(to, players); }, ratings: () => { onClose(); onRatings(); },
            adopt: (number) => { setGate(false); void run({ op: 'adopt', number }); },
            retitle: () => { setGate(false); void publish(); } }}
          onContinue={() => { setGate(false); void publish(); }} onCancel={() => setGate(false)} />
      )}
    </div>
  );
}
