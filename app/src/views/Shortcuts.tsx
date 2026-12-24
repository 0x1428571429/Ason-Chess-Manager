import { useEffect, useState } from 'react';
import { Btn } from '../components/ui';
import { shownResult } from '../lib/api';
import { preference, setPreference, type Translate } from '../lib/i18n';
import {
  chordLabel, chordOf, DEFAULTS, ENTRY_ACTIONS, loadBindings, OTHER_ACTIONS, presetOf, PRESETS, rebind, reserved,
  saveBindings, withPreset, zeroClears, zeroFree, type Action, type Bindings, type Preset,
} from '../lib/shortcuts';

/** These actions are named after the result they enter, and shown by its signs. */
const RESULTS = ['whiteWins', 'draw', 'blackWins', 'whiteForfeitWin', 'blackForfeitWin', 'doubleForfeit'] as const;

/** What each action is called: results by their signs, the rest by name. */
const NAMES = {
  adjourned: 'adjournedGame', skip: 'skipGame', clear: 'clearResult', swapColors: 'playedOtherColors', verify: 'verifyButton', find: 'jumpButton', missing: 'toggleMissing', absences: 'absences',
  showAll: 'viewAll', showMissing: 'viewMissing', prevRound: 'previousRound', nextRound: 'nextRound', retry: 'retrySave',
  results: 'enterResults', standings: 'standings', pair: 'pairNextRound', undo: 'undo', redo: 'redo', settings: 'appSettings', print: 'print', playerCard: 'listPlayerCards',
} as const;

/** The keys of the app: what they are, changing one, and going back. */
export function Shortcuts({ t }: { t: Translate }) {
  const [bindings, setBindings] = useState(loadBindings);
  const [waiting, setWaiting] = useState<Action>();
  const [note, setNote] = useState<{ taken: Action } | 'reserved'>();
  const [jumps, setJumps] = useState(() => preference('jumpToMissing') === '1');
  const [checks, setChecks] = useState(() => preference('requireCheck') === '1');
  const [showing, setShowing] = useState(() => preference('showChecks') === '1');
  const [again, setAgain] = useState(() => preference('confirmOverwrite') === '1');
  const [hinted, setHinted] = useState(() => preference('keyHint') !== '0');

  const name = (action: Action) => {
    const result = RESULTS.find((entry) => entry === action);
    if (result) return shownResult(result, '');
    return action === 'special' ? '½-0 / 0-½ / 0-0' : t(NAMES[action as keyof typeof NAMES]);
  };
  const keep = (next: Bindings) => { saveBindings(next); setBindings(next); };

  useEffect(() => {
    if (!waiting) return;
    // Ahead of every other listener, so the key pressed only gets assigned.
    const listen = (event: KeyboardEvent) => {
      const chord = chordOf(event);
      if (chord === null) return;
      event.preventDefault();
      event.stopPropagation();
      if (event.key === 'Escape') setNote(undefined);
      else if (reserved(chord)) { setNote('reserved'); return; }
      else {
        const { bindings: next, from } = rebind(bindings, waiting, chord);
        keep(next);
        setNote(from && { taken: from });
      }
      setWaiting(undefined);
    };
    window.addEventListener('keydown', listen, true);
    return () => window.removeEventListener('keydown', listen, true);
  }, [waiting, bindings]);

  const row = (action: Action) => (
    <div className="shortcut" key={action}>
      <span>{name(action)}</span>
      {waiting === action
        ? <em>{t('pressKey')}</em>
        : <span dir="ltr">{bindings[action].map((chord) => <kbd key={chord}>{chordLabel(chord)}</kbd>)}{!bindings[action].length && '—'}</span>}
      <Btn variant="ghost" label={`${t('changeKey')} ${name(action)}`} onClick={() => { setNote(undefined); setWaiting(action); }}>{t('changeKey')}</Btn>
    </div>
  );
  const preset = presetOf(bindings);

  return (
    <>
      <h2 className="group">{t('shortcuts')}</h2>
      <section className="settings">
        <label>{t('keyPreset')}
          <select value={preset ?? ''} onChange={(e) => { setNote(undefined); keep(withPreset(bindings, e.target.value as Preset)); }}>
            {!preset && <option value="">{t('presetCustom')}</option>}
            {Object.keys(PRESETS).map((id) => <option key={id} value={id}>{id}</option>)}
          </select>
        </label>
        <label className="check">
          <input type="checkbox" checked={bindings.clear.includes('0')} disabled={!zeroFree(bindings)} onChange={(e) => keep(zeroClears(bindings, e.target.checked))} />
          {t('zeroClears')}
        </label>
        <label className="check">
          <input type="checkbox" checked={jumps} onChange={(e) => { setPreference('jumpToMissing', e.target.checked ? '1' : ''); setJumps(e.target.checked); }} />
          {t('jumpToMissing')}
        </label>
        <label className="check">
          <input type="checkbox" checked={again} onChange={(e) => { setPreference('confirmOverwrite', e.target.checked ? '1' : ''); setAgain(e.target.checked); }} />
          {t('confirmOverwrite')}
        </label>
        <label className="check">
          <input type="checkbox" checked={checks} onChange={(e) => { setPreference('requireCheck', e.target.checked ? '1' : ''); setChecks(e.target.checked); }} />
          {t('requireCheck')}
        </label>
        <label className="check">
          <input type="checkbox" checked={showing} onChange={(e) => { setPreference('showChecks', e.target.checked ? '1' : ''); setShowing(e.target.checked); }} />
          {t('showChecks')}
        </label>
        <label className="check">
          <input type="checkbox" checked={hinted} onChange={(e) => { setPreference('keyHint', e.target.checked ? '' : '0'); setHinted(e.target.checked); }} />
          {t('showKeyHint')}
        </label>
        {note && <p className="note" role="status">{note === 'reserved' ? t('keyReserved') : t('keyTaken', name(note.taken))}</p>}
        <fieldset><legend>{t('enterResults')}</legend>{ENTRY_ACTIONS.map(row)}</fieldset>
        <fieldset><legend>{t('otherKeys')}</legend>{OTHER_ACTIONS.map(row)}</fieldset>
        <Btn onClick={() => { setNote(undefined); setWaiting(undefined); keep(DEFAULTS); }}>{t('restoreDefaults')}</Btn>
      </section>
    </>
  );
}
