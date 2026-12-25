import type { Dispatch, SetStateAction } from 'react';
import { Btn } from '../components/ui';
import type { Tournament } from '../lib/api';
import type { Translate } from '../lib/i18n';
import { CHECK_LISTS, LIST_NAMES, LISTS, PACKS, TAB_LISTS, type List } from '../lib/print';
import { RatingMenu, type Window as RatingView } from './rating/Panel';
import type { Ask as CenterAsk } from './PrintCenter';
import type { RankingView } from './Standings';

interface Props {
  t: Translate; tab: string; tournament: Tournament;
  listsMenu: boolean; setListsMenu: (open: boolean) => void; printMenu: boolean; setPrintMenu: (open: boolean) => void;
  openCard: () => void; showRanking: (view: RankingView) => void; openCenter: (list?: List) => void;
  setCenter: Dispatch<SetStateAction<CenterAsk | 'templates' | undefined>>; setRatings: (open: RatingView) => void;
}

/** The lists and print menus above the tabs. */
export function PrintBar({ t, tab, tournament, listsMenu, setListsMenu, printMenu, setPrintMenu, openCard, showRanking, openCenter, setCenter, setRatings }: Props) {
  return (
    <div className="print-bar">
      <Btn onClick={() => { setPrintMenu(false); setListsMenu(!listsMenu); }}>{t('listsMenu')} ▾</Btn>
      {listsMenu && (
        <ul role="menu" aria-label={t('listsMenu')} onKeyDown={(e) => { if (e.key === 'Escape') setListsMenu(false); }}>
          <li role="none"><button type="button" role="menuitem" onClick={() => showRanking('cross')}>{t('crossTable')}</button></li>
          <li role="none"><button type="button" role="menuitem" onClick={openCard}>{t('listPlayerCards')}</button></li>
          <li role="none"><button type="button" role="menuitem" onClick={() => showRanking('statistics')}>{t('listStatistics')}</button></li>
          <li role="none"><ul role="group" aria-label={t('checkLists')} className="submenu"><li role="none" className="hint">{t('checkLists')}</li>
            {CHECK_LISTS.map((list) => (
              <li key={list} role="none"><button type="button" role="menuitem" onClick={() => { setListsMenu(false); setCenter({ lists: CHECK_LISTS, list }); }}>{t(LIST_NAMES[list])}</button></li>
            ))}
          </ul></li>
        </ul>
      )}
      <RatingMenu t={t} canAdd={!tournament.rounds.length || tournament.system === 'swiss'} onOpen={setRatings} />
      <Btn onClick={() => { setListsMenu(false); setPrintMenu(!printMenu); }}>{t('print')} ▾</Btn>
      {printMenu && (
        <ul role="menu" onKeyDown={(e) => { if (e.key === 'Escape') setPrintMenu(false); }}>
          {(tab === 'players' || tab === 'pairings' || tab === 'standings' ? TAB_LISTS[tab] : LISTS).map((list) => (
            <li key={list} role="none"><button type="button" role="menuitem" onClick={() => openCenter(list)}>{t(LIST_NAMES[list])}</button></li>
          ))}
          {(tab === 'pairings' || tab === 'standings') && (
            <li role="none"><button type="button" role="menuitem" onClick={() => {
              setPrintMenu(false);
              setCenter({ lists: PACKS[tab].offered, list: PACKS[tab].offered[0], pack: tab });
            }}>{t(tab === 'pairings' ? 'printRoundSet' : 'printRankingSet')}</button></li>
          )}
          <li role="none"><button type="button" role="menuitem" onClick={() => { setPrintMenu(false); setCenter('templates'); }}>{t('templateLibrary')}</button></li>
        </ul>
      )}
    </div>
  );
}
