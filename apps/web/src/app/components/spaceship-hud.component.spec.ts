import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const COMPONENT_PATH = resolve(import.meta.dirname, 'spaceship-hud.component.ts');

describe('SpaceshipHudComponent keyboard thrust handlers (AUD-006)', () => {
  const source = readFileSync(COMPONENT_PATH, 'utf8');

  it('binds keydown, keyup, and blur handlers on Fwd (W) and Rev (S) buttons', () => {
    expect(source).toContain('(keydown)="onThrustKeyDown($event, 1)"');
    expect(source).toContain('(keydown)="onThrustKeyDown($event, -1)"');
    expect(source.match(/\(keyup\)="onThrustKeyUp\(\$event\)"/g)?.length).toBe(2);
    expect(source.match(/\(blur\)="store\.setSpaceshipThrust\(0, 0, 0\)"/g)?.length).toBe(2);
  });

  it('activates thrust on Enter or Space and releases on keyup', () => {
    expect(source).toContain("event.key === 'Enter' || event.code === 'Space'");
    expect(source).toContain('this.store.setSpaceshipThrust(forward, 0, 0)');
    expect(source).toContain('this.store.setSpaceshipThrust(0, 0, 0)');
  });
});
