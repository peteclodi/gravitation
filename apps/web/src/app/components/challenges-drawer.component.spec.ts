import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const COMPONENT_PATH = resolve(import.meta.dirname, 'challenges-drawer.component.ts');

function relativeLuminance(hex: string): number {
  const clean = hex.replace('#', '');
  const r = parseInt(clean.slice(0, 2), 16) / 255;
  const g = parseInt(clean.slice(2, 4), 16) / 255;
  const b = parseInt(clean.slice(4, 6), 16) / 255;
  const toLinear = (c: number): number =>
    c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  return 0.2126 * toLinear(r) + 0.7152 * toLinear(g) + 0.0722 * toLinear(b);
}

function contrastRatio(fgHex: string, bgHex: string): number {
  const l1 = relativeLuminance(fgHex);
  const l2 = relativeLuminance(bgHex);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

describe('ChallengesDrawerComponent WCAG 2.2 contrast (AUD-006)', () => {
  const source = readFileSync(COMPONENT_PATH, 'utf8');

  it('does not dim inactive .zone-pill with low opacity and maintains >= 4.5:1 contrast', () => {
    const ruleMatch = source.match(/\.zone-pill\s*\{([^}]*)\}/);
    expect(ruleMatch).not.toBeNull();
    const body = ruleMatch?.[1] ?? '';
    expect(body).not.toMatch(/opacity:\s*0?\.[0-8]/);

    const fgMatch = body.match(/color:\s*(#[0-9a-fA-F]{6})/);
    expect(fgMatch).not.toBeNull();
    const fgHex = fgMatch?.[1] ?? '#000000';
    // Effective dark glass background over --bg-cosmos (#03050c).
    const ratio = contrastRatio(fgHex, '#101a2e');
    expect(ratio).toBeGreaterThanOrEqual(4.5);
  });
});
