// S29: the control panel of the hall's screen.
import { useEffect, useState } from 'react';
import { invoke } from '../lib/api';
import { COLUMNS, FONTS, loadSettings, PAGES, saveSettings, THEMES, type Column, type PageKind, type Preset, type Settings, type ShowData, presetFor } from '../lib/show';
import { loadControl, saveControl } from '../lib/showControl';
import { screenLanguage, type Key, type Translate } from '../lib/i18n';
import { Btn } from '../components/ui';
import { Show } from './screen/Show';
import { sampleData } from './screen/sample';

const PAGE_NAMES: Record<PageKind, Key> = { pairings: 'pairings', finder: 'shFinder', standings: 'standings', countdown: 'shCountdown', notice: 'shNotice', results: 'shResults', checkin: 'shCheckin', live: 'shLive', sponsors: 'shSponsors' };
const PRESET_NAMES: Record<Preset, Key> = { before: 'shBefore', during: 'shDuring', checkin: 'shCheckin' };
const COLUMN_NAMES: Record<Column, Key> = { rating: 'rating', unit: 'shUnit', id: 'shId', tieBreak: 'shTie' };
const FONT_NAMES = { standard: 'shStandard', large: 'shLarge', xlarge: 'shXlarge' } as const;
const THEME_NAMES = { light: 'shLight', dark: 'shDark', contrast: 'shContrast', event: 'shEventColor' } as const;
const LARGEST_IMAGE = 500_000;

