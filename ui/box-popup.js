(() => {
  'use strict';
  function open({ host, panels, b, area, current, getNode, onPreview, finish }) {
    const panel = document.createElement('div');
    panel.className = 'bx-editor';
    panel.setAttribute('role', 'dialog');
    panel.setAttribute('aria-label', '大小与外观');
    panel.innerHTML = `<div class="bx-heading"><strong></strong>
      <button type="button" class="od-icon" aria-label="取消" title="取消">
       <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18"/></svg>
      </button>
      <button type="button" class="bx-done">完成</button></div>
      <div class="bx-body"></div>`;
    panel.querySelector('strong').textContent = b.name;
    host.append(panel);
    panels.add(panel);
    const draft = { ...b };
    let touched = false;
    const form = LiteBoxEditor.form(panel.querySelector('.bx-body'), {
      desktop: true,
      onSize,
      onStyle(look) {
        draft.style = look;
        touched = true;
        repaint();
      },
      onReset() {
        delete draft.style;
        touched = true;
        repaint();
      },
      onFit() {
        const list = getNode().querySelector('.od-list');
        const end = list.lastElementChild;
        if (!end) return;
        const used = end.offsetTop + end.offsetHeight;
        const wanted = used + LiteBoxes.head + 14;
        onSize('h', Math.max(LiteBoxes.minHeight, Math.min(wanted, Math.floor(area.h))));
      },
    });
    function onSize(name, value) {
      if (b.lock || (b.fold && name === 'h')) return;
      draft[name] = value;
      const clamped = LiteBoxes.rect(draft, area);
      draft.x = clamped.x;
      draft.y = clamped.y;
      touched = true;
      repaint();
    }
    function repaint() {
      const n = getNode();
      if (!n) return;
      const r = LiteBoxes.rect(draft, area);
      const look = draft.style || current();
      n.classList.add('bx-editing');
      n.style.zIndex = 6;
      Object.assign(n.style, { left: r.x + 'px', top: r.y + 'px', width: r.w + 'px', height: r.h + 'px' });
      LiteGlass.paint(n, r, look);
      form.setStyle(look);
      form.setDimensions({ ...r, h: b.fold ? draft.h : r.h }, area, b.lock, b.fold);
      onPreview(r);
    }
    let pinned;
    function place() {
      if (pinned) {
        panel.style.left = Math.max(6, Math.min(pinned.x, area.w - panel.offsetWidth - 6)) + 'px';
        panel.style.top = Math.max(6, Math.min(pinned.y, area.h - panel.offsetHeight - 6)) + 'px';
        return;
      }
      const original = LiteBoxes.rect(draft, area);
      const right = original.x + original.w + 12;
      const left = original.x - panel.offsetWidth - 12;
      const x =
        right + panel.offsetWidth <= area.w - 6
          ? right
          : left >= 6
            ? left
            : original.x + original.w / 2 < area.w / 2
              ? area.w - panel.offsetWidth - 6
              : 6;
      panel.style.left = Math.max(6, x) + 'px';
      panel.style.top = Math.max(6, Math.min(original.y, area.h - panel.offsetHeight - 6)) + 'px';
    }
    const bar = panel.querySelector('.bx-heading');
    let gesture;
    bar.onpointerdown = (e) => {
      if (e.button !== 0 || e.target.closest('button')) return;
      bar.setPointerCapture(e.pointerId);
      gesture = { x: e.clientX - panel.offsetLeft, y: e.clientY - panel.offsetTop };
    };
    bar.onpointermove = (e) => {
      if (!gesture || !bar.hasPointerCapture(e.pointerId)) return;
      pinned = { x: e.clientX - gesture.x, y: e.clientY - gesture.y };
      place();
    };
    bar.onlostpointercapture =
      bar.onpointercancel =
      bar.onpointerup =
        () => {
          gesture = null;
        };
    const observer = new ResizeObserver(place);
    observer.observe(panel);
    function close(commit) {
      if (!panel.isConnected) return;
      observer.disconnect();
      panels.remove(panel);
      if (commit && touched) {
        // Keep the live item list if the desktop changed under the editor.
        for (const k of ['x', 'y', 'w', 'h']) b[k] = draft[k];
        if (draft.style) b.style = draft.style;
        else delete b.style;
      }
      finish(commit && touched);
    }
    panel.querySelector('.bx-done').onclick = () => close(true);
    panel.querySelector('.od-icon').onclick = () => close(false);
    panel.addEventListener('keydown', (e) => {
      if (e.isComposing) return;
      if (e.key === 'Escape') {
        e.stopPropagation();
        e.preventDefault();
        close(false);
      } else if (e.key === 'Tab') {
        const all = [...panel.querySelectorAll('summary,input:enabled,button:enabled')].filter(
          (n) => n.getClientRects().length,
        );
        if (document.activeElement === (e.shiftKey ? all[0] : all.at(-1))) {
          e.preventDefault();
          (e.shiftKey ? all.at(-1) : all[0]).focus();
        }
      }
    });
    repaint();
    place();
    panel.querySelector('.bx-done').focus({ preventScroll: true });
    return { close, repaint };
  }
  window.LiteBoxPopup = { open };
})();
