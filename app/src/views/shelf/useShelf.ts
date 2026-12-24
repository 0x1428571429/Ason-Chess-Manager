// What runs beside every page: how saving stands, undo said in words, the
// copies taken by the clock and Ctrl+S (S14).
import { useCallback, useEffect, useEffectEvent, useRef, useState } from 'react';
import { call, invoke, type Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { change, history, look, stepText, type Status } from '../../lib/shelf';
import { operator, publishedAt, snapshotMinutes } from '../../lib/shelfState';

export interface Said { text: string; redo?: boolean }
const HOW_OFTEN = 2000;

export function useShelf({ t, index, tournament, setAll, fail }: {
  t: Translate; index: number; tournament?: Tournament; setAll: (all: Tournament[]) => void; fail: (reason: string) => void;
}) {
  const [status, setStatus] = useState<Status>();
  const [said, setSaid] = useState<Said>();
  const readOnly = !!status?.readOnly;

  const poll = useEffectEvent(() => {
    invoke<Status | null>('save_status').then((next) => {
      setStatus(next ?? undefined);
      // The window that only looks follows what the other one writes.
      if (next?.readOnly && next.savedAt !== status?.savedAt) void call('list').then(setAll, () => {});
    }, () => {});
  });
  useEffect(() => {
    poll();
    // A window that may only look shows what the other enters within a second.
    const timer = setInterval(poll, readOnly ? HOW_OFTEN / 4 : HOW_OFTEN);
    const saved = () => void call('list').then(setAll, () => {});
    window.addEventListener('other-saved', saved);
    return () => { clearInterval(timer); window.removeEventListener('other-saved', saved); };
  }, [setAll]);

  useEffect(() => {
    void look({ operator: operator() }).catch(() => {});
    // The bin empties itself of what has waited its thirty days.
    void change('purge').then(setAll, () => {});
  }, [setAll]);

  const tick = useEffectEvent(() => { if (!readOnly && !status?.damaged) void change({ snapshot: { index: null } }).catch(() => {}); });
  useEffect(() => {
    const timer = setInterval(tick, snapshotMinutes() * 60_000);
    return () => clearInterval(timer);
  }, []);

  const save = useEffectEvent(() => {
    if (!tournament || readOnly) return;
    void change({ snapshot: { index } }).then(() => setSaid({ text: t('savedNow') }), (reason) => fail(String(reason)));
  });
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.shiftKey || event.altKey || event.key.toLowerCase() !== 's') return;
      event.preventDefault();
      save();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  // A line stays a while, then leaves by itself.
  useEffect(() => {
    if (!said) return;
    const timer = setTimeout(() => setSaid(undefined), 8000);
    return () => clearTimeout(timer);
  }, [said]);

  // Keys held down are answered one after another.
  const queue = useRef(Promise.resolve<Tournament[] | undefined>(undefined));
  const step = useCallback((command: 'undo' | 'redo') => (queue.current = queue.current.then(async () => {
    const back = command === 'undo';
    const before = tournament ? await history(index).catch(() => undefined) : undefined;
    let next: Tournament[];
    try {
      next = await call(command);
    } catch (reason) {
      fail(String(reason));
      return undefined;
    }
    setAll(next);
    fail('');
    if (!before || !tournament) return next;
    const after = await history(index).catch(() => undefined);
    const was = new Map(before.steps.map((s) => [s.seq, s.undone]));
    const moved = after?.steps.filter((s) => was.get(s.seq) === !back && s.undone === back) ?? [];
    if (!moved.length) {
      // The setting up of an event is not listed, but can still be taken back.
      const same = JSON.stringify(next[index]) === JSON.stringify(tournament);
      setSaid(back && same ? { text: t('nothingToUndo') } : undefined);
      return next;
    }
    const words = stepText(t, next[index] ?? tournament, moved[0]!.items);
    const published = back && moved[0]!.at <= publishedAt(tournament.id);
    setSaid({ text: `${t(back ? 'undoneStep' : 'redoneStep', words)}${published ? ` ${t('publishedStays')}` : ''}`, redo: back });
    return next;
  })), [t, index, tournament, setAll, fail]);

  return { status, readOnly, said, step };
}
