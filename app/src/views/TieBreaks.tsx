import { useState, type KeyboardEvent } from 'react';
import { CODE_GROUPS, points, type Code, type Modifier, type System, type TieBreak } from '../lib/api';
import type { Key, Translate } from '../lib/i18n';
import { aboutKey, label, MAX_TIE_BREAKS, modifiers, nameKey, needsParams, offered, params, PRESETS, same, sameList } from '../lib/ties';
import { Confirm, type Question } from '../components/Confirm';
import { Btn } from '../components/ui';

/** The parameters of one line, asked before it is added or changed. */
function Params({ t, spec, onDone, onClose }: { t: Translate; spec: TieBreak; onDone: (spec: TieBreak) => void; onClose: () => void }) {
  const [at, setAt] = useState(spec);
  return (
    <div className="ask" onKeyDown={(e) => {
      e.stopPropagation();
      if (e.key === 'Escape') onClose();
      if (e.key === 'Enter') { e.preventDefault(); onDone(at); }
    }}>
      <div role="dialog" aria-modal="true" aria-label={t(nameKey(at.code))}>
        <h2>{t(nameKey(at.code))}</h2>
        {modifiers(at.code).length > 1 && modifiers(at.code).map((m: Modifier) => (
          <label className="check" key={m}>
            <input type="radio" name="modifier" autoFocus={m === at.modifier} checked={at.modifier === m} onChange={() => setAt({ ...at, modifier: m })} />
            {m === 'NONE' ? t('modifierNONE') : `${m} · ${t(`modifier${m}` as Key)}`}
          </label>
        ))}
        {at.code === 'DE' && (
          <label className="check"><input type="checkbox" autoFocus checked={!!at.forfeits} onChange={(e) => setAt({ ...at, forfeits: e.target.checked })} />{t('countForfeits')}</label>
        )}
        {(at.code === 'TPN' || at.code === 'RTNG') && (
          <label className="check"><input type="checkbox" autoFocus checked={!!at.reverse} onChange={(e) => setAt({ ...at, reverse: e.target.checked })} />{t(at.code === 'TPN' ? 'highestFirst' : 'lowestFirst')}</label>
        )}
        {at.code === 'KS' && (
          <label>{t('koyaLimit')}
            <input type="number" autoFocus step={0.5} min={-10} max={10} value={(at.limit ?? 0) / 2} onChange={(e) => setAt({ ...at, limit: Math.round(Number(e.target.value) * 2) })} />
            <small className="hint">{t('koyaLimitHint', points((at.limit ?? 0) / 2))}</small>
          </label>
        )}
        <div className="row">
          <span className="spacer" />
          <Btn onClick={onClose}>{t('back')}</Btn>
          <Btn variant="primary" onClick={() => onDone(at)}>{t('done')}</Btn>
        </div>
      </div>
    </div>
  );
}

