/** Who may not meet (S04 1.3, R21; S10 9.2). Each change is put away at once. */
import { useState } from 'react';
import type { TagRule, Tournament } from '../lib/api';
import { Btn } from '../components/ui';
import { Box } from './Box';
import type { ViewProps } from './Players';

interface Wanted {
  casual: boolean; forbidden: [number, number][]; avoidTags: boolean; tagRules: TagRule[]; clubRounds: number; protectClub: boolean;
}

export function Forbid({ t, index, tournament, run }: Pick<ViewProps, 't' | 'index' | 'tournament' | 'run'>) {
  const { desk, players } = tournament;
  const now: Wanted = {
    casual: desk.casual, forbidden: desk.forbidden, avoidTags: desk.avoidTags, tagRules: desk.tagRules,
    clubRounds: desk.clubRounds ?? 2, protectClub: tournament.protectClub,
  };
  const [warn, setWarn] = useState<Wanted | null>(null);
  const [first, setFirst] = useState('');
  const [second, setSecond] = useState('');

  const put = async (wanted: Wanted) => {
    const { protectClub, ...rest } = wanted;
    if (protectClub !== tournament.protectClub) {
      const { info, roundsPlanned, cycles, accelerated, rateSpecial, tieBreaks } = tournament as Tournament;
      if (!await run('set_options', { index, info, rounds: roundsPlanned, cycles, protectClub, accelerated, rateSpecial, tieBreaks })) return;
    }
    await run('set_pairing_desk', { index, ...rest });
  };
  const forbids = (w: Wanted) => w.protectClub || w.avoidTags || w.tagRules.length > 0 || w.forbidden.length > 0;
  /** A rated event is asked once before anybody is first kept apart. */
  const change = (part: Partial<Wanted>) => {
    const wanted = { ...now, ...part };
    if (!wanted.casual && !desk.warned && !forbids(now) && forbids(wanted)) setWarn(wanted);
    else void put(wanted);
  };
  const add = () => {
    const pair: [number, number] = [Number(first), Number(second)];
    if (!pair.every((n) => Number.isInteger(n) && n > 0)) return;
    setFirst(''); setSecond('');
    change({ forbidden: [...now.forbidden, pair] });
  };
  const name = (n: number) => `${n}. ${players[n - 1]?.name ?? ''}`;
  const tags = [...new Set([...players.flatMap((p) => p.tags ?? []), ...now.tagRules.map((r) => r.tag)])].sort();
  const note = !now.casual && (now.protectClub || now.avoidTags || now.tagRules.length > 0) && <p className="hint">{t('forbidNote')}</p>;

  return (
    <div className="settings forbid" id="forbid">
      <fieldset>
        <legend>{t('pairingGroup')}</legend>
        <label className="check"><input type="checkbox" checked={now.casual} onChange={(e) => void put({ ...now, casual: e.target.checked })} />{t('casualEvent')}</label>
        <label className="check"><input type="checkbox" checked={now.protectClub} onChange={(e) => change({ protectClub: e.target.checked })} />{t('avoidClub')}</label>
        {now.protectClub && (
          <label>{t('clubRounds')}
            <input type="number" min={0} max={30} key={now.clubRounds} defaultValue={now.clubRounds}
              onBlur={(e) => { const n = Number(e.target.value); if (n !== now.clubRounds) change({ clubRounds: n }); }} />
          </label>
        )}
        {note}
      </fieldset>
      <fieldset>
        <legend>{t('forbidPairs')}</legend>
        <ul className="pick">
          {now.forbidden.map(([a, b]) => (
            <li key={`${a}-${b}`}>{name(a)} – {name(b)} <Btn label={`${t('removeItem')} ${a}-${b}`} onClick={() => change({ forbidden: now.forbidden.filter(([x, y]) => x !== a || y !== b) })}>×</Btn></li>
          ))}
        </ul>
        <div className="row">
          <input className="number" aria-label={`${t('forbidPairs')} 1`} inputMode="numeric" value={first} onChange={(e) => setFirst(e.target.value)} />
          <input className="number" aria-label={`${t('forbidPairs')} 2`} inputMode="numeric" value={second} onChange={(e) => setSecond(e.target.value)} />
          <Btn onClick={add}>{t('addPair')}</Btn>
        </div>
      </fieldset>
      {tags.length > 0 && (
        <fieldset>
          <legend>{t('byTag')}</legend>
          <label className="check"><input type="checkbox" checked={now.avoidTags} onChange={(e) => change({ avoidTags: e.target.checked })} />{t('avoidAllTags')}</label>
          {tags.map((tag) => {
            const rule = now.tagRules.find((r) => r.tag === tag);
            const others = now.tagRules.filter((r) => r.tag !== tag);
            return (
              <div className="row" key={tag}>
                <label className="check"><input type="checkbox" checked={!!rule} onChange={(e) => change({ tagRules: e.target.checked ? [...others, { tag, rounds: 0 }] : others })} />{tag}</label>
                {rule && (
                  <input className="number" type="number" min={0} max={30} aria-label={`${tag} ${t('clubRounds')}`} key={rule.rounds} defaultValue={rule.rounds}
                    onBlur={(e) => { const rounds = Number(e.target.value); if (rounds !== rule.rounds) change({ tagRules: [...others, { tag, rounds }] }); }} />
                )}
              </div>
            );
          })}
        </fieldset>
      )}
      {warn && (
        <Box title={t('forbidTitle')} cancel={t('cancel')} onCancel={() => setWarn(null)}
          choices={[{ label: t('turnOn'), run: () => { void put(warn); setWarn(null); } }]}>
          <p>{t('forbidWarn')}</p>
        </Box>
      )}
    </div>
  );
}
