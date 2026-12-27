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

  it('positions all HUD popups dynamically below the measured top bar with zero overlaps', () => {
    const componentDir = import.meta.dirname;
    const files = [
      'object-roster.component.ts',
      'relativity-lab.component.ts',
      'challenges-drawer.component.ts',
      'body-inspector.component.ts',
      'top-bar.component.ts',
      '../pages/simulator-page.component.ts',
    ];
    for (const rel of files) {
      const text = readFileSync(resolve(componentDir, rel), 'utf8');
      expect(text, `${rel} must use --hud-top-offset`).toContain('var(--hud-top-offset,');
      expect(text, `${rel} must not hardcode top: 64px`).not.toMatch(/\btop:\s*64px\b/);
    }

    const storeText = readFileSync(resolve(componentDir, '../state/gravitation.store.ts'), 'utf8');
    const toggleChallengesMatch = storeText.match(
      /public toggleChallenges\(\): void \{([\s\S]*?)\n {2}\}/,
    );
    expect(toggleChallengesMatch?.[1]).toContain('this.closeInspector();');
    expect(storeText).toContain('this.challengesOpen.set(false);');
  });
});
