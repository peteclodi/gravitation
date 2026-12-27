import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { defineConfig, devices } from '@playwright/test';

interface PortsJson {
  readonly apps: {
    readonly frontend: {
      readonly port: number;
      readonly aiPort: number;
      readonly host: string;
    };
  };
}

const portsConfig = JSON.parse(
  readFileSync(resolve(import.meta.dirname, 'ports.json'), 'utf8'),
) as PortsJson;
const fe = portsConfig.apps.frontend;
const useAiPort =
  process.env.AI_PORT_MODE === '1' ||
  process.env.AI_PORT_MODE === 'true' ||
  process.env.AGENT === '1' ||
  process.env.AGENT === 'true';
const port = Number(process.env.PORT || (useAiPort ? fe.aiPort : fe.port));
const baseURL = `http://${fe.host}:${port}`;

export default defineConfig({
  testDir: './e2e',
  timeout: 45_000,
  expect: {
    timeout: 15_000,
  },
  fullyParallel: false,
  workers: 1,
  retries: 0,
  reporter: [['list'], ['json', { outputFile: 'test-results/playwright-report.json' }]],
  use: {
    baseURL,
    headless: true,
    serviceWorkers: 'block',
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    launchOptions: {
      args: [
        '--use-gl=angle',
        '--use-angle=swiftshader-webgl',
        '--enable-unsafe-swiftshader',
        '--ignore-gpu-blocklist',
      ],
    },
  },
  projects: [
    {
      name: 'chromium',
      use: { ...devices['Desktop Chrome'] },
    },
  ],
  webServer: {
    command: 'node e2e/static-server.mjs',
    url: baseURL,
    reuseExistingServer: !process.env.CI,
    timeout: 30_000,
    env: {
      ...process.env,
      AGENT: '1',
      PORT: String(port),
    },
  },
});
