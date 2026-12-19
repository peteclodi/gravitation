import { resolve } from 'node:path';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  resolve: {
    alias: {
      '@gravitation/engine': resolve(import.meta.dirname, 'packages/engine/src/index.ts'),
    },
  },
  test: {
    environment: 'node',
    include: ['packages/**/*.spec.ts', 'apps/web/src/**/*.spec.ts'],
  },
});
