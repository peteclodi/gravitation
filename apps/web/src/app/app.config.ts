import { isDevMode, provideZonelessChangeDetection, type ApplicationConfig } from '@angular/core';
import { provideServiceWorker } from '@angular/service-worker';

const isNativeShell =
  typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || 'Capacitor' in window);

export const appConfig: ApplicationConfig = {
  providers: [
    provideZonelessChangeDetection(),
    provideServiceWorker('ngsw-worker.js', {
      enabled: !isDevMode() && !isNativeShell,
      registrationStrategy: 'registerWhenStable:30000',
    }),
  ],
};