/** Two panes: what there is to choose from, and the order chosen. */
export function TieBreaks({ t, system, list, onChange }: { t: Translate; system: System; list: TieBreak[]; onChange: (list: TieBreak[]) => void }) {
  const [at, setAt] = useState(0);
  const [editing, setEditing] = useState<{ spec: TieBreak; index?: number }>();
  const [refused, setRefused] = useState<Key>();
  const [question, setQuestion] = useState<Question>();
  const presets = PRESETS.filter((p) => p.system === system);

  const put = (spec: TieBreak, index?: number) => {
    setEditing(undefined);
    if (list.some((other, i) => i !== index && same(other, spec))) return setRefused('tieAlready');
    if (index === undefined && list.length >= MAX_TIE_BREAKS) return setRefused('tieFull');
    setRefused(undefined);
    onChange(index === undefined ? [...list, spec] : list.map((old, i) => (i === index ? spec : old)));
    setAt(index ?? list.length);
  };
  const add = (code: Code) => {
    const spec: TieBreak = { code, modifier: 'NONE' };
    if (needsParams(code)) setEditing({ spec });
    else put(spec);
  };
  const move = (step: number) => {
    const to = at + step;
    if (to < 0 || to >= list.length) return;
    const next = [...list];
    [next[at], next[to]] = [next[to], next[at]];
    onChange(next);
    setAt(to);
  };
  const remove = () => {
    onChange(list.filter((_, i) => i !== at));
    setAt(Math.max(0, Math.min(at, list.length - 2)));
  };
  const apply = (preset: (typeof PRESETS)[number]) => {
    const run = () => { onChange(preset.list); setAt(0); setRefused(undefined); };
    if (!list.length || sameList(list, preset.list)) return run();
    setQuestion({ text: 'presetReplace', n: list.length, action: 'presetUse', run });
  };
  const chosenKey = (e: KeyboardEvent) => {
    if (e.key === 'ArrowUp' || e.key === 'ArrowDown') {
      const step = e.key === 'ArrowUp' ? -1 : 1;
      if (e.altKey) move(step);
      else setAt(Math.max(0, Math.min(list.length - 1, at + step)));
    } else if (e.key === 'Delete' || e.key === 'Backspace') remove();
    else if (e.key === 'Enter' && list[at] && needsParams(list[at].code)) setEditing({ spec: list[at], index: at });
    else if (e.key !== 'Enter') return;
    e.preventDefault();
  };

  return (
    <fieldset className="ties">
      <legend>{t('tieBreakOrder')}</legend>
      <p className="note">{t('officialRules')}</p>
      <label>{t('presets')}
        <select name="preset" value="" onChange={(e) => { const p = presets.find((x) => x.key === e.target.value); if (p) apply(p); }}>
          <option value="">–</option>
          {presets.map((p) => <option key={p.key} value={p.key}>{t(p.key)}</option>)}
        </select>
      </label>
      <div className="panes">
        <div className="pane available">
          {CODE_GROUPS.map(({ group, codes }) => (
            <div key={group}>
              <h3>{t(group)}</h3>
              {codes.filter((code) => offered(code, system)).map((code) => (
                <button type="button" key={code} data-code={code} disabled={list.length >= MAX_TIE_BREAKS}
                  title={list.length >= MAX_TIE_BREAKS ? t('tieFull') : undefined} onClick={() => add(code)}>
                  <b>{code}</b> {t(nameKey(code))}
                  <small>{t(aboutKey(code))}</small>
                </button>
              ))}
            </div>
          ))}
        </div>
        <div className="pane">
          {list.length === 0 ? (
            <div className="empty">
              <p>{t('noTieBreaks')}</p>
              {presets[0] && <Btn variant="primary" onClick={() => apply(presets[0])}>{t('applyRecommended')}</Btn>}
            </div>
          ) : (
            <ol className="chosen" role="listbox" tabIndex={0} aria-label={t('tieBreakOrder')} onKeyDown={chosenKey}>
              {list.map((spec, i) => (
                <li key={`${label(spec)}-${i}`} role="option" aria-selected={i === at} onClick={() => setAt(i)}
                  onDoubleClick={() => { if (needsParams(spec.code)) setEditing({ spec, index: i }); }}>
                  <span className="order">{i + 1}</span> <b>{label(spec)}</b> {t(nameKey(spec.code))}
                  <small>{params(spec, t)}</small>
                </li>
              ))}
            </ol>
          )}
          <div className="toolbar">
            <Btn disabled={!list[at] || !needsParams(list[at].code)} onClick={() => setEditing({ spec: list[at], index: at })}>{t('params')}</Btn>
            <Btn disabled={at === 0 || !list.length} onClick={() => move(-1)}>{t('moveUp')}</Btn>
            <Btn disabled={at >= list.length - 1} onClick={() => move(1)}>{t('moveDown')}</Btn>
            <Btn disabled={!list.length} onClick={remove}>{t('removeItem')}</Btn>
            <Btn disabled={!list.length} onClick={() => { onChange([]); setAt(0); }}>{t('clearAll')}</Btn>
            <Btn disabled={!presets[0]} onClick={() => apply(presets[0])}>{t('restoreRecommended')}</Btn>
          </div>
        </div>
      </div>
      {refused && <p className="error" role="alert">{t(refused)}</p>}
      {editing && <Params t={t} spec={editing.spec} onDone={(spec) => put(spec, editing.index)} onClose={() => setEditing(undefined)} />}
      {question && <Confirm t={t} question={question} onClose={() => setQuestion(undefined)} />}
    </fieldset>
  );
}
