import en from '../demo/en.json';
import zh from '../demo/zh.json';
import type { Language } from './languages';
import type { Tournament } from './api';

const NAMES = {
  zh: { registering: '示例 · 报名中', running: '示例 · 进行中', finished: '示例 · 已结束', large: '示例 · 千人大赛' },
  en: { registering: 'Sample · Registering', running: 'Sample · Playing', finished: 'Sample · Finished', large: 'Sample · 1000 players' },
};

/** Made-up tournaments at each stage, built from the demo's invented players,
 *  so that every step can be tried without typing anything. */
export function samples(language: Language): Tournament[] {
  const chinese = language.startsWith('zh');
  const seed = (chinese ? zh : en) as unknown as Tournament[];
  const names = NAMES[chinese ? 'zh' : 'en'];
  const copy = () => structuredClone(seed[0]);

  const registering = copy();
  Object.assign(registering, { name: names.registering, rounds: [], players: registering.players.slice(0, 8) });

  const running = copy();
  running.name = names.running;
  running.registrations = [];

  const finished = copy();
  finished.name = names.finished;
  finished.roundsPlanned = finished.rounds.length;
  finished.registrations = [];
  for (const round of finished.rounds) {
    round.boards.forEach((board, i) => { board.result ??= (['whiteWins', 'draw', 'blackWins'] as const)[i % 3]; });
  }

  const large = copy();
  const base = large.players;
  Object.assign(large, {
    name: names.large, rounds: [], registrations: [], roundsPlanned: 9,
    players: Array.from({ length: 1000 }, (_, i) => ({
      ...base[i % base.length],
      name: `${base[i % base.length].name} ${i + 1}`, title: '', rating: 2400 - i, requested: {},
      withdrawn: false, paid: false, present: false, reference: '',
    })),
  });
  return [registering, running, finished, large];
}
