export const WIDGET_STYLES = `
:host {
  all: initial;
  font-family: 'Inter', ui-sans-serif, system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
  font-size: 1rem;
  line-height: 1.45;
  color-scheme: light dark;
  --bs-bg: #ffffff;
  --bs-bg-elevated: #f8fafc;
  --bs-surface: #f1f5f9;
  --bs-surface-hover: #e2e8f0;
  --bs-border: #e2e8f0;
  --bs-border-strong: #cbd5e1;
  --bs-text: #0f172a;
  --bs-text-secondary: #334155;
  --bs-muted: #64748b;
  --bs-accent: #0f766e;
  --bs-accent-hover: #115e59;
  --bs-accent-soft: rgba(15, 118, 110, 0.1);
  --bs-accent-border: rgba(15, 118, 110, 0.35);
  --bs-accent-text: #ffffff;
  --bs-ring: rgba(15, 118, 110, 0.28);
  --bs-danger: #dc2626;
  --bs-danger-bg: rgba(220, 38, 38, 0.08);
  --bs-danger-border: rgba(220, 38, 38, 0.32);
  --bs-success: #047857;
  --bs-success-bg: rgba(4, 120, 87, 0.09);
  --bs-success-border: rgba(4, 120, 87, 0.36);
  --bs-shadow-panel: -16px 0 48px rgba(15, 23, 42, 0.16);
  --bs-shadow-trigger: -4px 8px 24px rgba(15, 23, 42, 0.14);
  --bs-shadow-toast: 0 14px 36px rgba(15, 23, 42, 0.22);
  --bs-backdrop: rgba(15, 23, 42, 0.38);
  --bs-trigger-bg: rgba(255, 255, 255, 0.94);
  --bs-header-bg: rgba(255, 255, 255, 0.96);
  --bs-footer-bg: rgba(248, 250, 252, 0.96);
}

:host([data-theme="dark"]) {
  --bs-bg: #0b0f19;
  --bs-bg-elevated: #111827;
  --bs-surface: #162033;
  --bs-surface-hover: #1e293b;
  --bs-border: rgba(148, 163, 184, 0.18);
  --bs-border-strong: rgba(148, 163, 184, 0.32);
  --bs-text: #f8fafc;
  --bs-text-secondary: #cbd5e1;
  --bs-muted: #94a3b8;
  --bs-accent: #14b8a6;
  --bs-accent-hover: #2dd4bf;
  --bs-accent-soft: rgba(20, 184, 166, 0.15);
  --bs-accent-border: rgba(45, 212, 191, 0.42);
  --bs-accent-text: #042f2e;
  --bs-ring: rgba(20, 184, 166, 0.35);
  --bs-danger: #f87171;
  --bs-danger-bg: rgba(248, 113, 113, 0.14);
  --bs-danger-border: rgba(248, 113, 113, 0.36);
  --bs-success: #34d399;
  --bs-success-bg: rgba(52, 211, 153, 0.14);
  --bs-success-border: rgba(52, 211, 153, 0.36);
  --bs-shadow-panel: -18px 0 56px rgba(2, 6, 23, 0.62);
  --bs-shadow-trigger: -6px 10px 28px rgba(2, 6, 23, 0.5);
  --bs-shadow-toast: 0 18px 44px rgba(2, 6, 23, 0.68);
  --bs-backdrop: rgba(2, 6, 23, 0.52);
  --bs-trigger-bg: rgba(15, 23, 42, 0.92);
  --bs-header-bg: rgba(11, 15, 25, 0.96);
  --bs-footer-bg: rgba(15, 23, 42, 0.96);
}

@media (prefers-color-scheme: dark) {
  :host([data-theme="auto"]) {
    --bs-bg: #0b0f19;
    --bs-bg-elevated: #111827;
    --bs-surface: #162033;
    --bs-surface-hover: #1e293b;
    --bs-border: rgba(148, 163, 184, 0.18);
    --bs-border-strong: rgba(148, 163, 184, 0.32);
    --bs-text: #f8fafc;
    --bs-text-secondary: #cbd5e1;
    --bs-muted: #94a3b8;
    --bs-accent: #14b8a6;
    --bs-accent-hover: #2dd4bf;
    --bs-accent-soft: rgba(20, 184, 166, 0.15);
    --bs-accent-border: rgba(45, 212, 191, 0.42);
    --bs-accent-text: #042f2e;
    --bs-ring: rgba(20, 184, 166, 0.35);
    --bs-danger: #f87171;
    --bs-danger-bg: rgba(248, 113, 113, 0.14);
    --bs-danger-border: rgba(248, 113, 113, 0.36);
    --bs-success: #34d399;
    --bs-success-bg: rgba(52, 211, 153, 0.14);
    --bs-success-border: rgba(52, 211, 153, 0.36);
    --bs-shadow-panel: -18px 0 56px rgba(2, 6, 23, 0.62);
    --bs-shadow-trigger: -6px 10px 28px rgba(2, 6, 23, 0.5);
    --bs-shadow-toast: 0 18px 44px rgba(2, 6, 23, 0.68);
    --bs-backdrop: rgba(2, 6, 23, 0.52);
    --bs-trigger-bg: rgba(15, 23, 42, 0.92);
    --bs-header-bg: rgba(11, 15, 25, 0.96);
    --bs-footer-bg: rgba(15, 23, 42, 0.96);
  }
}

*, *::before, *::after {
  box-sizing: border-box;
}

.bs-sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
  border: 0;
}

/* Right-Docked Edge Trigger Handle */
.bs-trigger {
  position: fixed;
  z-index: 2147483645;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0.5rem;
  min-block-size: 2.5rem;
  min-inline-size: 2.5rem;
  padding: 0.5rem max(0.875rem, env(safe-area-inset-right, 0px)) 0.5rem 0.625rem;
  border: 1px solid var(--bs-accent-border);
  border-inline-end: none;
  border-radius: 0.75rem 0 0 0.75rem;
  background: var(--bs-trigger-bg);
  backdrop-filter: blur(12px);
  color: var(--bs-text);
  font-family: inherit;
  font-size: 0.8125rem;
  font-weight: 600;
  letter-spacing: -0.01em;
  cursor: pointer;
  box-shadow: var(--bs-shadow-trigger);
  right: 0;
  bottom: max(1.25rem, env(safe-area-inset-bottom, 0px));
}

.bs-trigger-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 1.5rem;
  height: 1.5rem;
  border-radius: 0.4375rem;
  background: linear-gradient(135deg, var(--bs-accent), #3b82f6);
  color: #ffffff;
  flex-shrink: 0;
}

.bs-trigger[data-corner="bottom_right"] { right: 0; bottom: max(1.25rem, env(safe-area-inset-bottom, 0px)); left: auto; top: auto; }
.bs-trigger[data-corner="top_right"] { right: 0; top: max(1.25rem, env(safe-area-inset-top, 0px)); left: auto; bottom: auto; }
.bs-trigger[data-corner="bottom_left"] {
  left: 0;
  bottom: max(1.25rem, env(safe-area-inset-bottom, 0px));
  right: auto;
  top: auto;
  border-inline-end: 1px solid var(--bs-accent-border);
  border-inline-start: none;
  border-radius: 0 0.75rem 0.75rem 0;
  padding: 0.5rem 0.625rem 0.5rem max(0.875rem, env(safe-area-inset-left, 0px));
}
.bs-trigger[data-corner="top_left"] {
  left: 0;
  top: max(1.25rem, env(safe-area-inset-top, 0px));
  right: auto;
  bottom: auto;
  border-inline-end: 1px solid var(--bs-accent-border);
  border-inline-start: none;
  border-radius: 0 0.75rem 0.75rem 0;
  padding: 0.5rem 0.625rem 0.5rem max(0.875rem, env(safe-area-inset-left, 0px));
}

@media (max-width: 30em) {
  .bs-trigger {
    padding: 0.45rem max(0.65rem, env(safe-area-inset-right, 0px)) 0.45rem 0.5rem;
    gap: 0.4rem;
    font-size: 0.75rem;
  }
  .bs-trigger[data-corner="bottom_left"],
  .bs-trigger[data-corner="top_left"] {
    padding: 0.45rem 0.5rem 0.45rem max(0.65rem, env(safe-area-inset-left, 0px));
  }
}

@media (max-width: 23em) {
  .bs-trigger {
    min-inline-size: 2.75rem;
    min-block-size: 2.75rem;
    padding-inline: 0.55rem;
    gap: 0;
  }
  .bs-trigger-label {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
    border: 0;
  }
}

.bs-trigger:hover {
  border-color: var(--bs-accent);
  background: var(--bs-bg-elevated);
}

@media (prefers-reduced-motion: no-preference) {
  .bs-trigger {
    transition: transform 0.18s cubic-bezier(0.16, 1, 0.3, 1), border-color 0.15s ease, background-color 0.15s ease;
  }
  .bs-trigger[data-corner="bottom_right"]:hover,
  .bs-trigger[data-corner="top_right"]:hover {
    transform: translateX(-3px);
  }
  .bs-trigger[data-corner="bottom_left"]:hover,
  .bs-trigger[data-corner="top_left"]:hover {
    transform: translateX(3px);
  }
}

.bs-trigger:focus-visible,
.bs-btn:focus-visible,
.bs-type-btn:focus-visible,
.bs-mode-btn:focus-visible,
.bs-close-btn:focus-visible,
.bs-dropzone-btn:focus-visible,
.bs-chip-remove:focus-visible,
.bs-input:focus-visible,
.bs-textarea:focus-visible,
.bs-toast-link:focus-visible,
.bs-toast-close:focus-visible {
  outline: 2px solid var(--bs-accent);
  outline-offset: 2px;
}

/* Responsive Panel (<dialog>): Right-Docked Sidepanel on Tablet/Desktop, Bottom Sheet on Mobile */
.bs-sheet-handle {
  display: none;
  width: 2.5rem;
  height: 0.25rem;
  border-radius: 999px;
  background: var(--bs-border-strong);
  margin: 0.5rem auto 0;
  flex-shrink: 0;
}

dialog.bs-dialog {
  container: bs-panel / inline-size;
  position: fixed;
  inset-block: 0;
  inset-inline-start: auto;
  inset-inline-end: 0;
  margin: 0;
  margin-inline-start: auto;
  inline-size: clamp(22rem, 34dvw, 31rem);
  max-inline-size: 100dvw;
  block-size: 100dvh;
  max-block-size: 100dvh;
  padding: 0;
  border: none;
  border-inline-start: 1px solid var(--bs-border);
  border-radius: 0;
  background: var(--bs-bg);
  color: var(--bs-text);
  box-shadow: var(--bs-shadow-panel);
  overflow: hidden;
  opacity: 0;
  transition-property: opacity, transform, display, overlay;
  transition-duration: 0.24s;
  transition-timing-function: cubic-bezier(0.16, 1, 0.3, 1);
  transition-behavior: allow-discrete;
}

@media (prefers-reduced-motion: no-preference) {
  dialog.bs-dialog {
    transform: translateX(100%);
  }
}

dialog.bs-dialog[open] {
  display: flex;
  flex-direction: column;
  opacity: 1;
}

@starting-style {
  dialog.bs-dialog[open] {
    opacity: 0;
  }
}

@media (prefers-reduced-motion: no-preference) {
  dialog.bs-dialog[open] {
    transform: translateX(0);
  }
  @starting-style {
    dialog.bs-dialog[open] {
      transform: translateX(100%);
    }
  }
}

/* Mobile Portrait Bottom Sheet (< 640px) */
@media (max-width: 39.99em) {
  .bs-sheet-handle {
    display: block;
  }

  dialog.bs-dialog {
    inset-inline: 0;
    inset-block-start: auto;
    inset-block-end: 0;
    margin: 0;
    inline-size: 100dvw;
    max-inline-size: 100dvw;
    block-size: min(92dvh, 100dvh);
    max-block-size: 100dvh;
    border-inline-start: none;
    border-block-start: 1px solid var(--bs-border);
    border-radius: 1rem 1rem 0 0;
    box-shadow: 0 -16px 48px rgba(2, 6, 23, 0.42);
  }

  @media (prefers-reduced-motion: no-preference) {
    dialog.bs-dialog {
      transform: translateY(100%);
    }
    dialog.bs-dialog[open] {
      transform: translateY(0);
    }
    @starting-style {
      dialog.bs-dialog[open] {
        transform: translateY(100%);
      }
    }
  }
}

/* Ultra-compact phones & short screens: maximize usable height */
@media (max-width: 23em), (max-height: 35em) {
  .bs-sheet-handle {
    display: none;
  }

  dialog.bs-dialog {
    block-size: 100dvh;
    border-radius: 0;
    border-block-start: none;
  }
}

@media (max-height: 32.5em) and (min-width: 40em) {
  dialog.bs-dialog {
    inline-size: min(36rem, 100dvw);
  }
}

dialog.bs-dialog:modal {
  overscroll-behavior: contain;
}

dialog.bs-dialog::backdrop {
  background-color: transparent;
  backdrop-filter: blur(0px);
  overflow: hidden;
  overscroll-behavior: contain;
  transition-property: background-color, backdrop-filter, display, overlay;
  transition-duration: 0.24s;
  transition-timing-function: ease-out;
  transition-behavior: allow-discrete;
}

dialog.bs-dialog[open]::backdrop {
  background-color: var(--bs-backdrop);
  backdrop-filter: blur(3px);
}

@starting-style {
  dialog.bs-dialog[open]::backdrop {
    background-color: transparent;
    backdrop-filter: blur(0px);
  }
}

@media (prefers-reduced-motion: reduce) {
  dialog.bs-dialog,
  dialog.bs-dialog::backdrop {
    transition-duration: 0.1s;
  }
}

/* Header */
.bs-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  padding: max(0.75rem, env(safe-area-inset-top, 0px)) max(1.25rem, env(safe-area-inset-right, 0px))
    0.75rem max(1.25rem, env(safe-area-inset-left, 0px));
  border-bottom: 1px solid var(--bs-border);
  background: var(--bs-header-bg);
  flex-shrink: 0;
}

.bs-brand {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  min-width: 0;
}

.bs-brand-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 2.125rem;
  height: 2.125rem;
  border-radius: 0.625rem;
  background: linear-gradient(135deg, var(--bs-accent), #3b82f6);
  color: #ffffff;
  flex-shrink: 0;
  box-shadow: 0 4px 12px rgba(20, 184, 166, 0.28);
}

.bs-title {
  margin: 0;
  font-size: clamp(0.95rem, 0.9rem + 0.35vw, 1.05rem);
  font-weight: 700;
  letter-spacing: -0.02em;
  line-height: 1.2;
  text-wrap: balance;
  overflow-wrap: break-word;
}

.bs-subtitle {
  margin: 0.125rem 0 0;
  font-size: 0.75rem;
  color: var(--bs-muted);
  line-height: 1.3;
  text-wrap: pretty;
  overflow-wrap: break-word;
}

.bs-close-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 2rem;
  min-height: 2rem;
  border: 1px solid var(--bs-border);
  border-radius: 0.5rem;
  background: var(--bs-bg-elevated);
  color: var(--bs-text-secondary);
  cursor: pointer;
  flex-shrink: 0;
  transition: background-color 0.14s ease, border-color 0.14s ease, color 0.14s ease;
}

.bs-close-btn:hover {
  background: var(--bs-surface-hover);
  border-color: var(--bs-border-strong);
  color: var(--bs-text);
}

/* Form & Scrollable Body */
.bs-form {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-height: 0;
  margin: 0;
}

.bs-body {
  flex: 1;
  overflow-y: auto;
  overscroll-behavior: contain;
  scroll-padding-block: 1rem;
  scrollbar-width: thin;
  padding: 0.875rem max(1.25rem, env(safe-area-inset-right, 0px)) 1rem
    max(1.25rem, env(safe-area-inset-left, 0px));
  display: flex;
  flex-direction: column;
  gap: 0.75rem;
}

.bs-section {
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.bs-section-label {
  font-size: 11px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--bs-muted);
}

/* Detected Host App Profile Strip */
.bs-profile-strip {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  padding: 8px 10px;
  border: 1px solid var(--bs-border);
  border-radius: 10px;
  background: var(--bs-bg-elevated);
}

.bs-profile-label {
  font-size: 11px;
  font-weight: 700;
  color: var(--bs-text);
  margin-inline-end: auto;
}

.bs-profile-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.bs-cap-chip {
  display: inline-flex;
  align-items: center;
  padding: 2px 7px;
  border-radius: 999px;
  border: 1px solid var(--bs-accent-border);
  background: var(--bs-accent-soft);
  color: var(--bs-accent);
  font-size: 10.5px;
  font-weight: 700;
  white-space: nowrap;
}

/* Report Type Segmented Toggle (Bug | Feature) */
.bs-type-toggle {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 3px;
  padding: 3px;
  border: 1px solid var(--bs-border-strong);
  border-radius: 9px;
  background: var(--bs-bg-elevated);
}

.bs-type-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  min-height: 30px;
  padding: 4px 10px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--bs-text-secondary);
  font-family: inherit;
  font-size: 12px;
  font-weight: 700;
  cursor: pointer;
  transition: background-color 0.14s ease, color 0.14s ease, border-color 0.14s ease;
}

.bs-type-btn:hover {
  color: var(--bs-text);
  background: var(--bs-surface);
}

.bs-type-btn[aria-checked="true"][data-type="bug"] {
  background: var(--bs-danger-bg);
  border-color: var(--bs-danger-border);
  color: var(--bs-danger);
}

.bs-type-btn[aria-checked="true"][data-type="feature"] {
  background: var(--bs-accent-soft);
  border-color: var(--bs-accent-border);
  color: var(--bs-accent);
}

/* Compact Project-Type-Aware Capture Pickers (kept slim so P*, Title & Description dominate) */
.bs-picker-row {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.bs-modes {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 3px;
  border: 1px solid var(--bs-border);
  border-radius: 8px;
  background: var(--bs-bg-elevated);
}

.bs-mode-btn {
  flex: 1 1 auto;
  display: inline-flex;
  flex-direction: row;
  align-items: center;
  justify-content: center;
  gap: 4px;
  min-height: 28px;
  padding: 4px 8px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--bs-text-secondary);
  font-family: inherit;
  font-size: 11px;
  font-weight: 600;
  cursor: pointer;
  white-space: nowrap;
  transition: background-color 0.14s ease, color 0.14s ease, border-color 0.14s ease;
}

.bs-mode-btn[hidden] {
  display: none;
}

.bs-mode-btn:hover {
  color: var(--bs-text);
  background: var(--bs-surface);
}

.bs-mode-btn[aria-pressed="true"] {
  background: var(--bs-accent-soft);
  color: var(--bs-accent);
  border-color: var(--bs-accent-border);
}

.bs-mode-hint {
  margin: 0;
  font-size: 0.7rem;
  color: var(--bs-muted);
  line-height: 1.35;
  text-wrap: pretty;
  overflow-wrap: break-word;
}

/* Auto-Captured Telemetry Summary Badges */
.bs-badges {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.bs-badge {
  flex: 0 1 auto;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 3px 7px;
  border-radius: 999px;
  border: 1px solid var(--bs-border);
  background: var(--bs-bg-elevated);
  color: var(--bs-text-secondary);
  font-size: 10.5px;
  font-weight: 600;
  white-space: nowrap;
  font-variant-numeric: tabular-nums;
}

.bs-badge[hidden] {
  display: none;
}

.bs-badge[data-active="true"] {
  background: var(--bs-accent-soft);
  border-color: var(--bs-accent-border);
  color: var(--bs-accent);
}

.bs-badge[data-badge="feature_scope"] {
  background: var(--bs-accent-soft);
  border-color: var(--bs-accent-border);
  color: var(--bs-accent);
}

/* Form Inputs */
.bs-fields {
  display: flex;
  flex-direction: column;
  gap: 13px;
}

.bs-field {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.bs-label {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--bs-text-secondary);
}

.bs-input,
.bs-textarea {
  width: 100%;
  padding: 9px 12px;
  border: 1px solid var(--bs-border-strong);
  border-radius: 9px;
  background: var(--bs-bg-elevated);
  color: var(--bs-text);
  font: inherit;
  font-size: 13.5px;
  line-height: 1.4;
  transition: border-color 0.14s ease, box-shadow 0.14s ease, background-color 0.14s ease;
}

.bs-input::placeholder,
.bs-textarea::placeholder {
  color: var(--bs-muted);
}

.bs-input:focus,
.bs-textarea:focus {
  border-color: var(--bs-accent);
}

.bs-textarea {
  min-height: 112px;
  resize: vertical;
}

#bs-title-input {
  font-size: 14px;
  font-weight: 500;
  padding: 10px 12px;
}

/* Bold, WCAG-AA/AAA-Verified P1–P5 Priority Radiogroup (above Title) */
.bs-priority-group {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 6px;
}

.bs-priority-btn {
  display: inline-flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  padding: 8px 4px;
  border: 2px solid var(--bs-border-strong);
  border-radius: 10px;
  font-family: inherit;
  font-size: 11px;
  font-weight: 700;
  cursor: pointer;
  line-height: 1.15;
  transition: transform 0.12s ease, box-shadow 0.14s ease, background-color 0.14s ease, border-color 0.14s ease, color 0.14s ease;
}

.bs-priority-code {
  font-size: 12.5px;
  font-weight: 800;
  letter-spacing: -0.01em;
}

.bs-priority-name {
  font-size: 10px;
  font-weight: 700;
}

.bs-priority-btn:focus-visible {
  outline: 2px solid var(--bs-text);
  outline-offset: 2px;
}

/* Light Mode: vivid tinted unselected + bold saturated solid selected */
.bs-priority-btn[data-priority="p1"] { background: #fee2e2; border-color: #dc2626; color: #991b1b; }
.bs-priority-btn[data-priority="p2"] { background: #ffedd5; border-color: #ea580c; color: #9a3412; }
.bs-priority-btn[data-priority="p3"] { background: #fef3c7; border-color: #d97706; color: #78350f; }
.bs-priority-btn[data-priority="p4"] { background: #dbeafe; border-color: #2563eb; color: #1e40af; }
.bs-priority-btn[data-priority="p5"] { background: #e2e8f0; border-color: #475569; color: #1e293b; }

.bs-priority-btn[data-priority="p1"][aria-checked="true"] {
  background: #b91c1c;
  border-color: #7f1d1d;
  color: #ffffff;
  box-shadow: 0 3px 10px rgba(185, 28, 28, 0.36);
}
.bs-priority-btn[data-priority="p2"][aria-checked="true"] {
  background: #c2410c;
  border-color: #7c2d12;
  color: #ffffff;
  box-shadow: 0 3px 10px rgba(194, 65, 12, 0.36);
}
.bs-priority-btn[data-priority="p3"][aria-checked="true"] {
  background: #f59e0b;
  border-color: #b45309;
  color: #0f172a;
  box-shadow: 0 3px 10px rgba(217, 119, 6, 0.34);
}
.bs-priority-btn[data-priority="p4"][aria-checked="true"] {
  background: #1d4ed8;
  border-color: #1e3a8a;
  color: #ffffff;
  box-shadow: 0 3px 10px rgba(29, 78, 216, 0.34);
}
.bs-priority-btn[data-priority="p5"][aria-checked="true"] {
  background: #475569;
  border-color: #1e293b;
  color: #ffffff;
  box-shadow: 0 3px 10px rgba(71, 85, 105, 0.3);
}

.bs-priority-desc[data-priority="p1"] { background: #fee2e2; border-color: #dc2626; border-inline-start-width: 4px; color: #7f1d1d; }
.bs-priority-desc[data-priority="p2"] { background: #ffedd5; border-color: #ea580c; border-inline-start-width: 4px; color: #7c2d12; }
.bs-priority-desc[data-priority="p3"] { background: #fef3c7; border-color: #d97706; border-inline-start-width: 4px; color: #78350f; }
.bs-priority-desc[data-priority="p4"] { background: #dbeafe; border-color: #2563eb; border-inline-start-width: 4px; color: #1e3a8a; }
.bs-priority-desc[data-priority="p5"] { background: #e2e8f0; border-color: #475569; border-inline-start-width: 4px; color: #1e293b; }

/* Dark Mode: vivid tinted unselected + bold saturated solid selected */
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p1"] { background: #3b1219; border-color: #ef4444; color: #fca5a5; }
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p2"] { background: #3d1d0c; border-color: #f97316; color: #fdba74; }
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p3"] { background: #3b2c08; border-color: #eab308; color: #fde047; }
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p4"] { background: #10244d; border-color: #3b82f6; color: #93c5fd; }
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p5"] { background: #1e293b; border-color: #64748b; color: #cbd5e1; }

:host([data-theme="dark"]) .bs-priority-btn[data-priority="p1"][aria-checked="true"] {
  background: #dc2626;
  border-color: #fca5a5;
  color: #ffffff;
  box-shadow: 0 3px 12px rgba(220, 38, 38, 0.45);
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p2"][aria-checked="true"] {
  background: #f97316;
  border-color: #fed7aa;
  color: #090b10;
  box-shadow: 0 3px 12px rgba(249, 115, 22, 0.42);
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p3"][aria-checked="true"] {
  background: #eab308;
  border-color: #fef08a;
  color: #090b10;
  box-shadow: 0 3px 12px rgba(234, 179, 8, 0.4);
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p4"][aria-checked="true"] {
  background: #2563eb;
  border-color: #93c5fd;
  color: #ffffff;
  box-shadow: 0 3px 12px rgba(37, 99, 235, 0.42);
}
:host([data-theme="dark"]) .bs-priority-btn[data-priority="p5"][aria-checked="true"] {
  background: #64748b;
  border-color: #cbd5e1;
  color: #ffffff;
  box-shadow: 0 3px 10px rgba(100, 116, 139, 0.35);
}

:host([data-theme="dark"]) .bs-priority-desc[data-priority="p1"] { background: #3b1219; border-color: #ef4444; color: #fecaca; }
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p2"] { background: #3d1d0c; border-color: #f97316; color: #fed7aa; }
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p3"] { background: #3b2c08; border-color: #eab308; color: #fef08a; }
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p4"] { background: #10244d; border-color: #3b82f6; color: #bfdbfe; }
:host([data-theme="dark"]) .bs-priority-desc[data-priority="p5"] { background: #1e293b; border-color: #64748b; color: #e2e8f0; }

@media (prefers-color-scheme: dark) {
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p1"] { background: #3b1219; border-color: #ef4444; color: #fca5a5; }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p2"] { background: #3d1d0c; border-color: #f97316; color: #fdba74; }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p3"] { background: #3b2c08; border-color: #eab308; color: #fde047; }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p4"] { background: #10244d; border-color: #3b82f6; color: #93c5fd; }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p5"] { background: #1e293b; border-color: #64748b; color: #cbd5e1; }

  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p1"][aria-checked="true"] {
    background: #dc2626;
    border-color: #fca5a5;
    color: #ffffff;
    box-shadow: 0 3px 12px rgba(220, 38, 38, 0.45);
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p2"][aria-checked="true"] {
    background: #f97316;
    border-color: #fed7aa;
    color: #090b10;
    box-shadow: 0 3px 12px rgba(249, 115, 22, 0.42);
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p3"][aria-checked="true"] {
    background: #eab308;
    border-color: #fef08a;
    color: #090b10;
    box-shadow: 0 3px 12px rgba(234, 179, 8, 0.4);
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p4"][aria-checked="true"] {
    background: #2563eb;
    border-color: #93c5fd;
    color: #ffffff;
    box-shadow: 0 3px 12px rgba(37, 99, 235, 0.42);
  }
  :host([data-theme="auto"]) .bs-priority-btn[data-priority="p5"][aria-checked="true"] {
    background: #64748b;
    border-color: #cbd5e1;
    color: #ffffff;
    box-shadow: 0 3px 10px rgba(100, 116, 139, 0.35);
  }

  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p1"] { background: #3b1219; border-color: #ef4444; color: #fecaca; }
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p2"] { background: #3d1d0c; border-color: #f97316; color: #fed7aa; }
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p3"] { background: #3b2c08; border-color: #eab308; color: #fef08a; }
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p4"] { background: #10244d; border-color: #3b82f6; color: #bfdbfe; }
  :host([data-theme="auto"]) .bs-priority-desc[data-priority="p5"] { background: #1e293b; border-color: #64748b; color: #e2e8f0; }
}

.bs-priority-desc {
  display: flex;
  align-items: flex-start;
  gap: 0.5rem;
  padding: 0.5rem 0.625rem;
  border: 1.5px solid var(--bs-border-strong);
  border-radius: 0.5625rem;
  font-size: 0.75rem;
  font-weight: 500;
  line-height: 1.35;
  text-wrap: pretty;
  overflow-wrap: break-word;
}

.bs-priority-desc-icon {
  flex-shrink: 0;
  margin-top: 1px;
}

.bs-priority-desc strong {
  font-weight: 800;
}

@media (prefers-reduced-motion: no-preference) {
  .bs-priority-btn:hover {
    transform: translateY(-1px);
  }
}

@media (forced-colors: active) {
  .bs-priority-btn[aria-checked="true"] {
    outline: 3px solid Highlight;
    outline-offset: -3px;
  }
  .bs-priority-desc {
    border: 2px solid CanvasText;
  }
}

/* Compact Paste / Drag-and-Drop Bar + Unified Selected Objects & Attached Images List */
.bs-dropzone {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.bs-dropzone-btn {
  width: 100%;
  display: flex;
  flex-direction: row;
  align-items: center;
  justify-content: center;
  gap: 6px;
  min-height: 30px;
  padding: 5px 10px;
  border: 1px dashed var(--bs-border-strong);
  border-radius: 8px;
  background: var(--bs-bg-elevated);
  color: var(--bs-text-secondary);
  font-family: inherit;
  font-size: 11.5px;
  font-weight: 600;
  text-align: center;
  cursor: pointer;
  transition: border-color 0.14s ease, background-color 0.14s ease, color 0.14s ease;
}

.bs-dropzone-btn:hover,
.bs-dropzone-btn[data-drag-active="true"] {
  border-color: var(--bs-accent);
  background: var(--bs-accent-soft);
  color: var(--bs-text);
}

.bs-dropzone-sub {
  font-size: 10.5px;
  font-weight: 500;
  color: var(--bs-muted);
}

.bs-file-input {
  display: none;
}

.bs-captured-items {
  display: flex;
  flex-direction: column;
  gap: 5px;
}

.bs-captured-items[hidden] {
  display: none;
}

.bs-item-chip {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 5px 6px 5px 9px;
  border: 1px solid var(--bs-border-strong);
  border-radius: 8px;
  background: var(--bs-bg-elevated);
  color: var(--bs-text);
  font-size: 11.5px;
}

.bs-item-chip[data-kind="object"] {
  border-color: var(--bs-accent-border);
  background: var(--bs-accent-soft);
}

.bs-item-chip[data-selection-kind="full_page"] {
  border-color: var(--bs-accent);
  background: var(--bs-accent-soft);
}

.bs-item-chip[data-selection-kind="region"] {
  border-style: dashed;
  border-color: var(--bs-accent-border);
  background: var(--bs-accent-soft);
}

.bs-item-chip[data-highlighted="true"] {
  box-shadow: 0 0 0 2px var(--bs-ring);
  border-color: var(--bs-accent);
}

.bs-item-chip:focus-visible {
  outline: 2px solid var(--bs-accent);
  outline-offset: 2px;
}

.bs-item-chip[data-kind="image"] {
  border-color: var(--bs-border-strong);
  background: var(--bs-surface);
}

.bs-item-kind-pill {
  font-size: 10px;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--bs-bg);
  border: 1px solid var(--bs-border);
  color: var(--bs-text-secondary);
  flex-shrink: 0;
}

.bs-attachment-meta {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
  flex: 1;
}

.bs-attachment-name {
  font-weight: 600;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.bs-attachment-size {
  font-size: 10.5px;
  color: var(--bs-muted);
  white-space: nowrap;
  flex-shrink: 0;
}

.bs-chip-remove {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--bs-text-secondary);
  cursor: pointer;
  flex-shrink: 0;
}

.bs-chip-remove:hover {
  background: var(--bs-danger-bg);
  color: var(--bs-danger);
  border-color: var(--bs-danger-border);
}

.bs-attachment-error {
  margin: 0;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--bs-danger);
}

.bs-attachment-error:empty {
  display: none;
}

/* Status Banner */
.bs-status {
  padding: 10px 12px;
  border-radius: 9px;
  border: 1px solid var(--bs-border);
  background: var(--bs-bg-elevated);
  font-size: 12.5px;
  font-weight: 500;
  line-height: 1.4;
  word-break: break-word;
}

.bs-status:empty {
  display: none;
}

.bs-status[data-kind="error"] {
  color: var(--bs-danger);
  background: var(--bs-danger-bg);
  border-color: var(--bs-danger-border);
}

.bs-status[data-kind="success"] {
  color: var(--bs-success);
  background: var(--bs-success-bg);
  border-color: var(--bs-success-border);
}

.bs-status[data-kind="progress"] {
  color: var(--bs-muted);
}

/* Sticky Action Footer */
.bs-footer {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 0.625rem;
  padding: 0.75rem max(1.25rem, env(safe-area-inset-right, 0px))
    max(0.75rem, env(safe-area-inset-bottom, 0px)) max(1.25rem, env(safe-area-inset-left, 0px));
  border-top: 1px solid var(--bs-border);
  background: var(--bs-footer-bg);
  flex-shrink: 0;
}

.bs-footer-hint {
  font-size: 0.71875rem;
  color: var(--bs-muted);
}

.bs-footer-actions {
  display: inline-flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.5rem;
}

.bs-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  padding: 9px 14px;
  border-radius: 9px;
  border: 1px solid var(--bs-border-strong);
  background: var(--bs-bg-elevated);
  color: var(--bs-text);
  font-family: inherit;
  font-size: 13px;
  font-weight: 600;
  cursor: pointer;
  transition: background-color 0.14s ease, border-color 0.14s ease;
}

.bs-btn:hover:not(:disabled) {
  background: var(--bs-surface-hover);
}

.bs-btn-primary {
  background: var(--bs-accent);
  border-color: var(--bs-accent);
  color: var(--bs-accent-text);
}

.bs-btn-primary:hover:not(:disabled) {
  background: var(--bs-accent-hover);
  border-color: var(--bs-accent-hover);
}

.bs-btn:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

/* Bottom-Center Host Toast Notification (popover="manual" + fallback) */
.bs-toast-region {
  position: fixed;
  inset-inline: 0;
  bottom: max(1rem, env(safe-area-inset-bottom, 0px));
  z-index: 2147483646;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding-inline: max(0.75rem, env(safe-area-inset-left, 0px))
    max(0.75rem, env(safe-area-inset-right, 0px));
  pointer-events: none;
}

.bs-toast {
  inset: auto;
  margin: 0;
  position: relative;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 0.625rem;
  inline-size: max-content;
  max-inline-size: min(
    35rem,
    calc(100dvw - 1.5rem - env(safe-area-inset-left, 0px) - env(safe-area-inset-right, 0px))
  );
  padding: 0.6875rem 0.875rem;
  border-radius: 0.75rem;
  border: 1.5px solid var(--bs-success-border);
  background: var(--bs-trigger-bg);
  backdrop-filter: blur(14px);
  color: var(--bs-text);
  font-size: 0.8125rem;
  font-weight: 600;
  line-height: 1.35;
  overflow-wrap: break-word;
  box-shadow: var(--bs-shadow-toast);
  pointer-events: auto;
  opacity: 0;
  transition-property: opacity, transform, display, overlay;
  transition-duration: 0.22s;
  transition-timing-function: cubic-bezier(0.16, 1, 0.3, 1);
  transition-behavior: allow-discrete;
}

.bs-toast[popover] {
  position: fixed;
  left: 50%;
  bottom: max(1rem, env(safe-area-inset-bottom, 0px));
  transform: translate(-50%, 10px);
}

.bs-toast:is(:popover-open, .bs-toast-visible) {
  display: flex;
  opacity: 1;
}

.bs-toast[popover]:is(:popover-open, .bs-toast-visible) {
  transform: translate(-50%, 0);
}

@starting-style {
  .bs-toast:is(:popover-open, .bs-toast-visible) {
    opacity: 0;
  }
  .bs-toast[popover]:is(:popover-open, .bs-toast-visible) {
    transform: translate(-50%, 10px);
  }
}

.bs-toast[hidden] {
  display: none;
}

@media (prefers-reduced-motion: reduce) {
  .bs-toast {
    transition-duration: 0.08s;
  }
  .bs-toast[popover],
  .bs-toast[popover]:is(:popover-open, .bs-toast-visible) {
    transform: translateX(-50%);
  }
}

.bs-toast-icon {
  color: var(--bs-success);
  display: inline-flex;
  align-items: center;
  flex-shrink: 0;
}

.bs-toast-text {
  font-variant-numeric: tabular-nums;
}

.bs-toast-actions {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  margin-inline-start: 2px;
}

.bs-toast-link {
  display: inline-flex;
  align-items: center;
  padding: 4px 10px;
  border-radius: 7px;
  border: 1px solid var(--bs-accent-border);
  background: var(--bs-accent-soft);
  color: var(--bs-accent);
  font-size: 12px;
  font-weight: 700;
  text-decoration: none;
  white-space: nowrap;
}

.bs-toast-link:hover {
  background: var(--bs-accent);
  border-color: var(--bs-accent);
  color: var(--bs-accent-text);
}

.bs-toast-close {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border: 1px solid var(--bs-border);
  border-radius: 7px;
  background: var(--bs-bg-elevated);
  color: var(--bs-text-secondary);
  cursor: pointer;
  flex-shrink: 0;
}

.bs-toast-close:hover {
  background: var(--bs-surface-hover);
  color: var(--bs-text);
}

@media (forced-colors: active) {
  .bs-toast {
    border: 2px solid CanvasText;
  }
}

@media (pointer: coarse) {
  .bs-trigger,
  .bs-close-btn,
  .bs-btn,
  .bs-type-btn,
  .bs-mode-btn,
  .bs-priority-btn,
  .bs-dropzone-btn,
  .bs-input,
  .bs-toast-link,
  .bs-toast-close {
    min-height: 44px;
  }
  .bs-close-btn,
  .bs-toast-close,
  .bs-chip-remove {
    min-width: 44px;
    min-height: 44px;
  }
}

/* Prevent iOS Safari auto-zoom on focus */
@media (pointer: coarse), (max-width: 40em) {
  .bs-input,
  .bs-textarea {
    font-size: max(1rem, 16px);
  }
}

/* Container-Driven Internal Adaptation (works at any viewport width & 200% zoom) */
@container bs-panel (inline-size < 24rem) {
  .bs-header,
  .bs-body,
  .bs-footer {
    padding-inline: max(0.875rem, env(safe-area-inset-left, 0px))
      max(0.875rem, env(safe-area-inset-right, 0px));
  }
  .bs-modes {
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 5.5rem), 1fr));
  }
  .bs-mode-btn {
    text-align: center;
    padding-inline: 0.25rem;
  }
  .bs-priority-name {
    display: none;
  }
  .bs-footer {
    justify-content: stretch;
  }
  .bs-footer-hint {
    display: none;
  }
  .bs-footer-actions {
    flex: 1 1 100%;
  }
  .bs-footer-actions .bs-btn {
    flex: 1 1 0;
  }
}

@container bs-panel (inline-size < 19.5rem) {
  .bs-priority-group {
    grid-template-columns: repeat(auto-fit, minmax(3.25rem, 1fr));
  }
}

@container bs-panel (inline-size >= 31rem) {
  .bs-dropzone-btn {
    flex-direction: row;
    text-align: start;
    gap: 0.75rem;
    padding: 0.75rem 1rem;
  }
}

/* Short Landscape Viewports (e.g. Pixel 8a landscape 915x412, iPhone landscape 667x375) */
@media (max-height: 32.5em) {
  .bs-header {
    padding-block: max(0.45rem, env(safe-area-inset-top, 0px)) 0.45rem;
  }
  .bs-subtitle {
    display: none;
  }
  .bs-brand-mark {
    width: 1.75rem;
    height: 1.75rem;
  }
  .bs-body {
    padding-block: 0.625rem;
    gap: 0.625rem;
  }
  .bs-fields {
    gap: 0.625rem;
  }
  .bs-textarea {
    min-height: 3.5rem;
  }
  .bs-dropzone-btn {
    padding: 0.5rem 0.75rem;
    flex-direction: row;
    gap: 0.5rem;
  }
  .bs-footer {
    padding-block: 0.45rem max(0.45rem, env(safe-area-inset-bottom, 0px));
  }
}

/* Mobile Toast Wrapping (<= 512px) */
@media (max-width: 32em) {
  .bs-toast {
    inline-size: calc(
      100dvw - 1.5rem - env(safe-area-inset-left, 0px) - env(safe-area-inset-right, 0px)
    );
    justify-content: space-between;
  }
  .bs-toast-text {
    flex: 1 1 auto;
    min-inline-size: 0;
  }
  .bs-toast-actions {
    flex: 1 1 auto;
    flex-wrap: wrap;
    margin-inline-start: 0;
  }
}
`;
