// The words of a notification (S30): the core says what happened, this says it.
import { LANGUAGES, type Key, type Language } from './i18n';

export type Message =
  | { type: 'pairing'; round: number; board: number; white: boolean; opponent: string; rating: number | null }
  | { type: 'repaired'; round: number; board: number; white: boolean; opponent: string; oldBoard: number; boardOnly: boolean }
  | { type: 'result'; round: number; outcome: 'win' | 'draw' | 'loss'; points: number; rank: number; corrected: boolean }
  | { type: 'reminder'; round: number; board: number; minutes: number }
  | { type: 'announcement'; text: string }
  | { type: 'registration'; promoted: boolean; place: number };

const fill = (language: Language, key: Key, values: Record<string, string | number>) =>
  LANGUAGES[language].text[key].replace(/\{(\w+)\}/g, (_, name: string) => String(values[name] ?? ''));

export function messageText(language: Language, m: Message): string {
  const say = (key: Key, values: Record<string, string | number> = {}) => fill(language, key, values);
  switch (m.type) {
    case 'pairing': {
      const key: Key = m.white ? 'msgPairingWhite' : 'msgPairingBlack';
      const values = { round: m.round, board: m.board, opponent: m.opponent, rating: m.rating ?? '' };
      // An unrated opponent has no brackets after the name.
      const text = m.rating ? LANGUAGES[language].text[key] : LANGUAGES[language].text[key].replace(/\s*[（(]\{rating\}[）)]/, '');
      return text.replace(/\{(\w+)\}/g, (_, name: keyof typeof values) => String(values[name]));
    }
    case 'repaired':
      return m.boardOnly
        ? say('msgMoved', { round: m.round, old: m.oldBoard, board: m.board })
        : say(m.white ? 'msgRepairedWhite' : 'msgRepairedBlack', { round: m.round, board: m.board, opponent: m.opponent });
    case 'result':
      return say(m.corrected ? 'msgCorrected' : 'msgResult', {
        round: m.round, outcome: say(({ win: 'outWin', draw: 'outDraw', loss: 'outLoss' } as const)[m.outcome]), points: m.points, rank: m.rank,
      });
    case 'reminder': return say('msgReminder', { round: m.round, minutes: m.minutes, board: m.board });
    case 'announcement': return m.text;
    case 'registration': return m.promoted ? say('msgPromoted', { place: m.place }) : say('msgAccepted');
  }
}

/** Every message ends with the way out of it. */
export const withUnsubscribe = (language: Language, m: Message, link: string) =>
  `${messageText(language, m)}\n${fill(language, 'msgUnsubscribe', { link })}`;
