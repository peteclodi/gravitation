import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const COMPONENT_PATH = resolve(import.meta.dirname, 'celestial-dock.component.ts');

/**
 * Strips `@media (...) { ... }` blocks using brace balancing so base CSS rules
 * can be verified independently of responsive media queries.
 */
function stripMediaBlocks(css: string): string {
  let out = '';
  let i = 0;
  while (i < css.length) {
    const mediaIdx = css.indexOf('@media', i);
    if (mediaIdx === -1) {
      out += css.slice(i);
      break;
    }
    out += css.slice(i, mediaIdx);
    const openBrace = css.indexOf('{', mediaIdx);
    if (openBrace === -1) {
      break;
    }
    let depth = 1;
    let cursor = openBrace + 1;
    while (cursor < css.length && depth > 0) {
      if (css[cursor] === '{') depth++;
      else if (css[cursor] === '}') depth--;
      cursor++;
    }
    i = cursor;
  }
  return out;
}

describe('CelestialDockComponent desktop moon thumbnails (AUD-003)', () => {
  const source = readFileSync(COMPONENT_PATH, 'utf8');
  const stylesMatch = source.match(/styles:\s*\[\s*`([\s\S]*?)`\s*,?\s*\]/);
  const fullCss = stylesMatch?.[1] ?? '';
  const baseCss = stripMediaBlocks(fullCss);

  it.each(['.thumb-io', '.thumb-europa', '.thumb-ganymede', '.thumb-callisto', '.thumb-titan'])(
    'defines %s with a radial-gradient outside @media blocks',
    (selector) => {
      const escaped = selector.replace('.', '\\.');
      const ruleMatch = baseCss.match(new RegExp(`${escaped}\\s*\\{([^}]*)\\}`));
      expect(ruleMatch, `${selector} must exist outside @media`).not.toBeNull();
      expect(ruleMatch?.[1]).toContain('radial-gradient(');
    },
  );
});