export function ShowPanel({ t, index }: { t: Translate; index: number }) {
  const [s, setSettings] = useState(loadSettings);
  const [control, setControl] = useState(loadControl);
  const [editing, setEditing] = useState<Preset>(s.preset ?? 'before');
  const [data, setData] = useState<ShowData>(sampleData);
  const [sample, setSample] = useState(false);
  const [preview, setPreview] = useState(false);
  const [displays, setDisplays] = useState<string[]>([]);
  const [display, setDisplay] = useState(-1);
  const [boards, setBoards] = useState(s.boards.join(','));
  const [lan, setLan] = useState<string | null>(null);
  const [failed, setFailed] = useState('');
  const change = (next: Partial<Settings>) => {
    const all = { ...s, ...next };
    setSettings(all);
    saveSettings(all);
    if (lan) void invoke('set_screen', { index, settings: all, language: screenLanguage() });
  };
  useEffect(() => {
    void invoke<ShowData>('screen_data', { index, options: { hide: s.hide } }).then(setData);
    void invoke<string[]>('displays').then(setDisplays, () => setDisplays([]));
    void invoke<string | null>('screen_sharing', { index }).then(setLan, () => setLan(null));
  }, [index, s.hide]);
  const list = s.playlists[editing];
  const setList = (next: typeof list) => change({ playlists: { ...s.playlists, [editing]: next } });
  const serve = (on: boolean) => void invoke<string | null>('set_screen', { index: on ? index : null, settings: s, language: screenLanguage() }).then(
    (url) => { setLan(url); setFailed(''); },
    (reason) => setFailed(String(reason)),
  );
  const open = () => {
    change({ preset: editing });
    void invoke('open_screen', { index, display: display < 0 ? null : display });
  };
  const sponsor = (file: File | undefined) => {
    if (!file || file.size > LARGEST_IMAGE || !file.type.startsWith('image/')) return;
    const reader = new FileReader();
    reader.onload = () => change({ sponsors: [...s.sponsors, String(reader.result)] });
    reader.readAsDataURL(file);
  };
  return (
    <div className="show-panel">
      <label>{t('shDisplay')}
        <select value={display} onChange={(e) => setDisplay(Number(e.target.value))}>
          <option value={-1}>—</option>
          {displays.map((name, i) => <option key={i} value={i}>{name}</option>)}
        </select>
      </label>
      <label>{t('shPreset')}
        <select value={editing} onChange={(e) => { setEditing(e.target.value as Preset); change({ preset: e.target.value as Preset }); }}>
          {(Object.keys(PRESET_NAMES) as Preset[]).map((p) => <option key={p} value={p}>{t(PRESET_NAMES[p])}</option>)}
        </select>
      </label>
      <label className="check"><input type="checkbox" checked={s.auto} onChange={(e) => change({ auto: e.target.checked })} />{t('shAuto')}{s.auto && ` (${t(PRESET_NAMES[presetFor(data)])})`}</label>
      <fieldset>
        <legend>{t('shPlaylist')}</legend>
        {list.map((slide, i) => (
          <div key={`${i} ${slide.page}`}>
            <span>{t(PAGE_NAMES[slide.page])}</span>{' '}
            <input type="number" min={3} max={600} value={slide.seconds} aria-label={`${t(PAGE_NAMES[slide.page])} ${t('shSeconds')}`}
              onChange={(e) => setList(list.map((x, at) => (at === i ? { ...x, seconds: Math.min(600, Math.max(3, Number(e.target.value) || 15)) } : x)))} />
            <Btn onClick={() => setList(list.filter((_, at) => at !== i))}>{t('shRemove')}</Btn>
          </div>
        ))}
        <select value="" aria-label={t('shAdd')} onChange={(e) => setList([...list, { page: e.target.value as PageKind, seconds: 15 }])}>
          <option value="">+ {t('shAdd')}</option>
          {PAGES.map((p) => <option key={p} value={p}>{t(PAGE_NAMES[p])}</option>)}
        </select>
      </fieldset>
      <label>{t('shFont')}
        <select value={s.font} onChange={(e) => change({ font: e.target.value as Settings['font'] })}>{FONTS.map((f) => <option key={f} value={f}>{t(FONT_NAMES[f])}</option>)}</select>
      </label>
      <label>{t('shTheme')}
        <select value={s.theme} onChange={(e) => change({ theme: e.target.value as Settings['theme'] })}>{THEMES.map((f) => <option key={f} value={f}>{t(THEME_NAMES[f])}</option>)}</select>
      </label>
      <fieldset>
        <legend>{t('shHide')}</legend>
        {COLUMNS.map((c) => (
          <label key={c} className="check"><input type="checkbox" checked={s.hide.includes(c)} onChange={(e) => change({ hide: e.target.checked ? [...s.hide, c] : s.hide.filter((x) => x !== c) })} />{t(COLUMN_NAMES[c])}</label>
        ))}
      </fieldset>
      <label>{t('shStartTime')}<input type="time" value={s.startTime} onChange={(e) => change({ startTime: e.target.value })} /></label>
      <label>{t('shAnnouncement')}<input value={s.announcement} maxLength={300} onChange={(e) => change({ announcement: e.target.value })} /></label>
      <label>{t('shSponsors')}<span className="file button button--sm button--secondary">{t('openFile')}<input type="file" accept="image/*" onChange={(e) => sponsor(e.target.files?.[0])} /></span></label>
      {s.sponsors.length > 0 && <Btn onClick={() => change({ sponsors: [] })}>{t('shRemove')} ({s.sponsors.length})</Btn>}
      <label>{t('shBoards')}<input value={boards} onChange={(e) => { setBoards(e.target.value); change({ boards: e.target.value.split(/[^0-9]+/).map(Number).filter((n) => n > 0).slice(0, 20) }); }} /></label>
      <label>{t('shEboard')}<input value={s.eboard} onChange={(e) => change({ eboard: e.target.value })} /></label>
      <p>
        <Btn variant="primary" onClick={open}>{t('shStart')}</Btn>{' '}
        <Btn onClick={() => setControl(saveControl({ ...control, paused: !control.paused }))}>{t(control.paused ? 'shResume' : 'shPause')}</Btn>{' '}
        <Btn onClick={() => setControl(saveControl({ ...control, skip: control.skip + 1 }))}>{t('shNext')}</Btn>{' '}
        <Btn onClick={() => { setPreview(!preview); setSample(false); }}>{t('shPreview')}</Btn>{' '}
        <Btn onClick={() => { setPreview(!(preview && sample)); setSample(true); }}>{t('shSample')}</Btn>
      </p>
      {preview && <div className="show-preview"><Show data={sample ? sampleData : data} settings={s} language={screenLanguage()} paused={control.paused} skip={control.skip} /></div>}
      <p>{t('shLan')} <Btn onClick={() => serve(!lan)}>{t(lan ? 'shLanOff' : 'shLanOn')}</Btn> {lan && <code>{lan}screen</code>}</p>
      {failed && <p className="error" role="alert">{failed}</p>}
    </div>
  );
}
