// The loading screen of the old Web app, drawn by the page while the program is on its way:
// a slanted grid with the logo in its cells, filled as far as the download is. The apps draw the
// same picture themselves (ui/src/components/loader.rs). finish_web_page.py fills in CELLS
// (made by make_loader_cells.py) and SIZE, the bytes of the program.
(() => {
  let wasmExports = null;
  const syncEyeDropper = (instance) => {
    if (!instance || !instance.exports) return;
    wasmExports = instance.exports;
    if (typeof wasmExports.zt_eyedropper_set_supported === 'function') {
      const ok = window.isSecureContext && typeof window.EyeDropper === 'function';
      wasmExports.zt_eyedropper_set_supported(ok ? 1 : 0);
    }
  };
  const wrapWasm = (fn) =>
    typeof fn === 'function'
      ? function (...args) {
          return fn.apply(this, args).then((result) => {
            syncEyeDropper(result && (result.instance || result));
            return result;
          });
        }
      : fn;
  WebAssembly.instantiate = wrapWasm(WebAssembly.instantiate);
  WebAssembly.instantiateStreaming = wrapWasm(WebAssembly.instantiateStreaming);

  // The program hands a file over as a data address with a name; browsers only store it when
  // the link says so. It also triggers the browser EyeDropper via zt-eyedropper://pick.
  const click = HTMLAnchorElement.prototype.click;
  HTMLAnchorElement.prototype.click = function () {
    if (this.href === 'zt-eyedropper://pick') {
      if (window.isSecureContext && typeof window.EyeDropper === 'function') {
        new window.EyeDropper()
          .open()
          .then((picked) => {
            const hex = picked && typeof picked.sRGBHex === 'string' ? picked.sRGBHex : '';
            const rgb = /^#[0-9a-fA-F]{6}$/.test(hex) ? parseInt(hex.slice(1), 16) : -1;
            wasmExports?.zt_eyedropper_finish?.(rgb >= 0 ? 0x01000000 | rgb : 0);
          })
          .catch(() => {
            wasmExports?.zt_eyedropper_finish?.(0);
          });
      } else {
        wasmExports?.zt_eyedropper_finish?.(0);
      }
      return;
    }
    const named = /^data:[a-z]+\/[a-z+.-]+;name=([^,]*),/.exec(this.href);
    if (named) {
      this.removeAttribute('target');
      this.download = decodeURIComponent(named[1]);
    }
    click.call(this);
  };

  const CELLS = Uint8Array.from(atob('%CELLS%'), (c) => c.charCodeAt(0));
  const SIZE = Number('%SIZE%');
  const COLUMNS = 88;
  const REACH = COLUMNS / 2;
  const SLOPE = Math.tan((12 * Math.PI) / 180);
  const ACCENT = '#006fee';
  const DOWNLOADED = 0.85;
  const texts = (navigator.language || '').toLowerCase().startsWith('vi')
    ? ['Không tải được ZoneTrading. Hãy kiểm tra mạng.', 'Thử lại', 'Đang tải']
    : ['ZoneTrading could not be loaded. Check your connection.', 'Try again', 'Loading'];
  const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

  // Opened from the landing page's launch, which ends on a dark candle filling the screen: the
  // page stays that plain dark until the chart shows, with no second loading picture.
  const launched = (() => {
    try {
      const value = sessionStorage.getItem('zt-launched');
      sessionStorage.removeItem('zt-launched');
      return value === '1';
    } catch {
      return false;
    }
  })();

  const root = document.createElement('div');
  root.id = 'zt-loader';
  if (launched) root.dataset.plain = 'true';
  root.setAttribute('role', 'progressbar');
  root.setAttribute('aria-label', texts[2]);
  const canvas = root.appendChild(document.createElement('canvas'));
  document.body.appendChild(root);
  const context = canvas.getContext('2d');

  let target = 0;
  let shown = 0;
  let last = performance.now();
  let downloadedAt = 0;
  let width = 0;
  let height = 0;
  let cell = 1;
  let logo = 0;
  let ground = null;
  let pointer = null;
  let dirty = true;
  let running = true;
  const hovered = new Map();

  const project = (x, y) => [width / 2 + x, height / 2 + y + x * SLOPE];

  const drawGround = (ratio) => {
    ground = document.createElement('canvas');
    ground.width = canvas.width;
    ground.height = canvas.height;
    const c = ground.getContext('2d');
    const columns = Math.ceil(width / cell / 2) + 1;
    const rows = Math.ceil((height + width * SLOPE) / cell / 2) + 1;
    c.setTransform(ratio, 0, 0, ratio, 0, 0);
    c.fillStyle = '#38383f';
    c.fillRect(0, 0, width, height);
    c.strokeStyle = '#080808';
    c.lineWidth = Math.min(0.6, cell * 0.12);
    c.beginPath();
    for (let column = -columns; column <= columns; column++) {
      c.moveTo(...project((column - 0.5) * cell, -rows * cell));
      c.lineTo(...project((column - 0.5) * cell, rows * cell));
    }
    for (let row = -rows; row <= rows; row++) {
      c.moveTo(...project(-columns * cell, (row - 0.5) * cell));
      c.lineTo(...project(columns * cell, (row - 0.5) * cell));
    }
    c.stroke();
    const halo = Math.max(logo * 0.85, Math.min(width, height) * 0.62);
    const middle = [width / 2, height / 2];
    const mask = c.createRadialGradient(...middle, 0, ...middle, halo);
    for (const [at, alpha] of [[0, 0.28], [0.25, 0.24], [0.55, 0.12], [0.8, 0.035], [1, 0]]) {
      mask.addColorStop(at, `rgba(0, 0, 0, ${alpha})`);
    }
    c.globalCompositeOperation = 'destination-in';
    c.fillStyle = mask;
    c.fillRect(0, 0, width, height);
  };

  const resize = () => {
    width = innerWidth;
    height = innerHeight;
    const ratio = Math.min(3, Math.max(2, devicePixelRatio || 1));
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
    logo = Math.max(0, Math.min(480, width - 32, (height - 32) / (1 + SLOPE)));
    cell = (logo || 480) / COLUMNS;
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    hovered.clear();
    if (width && height) drawGround(ratio);
    dirty = true;
  };

  const paintCell = (column, row, color, opacity) => {
    context.fillStyle = color;
    context.globalAlpha = opacity;
    const gap = cell * 0.1;
    const side = cell - gap * 2;
    context.fillRect((column - 0.5) * cell + gap, (row - 0.5) * cell + gap, side, side);
  };

  const paint = () => {
    if (launched) return;
    context.clearRect(0, 0, width, height);
    if (ground) context.drawImage(ground, 0, 0, width, height);
    context.save();
    context.translate(width / 2, height / 2);
    context.transform(1, SLOPE, 0, 1, 0, 0);
    for (const one of hovered.values()) {
      paintCell(one.column, one.row, ACCENT, one.opacity * 0.24);
    }
    for (let i = 0; logo > 0 && i < CELLS.length; i += 3) {
      const column = (CELLS[i] << 24) >> 24;
      const row = (CELLS[i + 1] << 24) >> 24;
      const from = (column + row + REACH * 2) / (REACH * 4);
      const full = shown >= 1 ? 1 : Math.max(0, Math.min(1, (shown - from) * 12 + 0.65));
      const ink = Math.min(1, Math.sqrt(CELLS[i + 2] / 255) * 1.25);
      paintCell(column, row, full > 0.1 ? ACCENT : '#fafafa', (0.1 + full * 0.9) * ink);
    }
    context.restore();
  };

  const finish = () => {
    running = false;
    removeEventListener('resize', resize);
    root.dataset.leaving = 'true';
    setTimeout(() => root.remove(), still ? 0 : 460);
  };

  const draw = (now) => {
    if (!running) return;
    const passed = Math.max(0, Math.min(50, now - last));
    last = now;
    // Nobody counts the steps after the download, so it only nears the end until they are done.
    if (downloadedAt && target < 1) {
      target = DOWNLOADED + 0.12 * (1 - Math.exp(-(now - downloadedAt) / 1500));
    }
    const before = shown;
    shown = still ? target : shown + (target - shown) * (1 - Math.exp(-passed / 95));
    if (Math.abs(target - shown) < 0.0005) shown = target;
    const key = pointer && `${pointer.column}:${pointer.row}`;
    if (pointer && !hovered.has(key)) hovered.set(key, { ...pointer, opacity: 0 });
    for (const [name, one] of hovered) {
      const goal = name === key ? 1 : 0;
      one.opacity += (goal - one.opacity) * (still ? 1 : 1 - Math.exp(-passed / 100));
      if (name !== key && one.opacity < 0.001) hovered.delete(name);
      dirty = true;
    }
    if (dirty || before !== shown) {
      paint();
      dirty = false;
      root.setAttribute('aria-valuenow', Math.round(shown * 100));
    }
    if (shown >= 1) return finish();
    requestAnimationFrame(draw);
  };

  const fail = () => {
    if (!running || target >= 1) return;
    running = false;
    root.replaceChildren();
    root.setAttribute('role', 'alert');
    const text = root.appendChild(document.createElement('p'));
    text.textContent = texts[0];
    const again = root.appendChild(document.createElement('button'));
    again.textContent = texts[1];
    again.onclick = () => location.reload();
  };

  // Counts the program's bytes as they arrive, and passes them on unchanged.
  const ask = window.fetch.bind(window);
  window.fetch = async (input, options) => {
    const url = String(input && input.url ? input.url : input);
    if (!/\.wasm(\?|$)/.test(url)) return ask(input, options);
    window.fetch = ask;
    let answer;
    try {
      answer = await ask(input, options);
    } catch (error) {
      fail();
      throw error;
    }
    if (!answer.ok || !answer.body) {
      if (!answer.ok) fail();
      return answer;
    }
    let received = 0;
    const reader = answer.body.getReader();
    const body = new ReadableStream({
      async pull(stream) {
        try {
          const { done, value } = await reader.read();
          if (done) {
            downloadedAt = performance.now();
            return stream.close();
          }
          received += value.length;
          target = Math.max(target, Math.min(1, received / SIZE) * DOWNLOADED);
          stream.enqueue(value);
        } catch (error) {
          fail();
          stream.error(error);
        }
      },
      cancel: (reason) => reader.cancel(reason),
    });
    const { status, statusText, headers } = answer;
    return new Response(body, { status, statusText, headers });
  };

  // Makepad takes its own cover away once the first pictures are on screen.
  const cover = document.querySelector('.canvas_loader');
  const watch = new MutationObserver(() => {
    if (!cover.isConnected) {
      watch.disconnect();
      target = 1;
    }
  });
  watch.observe(document.body, { childList: true, subtree: true });

  root.addEventListener('pointermove', (event) => {
    const x = event.clientX - width / 2;
    const y = event.clientY - height / 2 - x * SLOPE;
    pointer = { column: Math.floor(x / cell + 0.5), row: Math.floor(y / cell + 0.5) };
  });
  root.addEventListener('pointerleave', () => (pointer = null));
  addEventListener('resize', resize);
  resize();
  requestAnimationFrame(draw);
})();
