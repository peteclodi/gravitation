import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const SIMULATOR_PATH = resolve(import.meta.dirname, 'simulator-page.component.ts');
const RELATIVITY_LAB_PATH = resolve(
  import.meta.dirname,
  '../components/relativity-lab.component.ts',
);

describe('SimulatorPageComponent keyboard accessibility bindings (AUD-006)', () => {
  const source = readFileSync(SIMULATOR_PATH, 'utf8');
  const labSource = readFileSync(RELATIVITY_LAB_PATH, 'utf8');

  it('handles Y hotkey advertised by RelativityLab', () => {
    expect(labSource).toContain('Invert Controls (Y)');
    expect(source).toMatch(/case 'y':\s*this\.store\.toggleInvertControls\(\);/);
  });

  it('extends Escape to close ObjectRoster and BodyInspector as well as drawers', () => {
    const escapeBlock = source.match(/case 'escape':([\s\S]*?)break;/);
    expect(escapeBlock).not.toBeNull();
    const body = escapeBlock?.[1] ?? '';
    expect(body).toContain('this.store.armPlacement(null);');
    expect(body).toContain('this.store.closeLab();');
    expect(body).toContain('this.store.closeChallenges();');
    expect(body).toContain('this.store.closeControls();');
    expect(body).toContain('this.store.closeRoster();');
    expect(body).toContain('this.store.closeInspector();');
  });

  it('provides keyboard arrow orbit/pan and zoom alternatives (SC 2.5.7)', () => {
    expect(source).toContain("case 'ArrowLeft':");
    expect(source).toContain("case 'ArrowRight':");
    expect(source).toContain("case 'ArrowUp':");
    expect(source).toContain("case 'ArrowDown':");
    expect(source).toContain('this.store.orbitCamera(');
    expect(source).toContain('this.store.panCamera(');
    expect(source).toContain('this.store.zoomCamera(');
  });
});
