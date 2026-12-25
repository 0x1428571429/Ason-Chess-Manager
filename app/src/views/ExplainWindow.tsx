import { useEffect, useState } from 'react';
import { invoke, type Tournament } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import { linesOf, titleOf, whyNotText, type Explanation, type WhyNot } from '../lib/pairingTrace';
import { nameOf } from '../lib/adjust';
import { Box } from './Box';
import { copyEngineInput } from '../lib/checker';

/** Why this game, and why not another (S27). Reads only. */
export function ExplainWindow({ t, index, tournament, round, board, onClose }: {
  t: Translate; index: number; tournament: Tournament; round: number; board: number; onClose: () => void;
}) {
  const [told, setTold] = useState<Explanation | null>(null);
  const [recompute, setRecompute] = useState(false);
  const [asking, setAsking] = useState(false);
  const [why, setWhy] = useState<WhyNot | null>(null);
  const [refused, setRefused] = useState<Key | ''>('');
  const [copied, setCopied] = useState(false);
  const failed = (reason: unknown) => setRefused(String(reason) as Key);
  useEffect(() => {
    void invoke<Explanation>('pairing_explain', { index, round, board, recompute }).then(setTold, failed);
  }, [index, round, board, recompute, tournament]); // eslint-disable-line react-hooks/exhaustive-deps

  const error = refused && t(refused);
  if (!told) return error ? <Box title={t('xpWhy')} cancel={t('close')} onCancel={onClose} choices={[]}><p role="alert">{error}</p></Box> : null;
  const { players } = tournament;
  const lines = linesOf(t, players, told);
  const ask = (other: number) => {
    setWhy(null); setRefused('');
    if (other) void invoke<WhyNot>('pairing_why_not', { index, round, player: told.white, other }).then(setWhy, failed);
  };
  const answer = why ? whyNotText(t, players, why) : '';
  const choices = told.recorded
    ? [...(told.roundRobin || !told.dutch ? [] : [{ label: t('xpWhyNot'), run: () => setAsking(true) }]),
      { label: t('xpCopy'), run: () => void navigator.clipboard?.writeText([titleOf(t, players, told), ...lines, ...(answer ? [answer] : [])].join('\n')) }]
    : [{ label: t('xpRecompute'), run: () => setRecompute(true) }];
  choices.push({ label: t(copied ? 'ckCopied' : 'ckCopyInput'), run: () => void copyEngineInput(index, round).then(() => setCopied(true), failed) });
  return (
    <Box title={titleOf(t, players, told)} cancel={t('close')} onCancel={onClose} choices={choices}>
      {lines.map((line) => <p key={line}>{line}</p>)}
      {asking && (
        <label>{t('xpPick')}
          <select autoFocus defaultValue="" onChange={(e) => ask(Number(e.target.value))}>
            <option value="" />
            {players.map((_, i) => i + 1).filter((n) => n !== told.white && n !== told.black).map((n) => <option key={n} value={n}>{n}. {nameOf(players, n)}</option>)}
          </select>
        </label>
      )}
      {answer && <p role="status">{answer}</p>}
      {error && <p className="error" role="alert">{error}</p>}
    </Box>
  );
}
