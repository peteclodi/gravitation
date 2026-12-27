import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const COMPONENT_PATH = resolve(import.meta.dirname, 'challenges-drawer.component.ts');
const STYLES_PATH = resolve(import.meta.dirname, '../../styles.css');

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

function extractToken(cssBlock: string, tokenName: string): string {
  const match = cssBlock.match(new RegExp(`${tokenName}:\\s*(#[0-9a-fA-F]{6})`));
  if (match?.[1] === undefined) {
    throw new Error(`Missing hex token ${tokenName}`);
  }
  return match[1];
}

describe('ChallengesDrawerComponent WCAG 2.2 contrast (AUD-006, AUD-013)', () => {
  const source = readFileSync(COMPONENT_PATH, 'utf8');
  const styles = readFileSync(STYLES_PATH, 'utf8');

  it('uses semantic theme tokens without low opacity and passes >= 4.5:1 in Dark and Light themes', () => {
    const ruleMatch = source.match(/\.zone-pill\s*\{([^}]*)\}/);
    expect(ruleMatch).not.toBeNull();
    const body = ruleMatch?.[1] ?? '';
    expect(body).not.toMatch(/opacity:\s*0?\.[0-8]/);
    expect(body).toContain('var(--zone-pill-fg)');
    expect(body).toContain('var(--zone-pill-bg)');

    const darkBlock = styles.match(/:root\s*\{([^}]*)\}/)?.[1] ?? '';
    const lightBlock = styles.match(/:root\[data-theme='light'\]\s*\{([^}]*)\}/)?.[1] ?? '';

    const darkRatio = contrastRatio(
      extractToken(darkBlock, '--zone-pill-fg'),
      extractToken(darkBlock, '--zone-pill-bg'),
    );
    const lightRatio = contrastRatio(
      extractToken(lightBlock, '--zone-pill-fg'),
      extractToken(lightBlock, '--zone-pill-bg'),
    );

    expect(darkRatio).toBeGreaterThanOrEqual(4.5);
    expect(lightRatio).toBeGreaterThanOrEqual(4.5);
  });
});
