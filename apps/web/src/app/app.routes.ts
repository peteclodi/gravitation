import { type Routes } from '@angular/router';

export const APP_ROUTES: Routes = [
  {
    path: '',
    pathMatch: 'full',
    loadComponent: () =>
      import('./pages/simulator-page.component').then((m) => m.SimulatorPageComponent),
  },
  {
    path: 'downloads',
    loadComponent: () =>
      import('./pages/downloads-page.component').then((m) => m.DownloadsPageComponent),
  },
  {
    path: '**',
    redirectTo: '',
  },
];
