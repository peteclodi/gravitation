(function () {
  var STORAGE_KEY = 'gravitation.theme.v1';
  var mode = 'system';
  try {
    var saved = window.localStorage.getItem(STORAGE_KEY);
    if (saved === 'light' || saved === 'dark' || saved === 'system') {
      mode = saved;
    }
  } catch {
    // Ignore storage access errors in strict privacy modes.
  }

  var resolved = mode;
  if (mode === 'system') {
    var prefersLight =
      typeof window.matchMedia === 'function' &&
      window.matchMedia('(prefers-color-scheme: light)').matches;
    resolved = prefersLight ? 'light' : 'dark';
  }

  document.documentElement.dataset.themeMode = mode;
  document.documentElement.dataset.theme = resolved;

  var colorSchemeMeta = document.querySelector('meta[name="color-scheme"]');
  if (colorSchemeMeta !== null) {
    colorSchemeMeta.setAttribute('content', resolved === 'light' ? 'light dark' : 'dark light');
  }
  var themeColorMeta = document.querySelector('meta[name="theme-color"]');
  if (themeColorMeta !== null) {
    themeColorMeta.setAttribute('content', resolved === 'light' ? '#edf2f9' : '#03050c');
  }
})();
