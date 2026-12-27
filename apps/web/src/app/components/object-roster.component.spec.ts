import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const COMPONENT_PATH = resolve(import.meta.dirname, 'object-roster.component.ts');

describe('ObjectRosterComponent WCAG 2.2 target size (AUD-006)', () => {
  const source = readFileSync(COMPONENT_PATH, 'utf8');

  it('sets .jpl-btn min-height to at least 24px (SC 2.5.8)', () => {
    const ruleMatch = source.match(/\.jpl-btn\s*\{([^}]*)\}/);
    expect(ruleMatch).not.toBeNull();
    const heightMatch = ruleMatch?.[1]?.match(/min-height:\s*(\d+)px/);
    expect(heightMatch).not.toBeNull();
    const minHeight = Number(heightMatch?.[1]);
    expect(minHeight).toBeGreaterThanOrEqual(24);
  });

  it('keeps .collapse-btn min-height at least 24px (SC 2.5.8)', () => {
    const ruleMatch = source.match(/\.collapse-btn\s*\{([^}]*)\}/);
    expect(ruleMatch).not.toBeNull();
    const heightMatch = ruleMatch?.[1]?.match(/min-height:\s*(\d+)px/);
    expect(heightMatch).not.toBeNull();
    const minHeight = Number(heightMatch?.[1]);
    expect(minHeight).toBeGreaterThanOrEqual(24);
  });
});
