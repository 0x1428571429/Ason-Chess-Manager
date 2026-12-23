import { defineConfig } from '@playwright/test';

// The spec's [W] and [P] cases, on the web build: the same screens and the same
// Rust core as the desktop app, in the Chrome that is already on the machine.
export default defineConfig({
  testDir: 'e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  use: { baseURL: 'http://localhost:4179', channel: 'chrome', viewport: { width: 1280, height: 800 } },
  projects: [
    { name: 'window', testIgnore: /perf/ },
    { name: 'perf', testMatch: /perf/ },
  ],
  webServer: {
    command: 'bunx vite build --mode web --outDir e2e/dist && bunx vite preview --mode web --outDir e2e/dist --port 4179 --strictPort',
    url: 'http://localhost:4179',
    timeout: 120_000,
  },
});
