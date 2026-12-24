// Going between tournaments: Ctrl+1 … Ctrl+9, and each one found as it was
// left, its section and how far down it was read (S14).
import { useEffect, useEffectEvent, useLayoutEffect, useRef } from 'react';
import type { Tournament } from '../../lib/api';
import { firstLive, nth, opened } from '../../lib/shelfState';

export function useSwitch<Tab extends string>({ all, index, tab, setTab, setIndex, show }: {
  all: Tournament[]; index: number; tab: Tab; setTab: (tab: Tab) => void; setIndex: (index: number) => void; show: (index: number) => void;
}) {
  const left = useRef(new Map<string, { tab: Tab; top: number }>());
  const back = useRef<number | undefined>(undefined);
  const page = () => document.querySelector<HTMLElement>('.content');

  // What is in the bin is not on show.
  useEffect(() => { if (all[index]?.trashed) setIndex(firstLive(all)); }, [all, index, setIndex]);
  const id = all[index]?.id;
  useEffect(() => opened(id), [id]);

  const go = (to: number) => {
    if (id) left.current.set(id, { tab, top: page()?.scrollTop ?? 0 });
    const kept = left.current.get(all[to]?.id ?? '');
    if (kept) setTab(kept.tab);
    back.current = kept?.top ?? 0;
    show(to);
  };
  useLayoutEffect(() => {
    const element = page();
    if (element && back.current !== undefined) element.scrollTop = back.current;
    back.current = undefined;
  });
  const onKey = useEffectEvent((event: KeyboardEvent) => {
    if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey || !/^[1-9]$/.test(event.key)) return;
    const to = nth(all, Number(event.key));
    if (to === undefined || document.querySelector('[aria-modal="true"], dialog[open]')) return;
    event.preventDefault();
    go(to);
  });
  useEffect(() => {
    const listen = (event: KeyboardEvent) => onKey(event);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);
  return go;
}
