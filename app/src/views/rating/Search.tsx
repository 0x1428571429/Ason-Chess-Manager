import { useEffect, useRef, useState, type KeyboardEvent, type RefObject } from 'react';
import type { Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { search, type Entry, type Kind } from '../../lib/ratings';
import './rating.css';
import { rowOf } from './rows';

/** The search box at the top of the players page: a name, pinyin or an ID, and
 *  Enter adds the player. */
export function Search({ t, index, tournament, box, onPick, onTyped, onRefused }: {
  t: Translate;
  index: number;
  tournament: Tournament;
  box: RefObject<HTMLInputElement | null>;
  onPick: (entry: Entry) => Promise<boolean>;
  /** Nothing was found: the text is the name. */
  onTyped: (text: string) => Promise<unknown>;
  onRefused: (said: string) => void;
}) {
  const [text, setText] = useState('');
  const [found, setFound] = useState<{ text: string; entries: Entry[] } | null>(null);
  const [active, setActive] = useState(0);
  const list = useRef<HTMLUListElement>(null);
  const kind: Kind = tournament.ratingRules?.kind ?? 'standard';
  const asked = useRef('');

  const look = async (value: string) => {
    asked.current = value;
    const entries = value.trim() ? await search(value, kind).catch(() => [] as Entry[]) : null;
    // A slower answer to earlier typing is dropped.
    if (asked.current !== value) return;
    setFound(entries && { text: value, entries });
    setActive(0);
  };
  useEffect(() => {
    if (!text.trim()) { asked.current = ''; setFound(null); return; }
    const timer = setTimeout(() => void look(text), 150);
    return () => clearTimeout(timer);
  }, [text, kind, index]);
  useEffect(() => { list.current?.children[active]?.scrollIntoView({ block: 'nearest' }); }, [active]);

  const clear = () => { asked.current = ''; setText(''); setFound(null); };
  const take = async (entry: Entry) => {
    const row = rowOf(tournament, entry);
    if (row) { onRefused(t('ratingAlready', entry.name, row)); return; }
    clear();
    await onPick(entry);
  };
  const key = (e: KeyboardEvent<HTMLInputElement>) => {
    // The Enter that accepts an input method's candidate is not ours.
    if (e.nativeEvent.isComposing) return;
    if (e.key === 'Escape') { asked.current = ''; setFound(null); }
    else if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && found?.entries.length) {
      setActive((active + (e.key === 'ArrowDown' ? 1 : found.entries.length - 1)) % found.entries.length);
    } else if (e.key === 'Enter' && text.trim()) {
      if (found?.text !== text) void look(text);
      else if (found.entries.length) void take(found.entries[active]);
      else { const typed = text; clear(); void onTyped(typed); }
    } else return;
    e.preventDefault();
  };
  return (
    <div className="rating-search">
      <input ref={box} type="search" role="combobox" aria-expanded={!!found} aria-controls="rating-results" aria-autocomplete="list"
        aria-activedescendant={found?.entries.length ? `rating-result-${active}` : undefined}
        aria-label={t('ratingSearch')} placeholder={t('ratingSearch')} value={text}
        onChange={(e) => { setText(e.target.value); onRefused(''); }} onKeyDown={key} />
      {found && !found.entries.length && <p className="hint" role="status">{t('ratingNone')}</p>}
      {!!found?.entries.length && (
        <ul ref={list} id="rating-results" role="listbox" aria-label={t('ratingSearch')}>
          {found.entries.map((entry, i) => {
            const entered = !!rowOf(tournament, entry);
            return (
              <li key={`${entry.source}-${entry.fideId}-${entry.nationalId}-${i}`} id={`rating-result-${i}`} role="option" aria-selected={i === active}
                className={entered ? 'entered' : undefined} onMouseDown={(e) => e.preventDefault()} onClick={() => void take(entry)}>
                <span>{entry.title && <b className="title">{entry.title}</b>}{entry.name}</span>
                <span>{entry.fideId ?? entry.nationalId}</span><span>{entry.federation}</span><span>{entry.birth}</span>
                <span>{entry[kind] ?? '—'}</span><span>{entry.source}</span>
                {entered && <span>{t('ratingRegistered')}</span>}
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
