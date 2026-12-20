import { isDevMode, provideZonelessChangeDetection, type ApplicationConfig } from '@angular/core';
import { provideRouter } from '@angular/router';
import { provideServiceWorker } from '@angular/service-worker';
import { APP_ROUTES } from './app.routes';

const isNativeShell =
  typeof window !== 'undefined' && ('__TAURI_INTERNALS__' in window || 'Capacitor' in window);

export const appConfig: ApplicationConfig = {
  providers: [
    provideZonelessChangeDetection(),
    provideRouter(APP_ROUTES),
    provideServiceWorker('ngsw-worker.js', {
      enabled: !isDevMode() && !isNativeShell,
      registrationStrategy: 'registerWhenStable:30000',
    }),
  ],
};
