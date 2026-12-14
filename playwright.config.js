// @ts-check
import { defineConfig, devices } from '@playwright/test';

const URL = 'http://localhost:4173';

/** `npm run test:e2e`: builds the game, serves dist-web on :4173 with `vite preview` and runs the smoke test in Chromium. */
export default defineConfig({
  testDir: 'e2e',
  // In CI the github reporter turns failures (with the collected console errors) into annotations on the run.
  reporter: process.env.CI ? [['github'], ['list']] : 'list',
  use: { baseURL: URL },
  projects: [
    {
      name: 'chromium',
      use: {
        ...devices['Desktop Chrome'],
        // Headless Chromium has no GPU: WebGL2 runs on SwiftShader.
        launchOptions: { args: ['--enable-unsafe-swiftshader', '--use-angle=swiftshader'] },
      },
    },
  ],
  webServer: {
    command: 'npm run build && npx vite preview --port 4173 --strictPort',
    url: URL,
    timeout: 600000,
    reuseExistingServer: !process.env.CI,
  },
});
