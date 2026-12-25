import eslint from '@eslint/js';
import globals from 'globals';
import tseslint from 'typescript-eslint';

export default tseslint.config(
  eslint.configs.recommended,
  ...tseslint.configs.recommendedTypeChecked,
  {
    languageOptions: {
      globals: {
        ...globals.browser,
        ...globals.node,
      },
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    rules: {
      '@typescript-eslint/no-explicit-any': 'error',
      '@typescript-eslint/explicit-function-return-type': ['error', { allowExpressions: true }],
      '@typescript-eslint/no-unused-vars': [
        'error',
        { argsIgnorePattern: '^_', varsIgnorePattern: '^_' },
      ],
      'no-eval': 'error',
      'no-implied-eval': 'error',
      'no-new-func': 'error',
      'no-alert': 'error',
      'no-restricted-properties': [
        'error',
        {
          property: 'innerHTML',
          message: 'Use safe DOM APIs (textContent / createElement) instead of innerHTML.',
        },
        {
          property: 'outerHTML',
          message: 'Use safe DOM APIs instead of outerHTML.',
        },
        {
          property: 'insertAdjacentHTML',
          message: 'Use safe DOM APIs instead of insertAdjacentHTML.',
        },
      ],
    },
  },
  {
    ignores: [
      '**/node_modules/**',
      '**/dist/**',
      '**/pkg/**',
      '**/target/**',
      'vendor/**',
      '**/.angular/**',
      'apps/android-native/android/**',
      'apps/desktop-native/**',
      'eslint.config.mjs',
      'vitest.config.ts',
    ],
  },
);
