(() => {
  'use strict';
  const cloud =
    '<path d="M7.3 17h10.3a4 4 0 0 0 .2-8A6 6 0 0 0 6.5 8.4 4.4 4.4 0 0 0 7.3 17Z" fill="currentColor" fill-opacity=".2"/>';
  const paths = {
    clear:
      '<circle cx="12" cy="12" r="4.5" fill="currentColor" fill-opacity=".3"/><path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5"/>',
    cloud: cloud,
    rain: cloud + '<path d="m8 19-1 2m5-2-1 2m5-2-1 2"/>',
    storm: cloud + '<path d="m13.5 11-5 6.5h4L11 22l6-7h-4.5Z" fill="currentColor"/>',
    snow: '<path d="M12 2v20M3.4 7l17.2 10M3.4 17 20.6 7M9 4l3 3 3-3m-6 16 3-3 3 3M4 10l4-1-1-4m10 14-1-4 4-1M4 14l4 1-1 4M17 5l-1 4 4 1"/>',
    fog: '<path d="M4 6h12M8 10h13M3 14h12M8 18h12M4 10h.3M19 14h.5"/>',
  };
  const glyph = (id) =>
    `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">${paths[id]}</svg>`;
  window.LiteWeatherIcon = (id) => glyph(Object.hasOwn(paths, id) ? id : 'cloud');
})();
