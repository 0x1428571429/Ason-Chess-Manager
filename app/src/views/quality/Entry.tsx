// What happens as something is saved: what may not be saved is asked about
// (P23, P24, P29), and the form of names and codes is tidied (P19, P31).
import { useCallback, useEffect, useRef, useState } from 'react';
import { invoke, type Tournament } from '../../lib/api';
import type { Translate } from '../../lib/i18n';
import { findings, sentence, type Finding } from '../../lib/quality';
import { Btn } from '../../components/ui';

type Args = Record<string, unknown>;
interface Blocked { finding: Finding; draft: Tournament; args: Args; resolve: (args: Args | null) => void }

/** The command's players as they would be entered. */
const draftOf = (command: string, args: Args) =>
  command === 'update_player' ? { players: [args.player], text: '' }
    : command === 'add_players' ? { players: [], text: String(args.text ?? '') } : null;

export function useEntry(run: (command: string, args?: Args) => Promise<Tournament[] | undefined>) {
  const [blocked, setBlocked] = useState<Blocked>();
  const [saved, setSaved] = useState<{ list: Finding[]; tournament: Tournament }>();

  const said = useRef<{ at: number; list: Finding[] }>({ at: 0, list: [] });

  const save = useCallback(async (command: string, args?: Args): Promise<Tournament[] | undefined> => {
    const draft = args && draftOf(command, args);
    if (!args || !draft) return run(command, args);
    let given = args;
    const found = await invoke<Finding[]>('quality_draft', draft).catch(() => []);
    if (found.length) {
      // The players the findings number, in the order they were read.
      const read = draft.players.length ? draft.players : draft.text.split('\n').filter((l) => l.trim()).map((l) => ({ name: l.split(/[,\t]/)[0] }));
      const answer = await new Promise<Args | null>((resolve) =>
        setBlocked({ finding: found[0], draft: { players: read, rounds: [] } as unknown as Tournament, args: given, resolve }));
      setBlocked(undefined);
      if (!answer) return undefined;
      return save(command, answer);
    }
    const next = await run(command, given);
    const index = Number(given.index);
    if (!next) return next;
    const made = (await findings(index).catch(() => [])).filter((f) => f.id === 'p19' || f.id === 'p31' || f.id === 'p45');
    if (!made.length) return next;
    // Two of a kind within ten seconds are said as one (S34 4.4).
    const before = Date.now() - said.current.at < 10_000 ? said.current.list : [];
    const list = [...before.filter((old) => !made.some((f) => f.id === old.id)), ...made.map((f) => {
      const old = before.find((o) => o.id === f.id);
      return old && typeof f.params.n === 'number' ? { ...f, params: { ...f.params, n: f.params.n + Number(old.params.n) } } : f;
    })];
    said.current = { at: Date.now(), list };
    setSaved({ list, tournament: next[index] });
    // A step of its own, so that undo brings back what was typed.
    return run('quality_act', { index, act: { do: 'tidy' } });
  }, [run]);

  return { save, blocked, saved, forget: () => setSaved(undefined) };
}

/** Says for five seconds what was tidied, with the way back (P19, P31). */
export function Saved({ t, saved, forget, undo }: { t: Translate; saved: ReturnType<typeof useEntry>['saved']; forget: () => void; undo: () => void }) {
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => {
    clearTimeout(timer.current);
    if (saved) timer.current = setTimeout(forget, 5000);
    return () => clearTimeout(timer.current);
  }, [saved]);
  if (!saved) return null;
  return (
    <div className="quality-saved hint" role="status">
      {saved.list.map((f, i) => <span key={i}>{sentence(t, f, saved.tournament)} </span>)}
      <Btn onClick={() => { forget(); undo(); }}>{t('qcUndo')}</Btn>
    </div>
  );
}

/** The lines of a pasted list without the one that is no player. */
function without(text: string, name: string) {
  const lines = text.split('\n');
  const at = lines.findIndex((l) => l.split(/[,\t]/)[0].trim() === name || l.trim() === name);
  return { at, lines };
}

/** What may not be saved, and the ways out of it. */
export function BlockedEntry({ t, blocked }: { t: Translate; blocked?: Blocked }) {
  if (!blocked) return null;
  const { finding: f, draft, args, resolve } = blocked;
  const name = draft.players[f.players[0] - 1]?.name ?? '';
  const { at, lines } = without(String(args.text ?? ''), name);
  const typed = typeof args.text === 'string' && at >= 0 && f.id !== 'p29';
  const give = (text: string) => resolve(text.trim() ? { ...args, text } : null);
  const waiting = async () => {
    await invoke('quality_act', { index: args.index, act: { do: 'waiting', text: lines.slice(at + 1).join('\n') } });
    give(lines.slice(0, at).join('\n'));
  };
  return (
    <div className="ask">
      <div role="alertdialog" aria-label={t('qcTitle')} data-finding={f.id} onKeyDown={(e) => { if (e.key === 'Escape') resolve(null); }}>
        <p>{sentence(t, f, draft)}</p>
        <div className="row">
          {typed && <Btn autoFocus onClick={() => give(lines.filter((_, i) => i !== at).join('\n'))}>{t('qcDropRow')}</Btn>}
          {typed && f.id === 'p24' && lines.slice(at + 1).some((l) => l.trim()) && <Btn onClick={() => void waiting()}>{t('qcToWaiting')}</Btn>}
          <span className="spacer" />
          <Btn autoFocus={!typed} onClick={() => resolve(null)}>{t('qcCancel')}</Btn>
        </div>
      </div>
    </div>
  );
}
