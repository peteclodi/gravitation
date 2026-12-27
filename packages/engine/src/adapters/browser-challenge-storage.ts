import type { ChallengeStoragePort } from '../domain/ports.js';

export const CHALLENGES_STORAGE_KEY = 'gravitation.challenges.v1';

/**
 * Browser `localStorage` adapter implementing {@link ChallengeStoragePort}.
 * Gracefully degrades to no-op when running outside a browser or when storage
 * access is blocked by privacy/quota policies.
 */
export class BrowserChallengeStorage implements ChallengeStoragePort {
  public constructor(private readonly key: string = CHALLENGES_STORAGE_KEY) {}

  public load(): string | null {
    try {
      if (typeof localStorage === 'undefined') {
        return null;
      }
      return localStorage.getItem(this.key);
    } catch {
      // Storage may be disabled in strict privacy modes.
      return null;
    }
  }

  public save(serialized: string): void {
    try {
      if (typeof localStorage === 'undefined') {
        return;
      }
      localStorage.setItem(this.key, serialized);
    } catch {
      // Ignore storage quota or private-mode errors.
    }
  }

  public clear(): void {
    try {
      if (typeof localStorage === 'undefined') {
        return;
      }
      localStorage.removeItem(this.key);
    } catch {
      // Ignore storage access errors.
    }
  }
}
