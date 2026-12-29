// This module is only included in the primary screen's organizer document.
// The preview iframe and passive wallpaper never receive a token.
(() => {
  'use strict';
  let send,
    hydrated = false;
  const units = ({ x, y, width, height }) => {
    const ratio = window.devicePixelRatio || 1;
    return { x: x / ratio, y: y / ratio, width: width / ratio, height: height / ratio };
  };
  function mount({ token, area, weather, groups }) {
    if (send) return;
    send = (msg) => window.ipc.postMessage(JSON.stringify({ token, msg }));
    try {
      window.LiteOrganizer.mount({ send, area: units(area), weather: weather || {}, groups });
      let scale = window.devicePixelRatio;
      window.addEventListener('resize', () => {
        if (window.devicePixelRatio === scale) return;
        scale = window.devicePixelRatio;
        window.LiteOrganizer.receive({ area: units(area) });
      });
    } catch {
      send({ do: 'failed' });
    }
  }
  function receive(messages) {
    try {
      for (const message of messages) {
        const drop = message.drop;
        if (drop) {
          drop.x /= window.devicePixelRatio || 1;
          drop.y /= window.devicePixelRatio || 1;
        }
        window.LiteOrganizer.receive(message);
        if (!hydrated && Array.isArray(message.items)) {
          hydrated = true;
          send({ do: 'mounted' });
        }
      }
    } catch {
      send({ do: 'failed' });
    }
  }
  window.LiteBoard = Object.freeze({ mount, receive });
})();
