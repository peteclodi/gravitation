import type { CapacitorConfig } from '@capacitor/cli';

const config: CapacitorConfig = {
  appId: 'app.gravitation.mobile',
  appName: 'Gravitation',
  webDir: '../web/dist/gravitation/browser',
  server: {
    androidScheme: 'https',
  },
  android: {
    backgroundColor: '#03050c',
    allowMixedContent: false,
    captureInput: true,
    webContentsDebuggingEnabled: false,
  },
};

export default config;
