// The rules of online registration (S21): amounts recorded, never charged.
import type { Form } from '../lib/api';
import type { Rules } from '../lib/signup';
import type { ViewProps } from './Players';

const cents = (text: string) => Math.max(0, Math.round(+text * 100)) || 0;
const extrasText = (rules: Rules) => (rules.extras ?? []).map((e) => `${e.label} = ${e.cents / 100}`).join('\n');
const extrasOf = (text: string) => text.split('\n').flatMap((line) => {
  const [label, amount = ''] = line.split(/[=＝]/);
  return label.trim() ? [{ label: label.trim(), cents: cents(amount.trim()) }] : [];
});

export function SignupSettings({ t, form, setForm, team }: Pick<ViewProps, 't'> & { form: Form; setForm: (next: Form) => void; team: boolean }) {
  const rules = form.rules ?? {};
  const set = (part: Partial<Rules>) => setForm({ ...form, rules: { ...rules, ...part } });
  const amount = (key: 'feeCents' | 'familyOffCents' | 'earlyOffCents', label: 'suFeeEntry' | 'suFamilyOff' | 'suEarlyOff') => (
    <label>{t(label)}<input type="number" min={0} step="0.01" value={rules[key] ? rules[key]! / 100 : ''} onChange={(e) => set({ [key]: cents(e.target.value) })} /></label>
  );
  const minutes = (key: 'holdMinutes' | 'checkInMinutes', label: 'suHold' | 'suCheckInMinutes') => (
    <label>{t(label)}<input type="number" min={0} value={rules[key] ?? ''} placeholder="30"
      onChange={(e) => set({ [key]: e.target.value === '' ? null : Math.max(0, Math.floor(+e.target.value)) })} /></label>
  );
  const check = (checked: boolean, label: 'suTitledFree' | 'suManual' | 'suWaitlist' | 'suRemoteCounts' | 'suSeekers', change: (on: boolean) => void) => (
    <label className="check"><input type="checkbox" checked={checked} onChange={(e) => change(e.target.checked)} />{t(label)}</label>
  );
  return (
    <section className="settings">
      <h2>{t('suRules')}</h2>
      {amount('feeCents', 'suFeeEntry')}
      <label>{t('suExtras')}<textarea rows={2} defaultValue={extrasText(rules)} onChange={(e) => set({ extras: extrasOf(e.target.value) })} /></label>
      {amount('familyOffCents', 'suFamilyOff')}
      <label>{t('suFamilyPercent')}<input type="number" min={0} max={100} value={rules.familyOffPercent || ''} onChange={(e) => set({ familyOffPercent: Math.min(100, Math.max(0, Math.floor(+e.target.value))) || 0 })} /></label>
      <label>{t('suEarlyUntil')}<input type="date" value={rules.earlyUntil ?? ''} onChange={(e) => set({ earlyUntil: e.target.value })} /></label>
      {amount('earlyOffCents', 'suEarlyOff')}
      {check(!!rules.titledFree, 'suTitledFree', (titledFree) => set({ titledFree }))}
      {minutes('holdMinutes', 'suHold')}
      {check(!!rules.confirmManually, 'suManual', (confirmManually) => set({ confirmManually }))}
      {check(!rules.noWaitlist, 'suWaitlist', (on) => set({ noWaitlist: !on }))}
      <label>{t('suFirstRound')}<input type="datetime-local" value={rules.firstRoundAt ?? ''} onChange={(e) => set({ firstRoundAt: e.target.value })} /></label>
      {minutes('checkInMinutes', 'suCheckInMinutes')}
      {check(!!rules.remoteCounts, 'suRemoteCounts', (remoteCounts) => set({ remoteCounts }))}
      {team && check(!!rules.teamSeekers, 'suSeekers', (teamSeekers) => set({ teamSeekers }))}
    </section>
  );
}
