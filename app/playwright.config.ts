import { defineConfig } from '@playwright/test';
import { welcomed } from './e2e/welcomed';

// The spec's [W] and [P] cases, on the web build: the same screens and the same
// Rust core as the desktop app, in the Chrome that is already on the machine.
// Another port lets a second checkout run its cases at the same time.
const port = Number(process.env.E2E_PORT) || 4179;

export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  use: { baseURL: `http://localhost:${port}`, storageState: welcomed(port), channel: 'chrome', viewport: { width: 1280, height: 800 } },
  projects: [
    { name: 'window', testIgnore: /perf|app-mode/ },
    { name: 'perf', testMatch: /perf/ },
  ],
  webServer: {
    command: `bun scripts/fonts.ts && bunx vite build --mode web --outDir e2e/dist && bunx vite preview --mode web --outDir e2e/dist --port ${port} --strictPort --bypass-lock`,
    url: `http://localhost:${port}`,
    timeout: 120_000,
  },
});
