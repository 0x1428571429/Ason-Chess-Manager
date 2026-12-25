// Help from anywhere (S32): F1 and the "?" of every window open the chapter of
// what is on screen; the chapters can be searched.
import { useEffect, useRef, useState } from 'react';
import { Btn } from '../components/ui';
import './help.css';
import type { Tournament } from '../lib/api';
import { PreEvent, WORDS } from './PreEvent';
import { CHAPTER_TAB, fill, HELP, TAB_CHAPTER, type Chapter } from '../lib/help';
import type { Translate } from '../lib/i18n';
import type { Language } from '../lib/languages';

const OPEN = 'open-help';
const DIALOGS = 'dialog, [role="dialog"], [role="alertdialog"]';
/** Moves the “?” along the top edge until it covers none of the window's controls. */
function clear(mark: HTMLElement) {
  const covers = () => {
    const a = mark.getBoundingClientRect();
    return [...mark.parentElement?.querySelectorAll('button, input, select') ?? []].some((other) => {
      const b = other.getBoundingClientRect();
      return other !== mark && b.width > 0 && a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
    });
  };
  for (let end = 2.5; end < 20 && covers(); end += 2) mark.style.insetInlineEnd = `${end}rem`;
}
/** Opens the chapter a window says is its own, or that of the tab. */
export const openHelp = (chapter?: string) => window.dispatchEvent(new CustomEvent(OPEN, { detail: chapter }));
const chapterOf = (at?: Element) => at?.closest<HTMLElement>('[data-help]')?.dataset.help;

export function Help({ t, language, tab, onGo, index, tournament, onData }: {
  t: Translate; language: Language; tab?: keyof typeof TAB_CHAPTER; onGo: (tab: keyof typeof TAB_CHAPTER) => void;
  index: number; tournament?: Tournament; onData: (all: Tournament[]) => void;
}) {
  const [listing, setListing] = useState(false);
  const [chapter, setChapter] = useState<Chapter>();
  const [search, setSearch] = useState('');
  const dialog = useRef<HTMLDialogElement>(null);
  const words = HELP[language];
  const here = useRef<Chapter>('start');
  here.current = tab ? TAB_CHAPTER[tab] : 'start';

  useEffect(() => {
    const show = (own?: string) => { setSearch(''); setChapter(own && own in HELP.en.chapters ? own as Chapter : here.current); };
    const open = (e: Event) => show((e as CustomEvent<string | undefined>).detail);
    const key = (e: KeyboardEvent) => {
      if (e.key !== 'F1') return;
      e.preventDefault();
      // The window on top, if one is open.
      show(chapterOf([...document.querySelectorAll(DIALOGS)].filter((d) => !d.matches('.manual') && d.getClientRects().length).at(-1)));
    };
    window.addEventListener(OPEN, open);
    window.addEventListener('keydown', key, true);
    return () => { window.removeEventListener(OPEN, open); window.removeEventListener('keydown', key, true); };
  }, []);

  // Every window that opens gets its own way here, those written later too.
  useEffect(() => {
    const add = () => document.querySelectorAll<HTMLElement>(DIALOGS).forEach((at) => {
      if (at.matches('.manual') || at.querySelector('.help-mark') || at.parentElement?.closest(DIALOGS)) return;
      // A link, not one of the window's answers; its "?" is drawn by the style.
      const mark = document.createElement('a');
      mark.href = '#help';
      mark.className = 'help-mark';
      mark.title = words.help;
      mark.setAttribute('aria-label', words.help);
      mark.addEventListener('click', (e) => { e.preventDefault(); openHelp(chapterOf(mark)); });
      // A window whose top row is full says where the mark goes in it.
      const row = at.querySelector('[data-help-row]');
      (row ?? at).append(mark);
      if (!row) requestAnimationFrame(() => clear(mark));
    });
    add();
    const watch = new MutationObserver(add);
    watch.observe(document.body, { childList: true, subtree: true });
    return () => { watch.disconnect(); document.querySelectorAll('.help-mark').forEach((m) => m.remove()); };
  }, [words]);

  useEffect(() => { if (chapter && !dialog.current?.open) dialog.current?.showModal(); }, [chapter]);
  const checklist = listing && tournament && <PreEvent {...{ t, language, index, tournament, onData }} onClose={() => setListing(false)} />;
  if (!chapter) return checklist || null;

  const text = (id: Chapter) => fill(words.chapters[id][1]!, (key) => t(key as never));
  const sought = search.trim().toLocaleLowerCase(language);
  const found = (Object.keys(words.chapters) as Chapter[]).filter((id) => `${words.chapters[id][0]} ${text(id)}`.toLocaleLowerCase(language).includes(sought));
  const shown = found.includes(chapter) ? chapter : found[0];
  const to = shown && tab ? CHAPTER_TAB[shown] : undefined;
  return (
    <dialog ref={dialog} className="manual" aria-label={words.help} data-react-aria-top-layer="true" data-chapter={shown}
      onClose={() => setChapter(undefined)} onKeyDown={(e) => e.stopPropagation()}>
      <header><h2>{words.help}</h2><Btn onClick={() => dialog.current?.close()}>{t('close')}</Btn></header>
      {tournament && <Btn onClick={() => { dialog.current?.close(); setListing(true); }}>{WORDS[language].title}</Btn>}
      <input type="search" aria-label={words.search} placeholder={words.search} value={search} onChange={(e) => setSearch(e.target.value)} />
      <div>
        <nav>{found.map((id) => <button key={id} type="button" aria-current={id === shown} onClick={() => setChapter(id)}>{words.chapters[id][0]}</button>)}</nav>
        {shown ? (
          <article>
            <h3>{words.chapters[shown][0]}</h3>
            <p>{text(shown)}</p>
            {to && <Btn variant="primary" onClick={() => { onGo(to); dialog.current?.close(); }}>{words.go}</Btn>}
          </article>
        ) : <p>{words.none}</p>}
      </div>
    </dialog>
  );
}
