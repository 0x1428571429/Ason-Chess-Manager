import { defineConfig } from '@playwright/test';
import { welcomed } from './e2e/welcomed';

// The web app build: real data kept in the browser, starting empty.
const port = Number(process.env.E2E_APP_PORT) || 4185;

export default defineConfig({
  testDir: 'e2e/app-mode',
  forbidOnly: !!process.env.CI,
  use: { baseURL: `http://localhost:${port}`, storageState: welcomed(port), channel: 'chrome', viewport: { width: 1280, height: 800 }, locale: 'en-US' },
  webServer: {
    command: `bun scripts/fonts.ts && bunx vite build --mode app --outDir e2e/dist-app && bunx vite preview --mode app --outDir e2e/dist-app --port ${port} --strictPort --bypass-lock`,
    url: `http://localhost:${port}`,
    timeout: 120_000,
  },
});
