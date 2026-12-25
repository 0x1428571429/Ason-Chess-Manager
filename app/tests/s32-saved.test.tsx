// S32: what an export leaves on the screen. The desktop's commands are stood in
// for; the window is the real component.
import { afterAll, beforeAll, expect, mock, test } from 'bun:test';
import { GlobalRegistrator } from '@happy-dom/global-registrator';

const asked: [string, unknown][] = [];
mock.module('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args: unknown) => {
    asked.push([command, args]);
    return command === 'report' ? { text: 'x' } : `/home/arbiter/Downloads/Club Open ${command}.csv`;
  },
}));

let act: typeof import('react').act;
beforeAll(async () => {
  GlobalRegistrator.register();
  (window as unknown as Record<string, unknown>).__TAURI_INTERNALS__ = {};
  (globalThis as unknown as Record<string, unknown>).IS_REACT_ACT_ENVIRONMENT = true;
  ({ act } = await import('react'));
});
afterAll(() => GlobalRegistrator.unregister());

test('S32 T-C-20 after every kind of export the file is named and its folder can be opened', async () => {
  const { createRoot } = await import('react-dom/client');
  const { createElement } = await import('react');
  const { Saved } = await import('../src/views/Saved');
  const { invoke } = await import('../src/lib/api');
  const { SAVES } = await import('../src/lib/saved');
  const at = document.body.appendChild(document.createElement('div'));
  const root = createRoot(at);
  act(() => root.render(createElement(Saved, { t: ((key: string) => key) as never })));
  await act(async () => void await invoke('report', {}));
  expect(at.textContent).toBe('');
  // The commands the desktop writes files with.
  for (const command of SAVES) {
    await act(async () => void await invoke(command, {}));
    const path = `/home/arbiter/Downloads/Club Open ${command}.csv`;
    expect(at.textContent).toContain(path);
    const open = [...at.querySelectorAll('button')].find((b) => b.textContent === 'openFolder')!;
    await act(async () => void open.click());
    expect(asked.at(-1)).toEqual(['reveal_file', { path }]);
  }
  act(() => root.unmount());
});

test('S32 T-C-20 every command of the desktop that writes a file is announced', async () => {
  // A new command that answers with a path has to be added to the list.
  const { SAVES } = await import('../src/lib/saved');
  const writers: string[] = [];
  for (const name of new Bun.Glob('*.rs').scanSync(new URL('../src-tauri/src', import.meta.url).pathname)) {
    const text = await Bun.file(new URL(`../src-tauri/src/${name}`, import.meta.url)).text();
    for (const [, command, body] of text.matchAll(/#\[tauri::command[^\]]*\]\s*pub fn (\w+)([\s\S]*?)\n}/g)) {
      if (/\bdownload\(&app/.test(body!)) writers.push(command!);
    }
  }
  expect(writers.sort()).toEqual([...SAVES].sort());
});
