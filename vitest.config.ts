import { resolve } from 'node:path';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  resolve: {
    alias: [
      {
        find: '@gravitation/engine/core',
        replacement: resolve(import.meta.dirname, 'packages/engine/src/core.ts'),
      },
      {
        find: '@gravitation/engine',
        replacement: resolve(import.meta.dirname, 'packages/engine/src/index.ts'),
      },
    ],
  },
  test: {
    environment: 'node',
    include: ['packages/**/*.spec.ts', 'apps/web/src/**/*.spec.ts'],
  },
});
