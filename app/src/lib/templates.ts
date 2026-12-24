import { invoke, type CardStyle, type Form, type Info, type System, type TieBreak, type Tournament } from './api';
import { change } from './shelf';
import { drawCard } from './card';
import { applyPrintPrefs, printPrefs, type PrintPrefs } from './print';
import { PRESETS } from './ties';
import { LANGUAGES, translator, type Key, type Language } from './i18n';

/** Everything about a tournament that the next one of its kind repeats: no
 *  players, no results, no dates. Also the file organizers pass to each other. */
export interface Template {
  format: 'open-pairing.template';
  version: 1;
  name: string;
  system: System;
  rounds: number;
  cycles: number;
  protectClub: boolean;
  accelerated: boolean;
  tieBreaks: TieBreak[];
  info: Partial<Info>;
  form: Form;
  card: CardStyle;
  /** How lists are printed: templates, columns and paper. */
  print?: PrintPrefs;
}

export const emptyForm: Form = { fields: {}, questions: [], cap: 0, fee: '', deadline: '', payLink: '', payNote: '', venue: '', mapLink: '' };
const emptyCard: CardStyle = { template: 'board', headline: '', note: '', accent: '', custom: '', svg: '' };

const basic = (system: System, rounds: number, timeControl: string, card: string, more: Partial<Template> = {}): Template => ({
  format: 'open-pairing.template', version: 1, name: '', system, rounds, cycles: 1, protectClub: false, accelerated: false,
  tieBreaks: [], info: { timeControl }, form: emptyForm, card: { ...emptyCard, template: card }, ...more,
});

export const BUILT_IN: { key: Key; template: Template }[] = [
  { key: 'classicOpen', template: basic('swiss', 9, '90+30', 'board') },
  { key: 'rapidDay', template: basic('swiss', 7, '15+10', 'clock') },
  { key: 'blitzNight', template: basic('swiss', 9, '3+2', 'clock') },
  { key: 'youth', template: basic('swiss', 7, '60+30', 'knight', { protectClub: true, form: { ...emptyForm, fields: { club: 'required' } } }) },
  { key: 'clubRound', template: basic('roundRobin', 1, '90+30', 'scoresheet') },
];

export function fromTournament(t: Tournament, name = t.name): Template {
  const { organizer, arbiter, arbiterFideId, deputyArbiters, city, federation, timeControl, prizes } = t.info;
  return {
    format: 'open-pairing.template', version: 1, name, system: t.system, rounds: t.roundsPlanned, cycles: t.cycles,
    protectClub: t.protectClub, accelerated: t.accelerated, tieBreaks: t.tieBreaks,
    info: { organizer, arbiter, arbiterFideId, deputyArbiters, city, federation, timeControl, prizes },
    form: { ...t.form, deadline: '' }, card: { ...t.card, svg: '' }, print: printPrefs(),
  };
}

/** A file from someone else: only a template of this version, filled out with defaults. */
export function parseTemplate(text: string): Template | null {
  try {
    const t = JSON.parse(text) as Template;
    if (t.format !== 'open-pairing.template' || t.version !== 1 || typeof t.name !== 'string') return null;
    return {
      ...basic('swiss', 5, '', 'board'), ...t,
      system: t.system === 'roundRobin' ? 'roundRobin' : 'swiss',
      info: { ...t.info }, card: { ...emptyCard, ...t.card, svg: '' },
      form: { ...emptyForm, ...t.form, questions: Array.isArray(t.form?.questions) ? t.form.questions : [] },
    };
  } catch {
    return null;
  }
}

const KEY = 'templates';
export function savedTemplates(): Template[] {
  try {
    return (JSON.parse(localStorage.getItem(KEY) ?? '[]') as unknown[]).map((t) => parseTemplate(JSON.stringify(t))).filter((t) => !!t);
  } catch {
    return [];
  }
}
export function storeTemplates(list: Template[]) {
  localStorage.setItem(KEY, JSON.stringify(list));
}

const blankInfo: Info = { organizer: '', arbiter: '', city: '', federation: '', startDate: '', endDate: '', timeControl: '', prizes: '', arbiterFideId: '', deputyArbiters: '', roundDates: '' };
export const described = (template: Template, name: string) => ({ name, info: { ...blankInfo, ...template.info } });

/** Creates the tournament a template describes and returns every tournament. */
export async function createFrom(template: Template, name: string, language: Language) {
  if (template.print) applyPrintPrefs(template.print);
  const all = await invoke<Tournament[]>('create', { name, system: template.system, rounds: template.rounds });
  const index = all.length - 1;
  const { info } = described(template, name);
  await invoke('set_options', {
    index, info, rounds: template.rounds, cycles: template.cycles, protectClub: template.protectClub,
    accelerated: template.accelerated, rateSpecial: false,
    // A new event starts with the recommended list for its system.
    tieBreaks: template.tieBreaks.length ? template.tieBreaks : PRESETS.find((p) => p.system === template.system)!.list,
  });
  const card = { ...template.card, svg: drawCard(template.card, { ...all[index], info }, translator(language)('heading'), '', LANGUAGES[language].rtl) };
  const made = await invoke<Tournament[]>('set_form', { index, form: template.form, card });
  await change({ born: { index } });
  return made;
}
