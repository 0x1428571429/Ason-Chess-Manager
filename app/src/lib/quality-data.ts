// S34 4.3 and 4.5: the findings about results, names, codes and columns, in words.
import type { Tournament } from './api';
import type { Key, Translate } from './i18n';
import type { Do, Finding } from './quality';

type Params = Record<string, string | number | boolean | null> & { codes: string[]; names: string[] };

const FIELDS: Record<string, Key> = { event: 'qcFieldEvent', name: 'qcFieldName', club: 'qcFieldClub' };
const KINDS: Record<string, Key> = { practice: 'qcKindPractice', class: 'qcKindClass', test: 'qcKindTest' };

export function dataSentence(t: Translate, f: Finding): string | undefined {
  const p = f.params as Params;
  const [n, m, k] = [p.n as number, p.missing as number, p.board as number];
  switch (f.id) {
    case 'p38': return p.b === null || p.b === undefined ? t('qcP38Bye', p.name as string, p.round as number, p.a as number) : t('qcP38', `${p.name}`, p.round as number, t('qcBoards', p.a as number, p.b as number));
    case 'p39': return t('qcP39', p.round as number, k);
    case 'p41': return t('qcP41', p.name as string, n);
    case 'p43': return m ? t('qcP43', p.round as number, m) : t('qcP43Done', p.round as number);
    case 'p44': return t('qcP44', t(FIELDS[p.field as string] ?? 'qcFieldName'), p.sample as string);
    case 'p45': return t('qcP45', n);
    case 'p46': return t('qcP46', m, p.upto as number);
    case 'p47': return t('qcP47', p.name as string);
    case 'p48': return t('qcP48', p.name as string, p.mark as string);
    case 'p49': return p.code ? t('qcP49Code', p.code as string) : t(p.isTitle ? 'qcP49Title' : 'qcP49Club', n, p.club as string);
    case 'p50': return t('qcP50', n, p.rating as number);
    case 'p51': return t('qcP51', n, p.width as number, p.names.join(t('qcSep')));
    case 'p52': return t('qcP52', t(KINDS[p.kind as string] ?? 'qcKindTest'));
    case 'q45one': return t('qcQ45One', p.name as string, p.code as string);
    case 'q45': return t('qcQ45', n, p.codes.join(t('qcSep')), p.fed as string);
    case 'q46': return t('qcQ46', p.name as string);
    default: return undefined;
  }
}

export function dataButtons(t: Translate, f: Finding, tournament: Tournament): { label: string; do: Do }[] | undefined {
  const p = f.params as Params;
  const one = f.players[0];
  const button = (label: Key, what: Do, n?: number | string) => ({ label: t(label, n), do: what });
  const act = (value: Record<string, unknown>): Do => ({ act: value });
  const to = (go: 'settings' | 'players' | 'pairings', players?: number[]): Do => ({ go, players });
  const players = to('players', f.players);
  switch (f.id) {
    case 'p38': return [p.a, p.b].filter((b) => typeof b === 'number').map((b) => button('qcToBoard', to('pairings'), b as number));
    case 'p39': return [button('qcGo', to('pairings'))];
    case 'p41': return [
      button('qcWithdraw', act({ do: 'withdraw', number: one }), tournament.rounds.length + 1),
      button('qcStillComing', act({ do: 'ignore', keys: f.keys })),
    ];
    case 'p43': case 'p45': return [];
    case 'p44': return [
      ...(p.page ? [button('qcRedecode', act({ do: 'redecode' }), p.page as string)] : []),
      button('qcGo', p.field === 'event' ? to('settings') : players),
    ];
    case 'p46': return [button('qcEnterResults', to('pairings'))];
    case 'p47': return [button('qcGo', players)];
    case 'p48': return [button('qcMoveMark', act({ do: 'mark', number: one }))];
    case 'p49': return p.code ? [button('qcAddNote', to('settings'))]
      : [...(p.isTitle ? [button('qcToTitle', act({ do: 'clubToTitle', numbers: f.players }))] : []), button('qcClear', act({ do: 'clearClubs', numbers: f.players }))];
    case 'p50': return [button('qcClearRatings', act({ do: 'clearRatings', numbers: f.players })), button('qcUpdateRatings', { ratings: true })];
    case 'p51': return [button('qcShortName', players)];
    case 'p52': return [button('qcMakeFormal', act({ do: 'kind', kind: '' }))];
    case 'q45': case 'q45one': return [
      ...(p.fed ? [button('qcToRegion', act({ do: 'region', numbers: f.players, federation: p.fed }), p.fed as string)] : []),
      button(f.id === 'q45' ? 'qcOneByOne' : 'qcGo', players),
    ];
    case 'q46': return [
      button('qcMakePairs', act({ do: 'pairs', on: true })),
      button('qcSplitTwo', act({ do: 'split', number: one })),
      button('qcOnePerson', act({ do: 'ignore', keys: f.keys })),
    ];
    default: return undefined;
  }
}
