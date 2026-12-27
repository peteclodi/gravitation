import { computed, Injectable, signal } from '@angular/core';

export enum ThemeMode {
  System = 'system',
  Light = 'light',
  Dark = 'dark',
}

export enum ResolvedTheme {
  Light = 'light',
  Dark = 'dark',
}

export const THEME_STORAGE_KEY = 'gravitation.theme.v1';

function readStoredMode(): ThemeMode {
  try {
    if (typeof localStorage === 'undefined') {
      return ThemeMode.System;
    }
    const raw = localStorage.getItem(THEME_STORAGE_KEY);
    if (raw === ThemeMode.Light || raw === ThemeMode.Dark || raw === ThemeMode.System) {
      return raw;
    }
  } catch {
    // Storage may be disabled in strict privacy modes.
  }
  return ThemeMode.System;
}

function detectSystemTheme(): ResolvedTheme {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') {
    return ResolvedTheme.Dark;
  }
  return window.matchMedia('(prefers-color-scheme: light)').matches
    ? ResolvedTheme.Light
    : ResolvedTheme.Dark;
}

@Injectable({ providedIn: 'root' })
export class ThemeService {
  public readonly mode = signal<ThemeMode>(readStoredMode());
  private readonly systemTheme = signal<ResolvedTheme>(detectSystemTheme());

  public readonly resolvedTheme = computed<ResolvedTheme>(() => {
    const current = this.mode();
    return current === ThemeMode.System
      ? this.systemTheme()
      : current === ThemeMode.Light
        ? ResolvedTheme.Light
        : ResolvedTheme.Dark;
  });

  public readonly label = computed<string>(() => {
    switch (this.mode()) {
      case ThemeMode.System:
        return 'System';
      case ThemeMode.Light:
        return 'Light';
      case ThemeMode.Dark:
        return 'Dark';
    }
  });

  private mediaQuery: MediaQueryList | null = null;
  private readonly handleSystemChange = (event: MediaQueryListEvent): void => {
    this.systemTheme.set(event.matches ? ResolvedTheme.Light : ResolvedTheme.Dark);
    this.applyToDocument();
  };

  public constructor() {
    if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
      this.mediaQuery = window.matchMedia('(prefers-color-scheme: light)');
      this.mediaQuery.addEventListener('change', this.handleSystemChange);
    }
    this.applyToDocument();
  }

  public setMode(mode: ThemeMode): void {
    this.mode.set(mode);
    try {
      if (typeof localStorage !== 'undefined') {
        localStorage.setItem(THEME_STORAGE_KEY, mode);
      }
    } catch {
      // Ignore storage quota or private-mode errors.
    }
    this.applyToDocument();
  }

  public cycleMode(): void {
    const current = this.mode();
    const next =
      current === ThemeMode.System
        ? ThemeMode.Light
        : current === ThemeMode.Light
          ? ThemeMode.Dark
          : ThemeMode.System;
    this.setMode(next);
  }

  private applyToDocument(): void {
    if (typeof document === 'undefined') {
      return;
    }
    const resolved = this.resolvedTheme();
    document.documentElement.dataset['themeMode'] = this.mode();
    document.documentElement.dataset['theme'] = resolved;

    const themeColorMeta = document.querySelector('meta[name="theme-color"]');
    if (themeColorMeta !== null) {
      themeColorMeta.setAttribute(
        'content',
        resolved === ResolvedTheme.Light ? '#edf2f9' : '#03050c',
      );
    }
  }
}
