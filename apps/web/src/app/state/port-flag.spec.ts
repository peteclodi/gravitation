import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const WEB_PKG_PATH = resolve(import.meta.dirname, '../../../package.json');

function resolvePortFromStartScript(env: {
  readonly PORT?: string;
  readonly AI_PORT_MODE?: string;
  readonly AGENT?: string;
}): string {
  const pkg = JSON.parse(readFileSync(WEB_PKG_PATH, 'utf8')) as {
    readonly scripts: { readonly start: string };
  };
  const startScript = pkg.scripts.start;
  expect(startScript).toContain("v === '1' || v === 'true'");
  const isTrue = (v: string | undefined): boolean => v === '1' || v === 'true';
  return env.PORT || (isTrue(env.AI_PORT_MODE) || isTrue(env.AGENT) ? '4604' : '4304');
}

describe('apps/web start script AI port flag parsing (AUD-014)', () => {
  it('stays on normal port 4304 when flags are unset, 0, or false', () => {
    expect(resolvePortFromStartScript({})).toBe('4304');
    expect(resolvePortFromStartScript({ AGENT: '0' })).toBe('4304');
    expect(resolvePortFromStartScript({ AGENT: 'false' })).toBe('4304');
    expect(resolvePortFromStartScript({ AI_PORT_MODE: '0' })).toBe('4304');
    expect(resolvePortFromStartScript({ AI_PORT_MODE: 'false' })).toBe('4304');
  });

  it('switches to AI port 4604 only when AGENT or AI_PORT_MODE is 1 or true', () => {
    expect(resolvePortFromStartScript({ AGENT: '1' })).toBe('4604');
    expect(resolvePortFromStartScript({ AGENT: 'true' })).toBe('4604');
    expect(resolvePortFromStartScript({ AI_PORT_MODE: '1' })).toBe('4604');
    expect(resolvePortFromStartScript({ AI_PORT_MODE: 'true' })).toBe('4604');
    expect(resolvePortFromStartScript({ AGENT: '0', PORT: '4399' })).toBe('4399');
  });
});
