// The desktop popover and wallpaper preferences share a single set of controls.
(() => {
  'use strict';
  const { limits, minWidth, minHeight, style } = LiteBoxes;
  const colors = [
    ['auto', '跟随场景'],
    ['#ffffff', '珍珠白'],
    ['#bde8ff', '海蓝'],
    ['#c5f3db', '薄荷'],
    ['#ffe6b9', '奶杏'],
    ['#ffd6e1', '樱粉'],
    ['#dcd4ff', '藤紫'],
    ['#253551', '墨蓝'],
  ];
  const sizes = { x: '横坐标', y: '纵坐标', w: '宽度', h: '高度' };
  const field = (k, label) =>
    `<label class="bx-dim">${label}<input type="number" inputmode="numeric" step="1" data-size="${k}" aria-label="${sizes[k]}"></label>`;
  function range(k, label, suffix = '') {
    const [min, max] = limits[k];
    return `<label class="bx-range" data-control="${k}"><span>${label}</span>
      <input type="range" min="${min}" max="${max}" step="${k === 'blur' ? 0.1 : 1}" data-look="${k}" aria-label="${label}"><output data-unit="${suffix}"></output></label>`;
  }
  const check = (k, label) =>
    `<label class="bx-check"><input type="checkbox" data-look="${k}"><span>${label}</span></label>`;
  function form(where, { desktop = false, onStyle, onSize, onFit, onReset }) {
    where.classList.add('bx-fields');
    where.innerHTML = `<div class="bx-size-row">
      <span>${desktop ? '尺寸' : '新格子'}</span>${field('w', '宽')}${field('h', '高')}
      ${desktop ? '<button type="button" data-fit title="按内容调整高度">适应</button>' : '<small>px</small>'}
      </div>
      ${desktop ? `<div class="bx-size-row"><span>位置</span>${field('x', 'X')}${field('y', 'Y')}<small>px</small></div>` : ''}
      <div class="bx-field-head"><b>${desktop ? '格子外观' : '默认外观'}</b><button type="button" data-reset>${desktop ? '跟随默认' : '恢复默认'}</button></div>
      <div class="bx-materials" role="group" aria-label="格子材质">
       <button type="button" data-mat="liquid">水滴玻璃</button>
       <button type="button" data-mat="frost">磨砂</button><button type="button" data-mat="solid">纯色</button>
      </div>
      <div class="bx-swatches" role="group" aria-label="格子底色">
        ${colors.map(([value, label]) => `<button type="button" data-tint="${value}" title="${label}" aria-label="${label}" style="--chip:${value}"></button>`).join('')}
        <label class="bx-custom" title="自选颜色"><input type="color" aria-label="自选颜色" data-look="tint"></label>
      </div>
      ${range('transparency', '透明度', '%')}
      ${range('bend', '折射强度')}
      ${range('blur', '模糊', ' px')}
      ${range('radius', '圆角', ' px')}
      <details class="bx-detail"><summary>图标和文字</summary>
        ${range('icon', '图标大小', ' px')}${range('text', '文字大小', ' px')}
        <div class="bx-flags">${check('playful', '手写标题')}${check('count', '显示数量')}</div>
      </details>`;
    const get = (s) => where.querySelector(s);
    let look,
      bounds,
      editing = false;
    function setDimensions(values, area = {}, locked = false, fold = false) {
      bounds = values;
      const w = Math.floor(area.w || 8192),
        h = Math.floor(area.h || 8192);
      const ranges = {
        w: [Math.min(minWidth, w), w],
        h: [Math.min(minHeight, h), h],
        x: [0, Math.max(0, w - values.w)],
        y: [0, Math.max(0, h - values.h)],
      };
      for (const input of where.querySelectorAll('input[data-size]')) {
        const key = input.dataset.size;
        const [min, max] = ranges[key];
        input.min = min;
        input.max = Math.floor(max);
        if (document.activeElement !== input) input.value = Math.round(values[key]);
        input.disabled = locked || (fold && key === 'h');
      }
      if (desktop) get('[data-fit]').disabled = locked || fold;
    }
    function setStyle(next) {
      look = style(next);
      for (const button of where.querySelectorAll('[data-mat]'))
        button.setAttribute('aria-pressed', String(button.dataset.mat === look.material));
      for (const button of where.querySelectorAll('[data-tint]'))
        button.setAttribute('aria-pressed', String(button.dataset.tint === look.tint));
      const custom = get('.bx-custom');
      const selected = !colors.some(([c]) => c === look.tint);
      custom.classList.toggle('bx-picked', selected);
      custom.style.setProperty('--chosen', selected ? look.tint : '');
      for (const input of where.querySelectorAll('[data-look]')) {
        const k = input.dataset.look;
        const v = look[k];
        if (input.type === 'checkbox') input.checked = v;
        else if (input.type === 'color') {
          if (input !== document.activeElement) input.value = v === 'auto' ? '#ffffff' : v;
        } else {
          input.value = v;
          const o = input.nextElementSibling;
          o.value = v + o.dataset.unit;
          input.style.setProperty('--pct', ((v - input.min) / (input.max - input.min)) * 100 + '%');
        }
      }
      for (const k of ['transparency', 'bend', 'blur']) {
        const row = get('[data-control=' + k + ']');
        const inactive = look.material === 'solid' || (k === 'bend' && look.material !== 'liquid');
        row.inert = inactive;
        row.querySelector('input').disabled = inactive;
      }
    }
    function change(attr, v, commit = true) {
      setStyle({ ...look, [attr]: v });
      editing = !commit;
      onStyle(look, commit);
    }
    where.addEventListener('click', (e) => {
      const b = e.target.closest('button');
      if (!b) return;
      if (b.dataset.mat) {
        const material = b.dataset.mat;
        if (material === 'frost' && look.material !== 'frost' && look.blur === 0) look.blur = 14;
        else if (material === 'liquid' && look.material === 'frost' && look.blur === 14) look.blur = 0;
        change('material', material);
      }
      if (b.dataset.tint) change('tint', b.dataset.tint);
      if (b.hasAttribute('data-reset')) onReset();
      if (b.hasAttribute('data-fit')) onFit();
    });
    where.addEventListener('input', (e) => {
      const input = e.target,
        k = input.dataset.look;
      if (k && input.type !== 'checkbox')
        change(k, input.type === 'range' ? input.valueAsNumber : input.value, false);
    });
    where.addEventListener('change', (e) => {
      const input = e.target,
        k = input.dataset.look,
        s = input.dataset.size;
      e.stopPropagation();
      if (s) {
        const v = Number.isFinite(input.valueAsNumber)
          ? Math.min(Number(input.max), Math.max(Number(input.min), Math.round(input.valueAsNumber)))
          : Math.round(bounds[s]);
        input.value = v;
        onSize(s, v);
      } else if (k) {
        change(
          k,
          input.type === 'checkbox' ? input.checked : input.type === 'range' ? input.valueAsNumber : input.value,
        );
      }
    });
    where.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && e.target.dataset.size) {
        e.preventDefault();
        e.target.blur();
      }
      if (e.key === 'Escape' && e.target.dataset.size) e.target.value = Math.round(bounds[e.target.dataset.size]);
    });
    return { setStyle, setDimensions, editing: () => editing };
  }
  window.LiteBoxEditor = Object.freeze({ form });
})();
