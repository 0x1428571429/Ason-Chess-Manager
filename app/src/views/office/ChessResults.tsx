import { useState } from 'react';
import { invoke, type Tournament } from '../../lib/api';
import type { Key, Translate } from '../../lib/i18n';
import { account, read, saveText, type Answer, type Send } from '../../lib/office';
import { Btn } from '../../components/ui';
import { day, Refused } from './Refused';
import { QualityGate } from '../quality/Gate';

const UPLOAD = 'https://chess-results.com/uploadxml.aspx';
const NAMES: Record<string, Key> = { fideEvent: 'crEvent', ratedFide: 'crRatedFide', ratedNational: 'crRatedNational' };
const flag = (value?: boolean | null) => (value === true ? 'yes' : value === false ? 'no' : '');

/** The file to hand to chess-results. Nothing is uploaded from here (S17, 12-24). */
export function ChessResults({ t, index, tournament, send, onData, onClose, fail, onGo, onRatings }: {
  t: Translate; index: number; tournament: Tournament; send: Send;
  onData: (all: Tournament[]) => void; onClose: () => void; fail: (reason: string) => void;
  onGo: (tab: 'settings' | 'players' | 'pairings', players?: number[]) => void; onRatings: () => void;
}) {
  const office = tournament.office ?? {};
  const held = office.chessResultsFor === tournament.id ? office.chessResults ?? '' : '';
  const [number, setNumber] = useState(held);
  const [event, setEvent] = useState(office.fideEvent ?? '');
  const [answer, setAnswer] = useState<Answer>();
  const [saved, setSaved] = useState('');
  const [automatic, setAutomatic] = useState(false);
  const [gate, setGate] = useState(false);

  const about = (change: Record<string, unknown>) =>
    send({ op: 'event', fideEvent: event, ratedFide: office.ratedFide ?? null, ratedNational: office.ratedNational ?? null, ...change });
  const keep = (value: string) => send({ op: 'chessResults', account: account(), number: value, at: Date.now() });
  const make = async () => {
    const made = await read<Answer>(index, { op: 'export', account: account(), at: Date.now() });
    setAnswer(made);
    if (made.xml !== undefined) setSaved(await saveText(tournament.name, 'xml', made.xml));
  };
  const save = () => { setGate(false); void make().catch((reason) => fail(String(reason))); };
  const rename = async (title: string) => {
    onData(await invoke<Tournament[]>('rename_tournament', { index, name: title }));
    setAnswer(undefined);
  };
  const choice = (label: Key, key: 'ratedFide' | 'ratedNational') => (
    <label className="typed">{t(label)}
      <select value={flag(office[key])} onChange={(e) => void about({ [key]: e.target.value === '' ? null : e.target.value === 'yes' })}>
        <option value="">{t('crUnset')}</option><option value="yes">{t('crYes')}</option><option value="no">{t('crNo')}</option>
      </select>
    </label>
  );
  return (
    <div className="ask wide">
      <div role="dialog" aria-modal="true" aria-label={t('crTitle')} onKeyDown={(e) => { if (e.key === 'Escape') onClose(); }}>
        <h2>{t('crTitle')}</h2>
        <label className="typed">{t('crEvent')}<input value={event} onChange={(e) => setEvent(e.target.value)} onBlur={() => void about({})} /></label>
        {choice('crRatedFide', 'ratedFide')}
        {choice('crRatedNational', 'ratedNational')}
        <label className="typed">{t('crNumber')}<input autoFocus value={number} onChange={(e) => setNumber(e.target.value)} onBlur={() => void keep(number)} /></label>
        {!!answer?.missing?.length && <p role="alert">{t('crMissing', answer.missing.map((m) => t(NAMES[m]!)).join(', '))}</p>}
        {answer?.refused === 'crSameTitle' && (
          <div role="alertdialog" aria-label={t('crTitle')}>
            <p>{t('crSame', day(answer.at ?? 0), answer.number)}</p>
            <div className="row">
              <Btn onClick={() => setAnswer(undefined)}>{t('ofCancel')}</Btn>
              <Btn variant="primary" onClick={() => { setNumber(answer.number!); void keep(answer.number!).then(make); }}>{t('crUpdateThat')}</Btn>
            </div>
          </div>
        )}
        {answer?.refused === 'needsYear' && <Refused t={t} tournament={tournament} refusal={answer} rename={rename} run={() => Promise.resolve({})} onCancel={() => setAnswer(undefined)} />}
        {automatic && <p role="status">{t('crNeedKey')}</p>}
        {saved && <p role="status">{t('ofSaved', saved)}</p>}
        <div className="row">
          <Btn onClick={() => setGate(true)}>{t('crExport')}</Btn>
          <Btn onClick={() => window.open(UPLOAD)}>{t('crOpen')}</Btn>
          <Btn onClick={() => setAutomatic(true)}>{t('crUpload')}</Btn>
          <span className="spacer" />
          <Btn onClick={onClose}>{t('close')}</Btn>
        </div>
      </div>
      {gate && (
        <QualityGate {...{ t, tournament }} exit="export" label={t('crExport')} onContinue={save} onCancel={() => setGate(false)}
          hands={{ index, onData, fail, go: (to, players) => { onClose(); onGo(to, players); }, ratings: () => { onClose(); onRatings(); } }} />
      )}
    </div>
  );
}
