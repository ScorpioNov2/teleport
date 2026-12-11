(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const SVG_NS = 'http://www.w3.org/2000/svg';
  const MAX_TEXTS = 50;

  // localStorage có thể bị chặn (chế độ riêng tư...), nên luôn bọc try/catch.
  const store = {
    get(k) { try { return localStorage.getItem(k); } catch { return null; } },
    set(k, v) { try { localStorage.setItem(k, v); } catch { /* bỏ qua */ } },
  };

  // ═══════════════════════════ Icon ═══════════════════════════
  // Mỗi icon là MỘT đường path trên lưới 24x24 (nét 1.75, đầu bo tròn).
  // Thêm icon mới: thêm một dòng vào đây rồi dùng <svg data-icon="tên"> hoặc icon('tên').
  const ICONS = {
    logo:     'M7 4 3 8l4 4M3 8h13M17 20l4-4-4-4M21 16H8',
    wifi:     'M2 9a15 15 0 0 1 20 0M5.5 12.5a10 10 0 0 1 13 0M9 16a5 5 0 0 1 6 0M12 19.5h.01',
    'wifi-off': 'M2 9a15 15 0 0 1 4-2.6M10 5.2A15 15 0 0 1 22 9M5.5 12.5a10 10 0 0 1 3.2-2.2M13.5 10a10 10 0 0 1 5 2.5M9 16a5 5 0 0 1 6 0M12 19.5h.01M3 3l18 18',
    refresh:  'M20 11a8 8 0 0 0-14.9-3M4 4v4h4M4 13a8 8 0 0 0 14.9 3M20 20v-4h-4',
    globe:    'M3 12a9 9 0 1 0 18 0 9 9 0 1 0-18 0M3 12h18M12 3c2.5 2.6 3.8 5.6 3.8 9S14.5 18.4 12 21c-2.5-2.6-3.8-5.6-3.8-9S9.5 5.6 12 3z',
    sun:      'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4',
    moon:     'M20.5 13.5A8.5 8.5 0 1 1 10.5 3.5a6.5 6.5 0 0 0 10 10z',
    monitor:  'M4 4h16a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM8 20h8M12 16v4',
    upload:   'M12 16V4m0 0L7.5 8.5M12 4l4.5 4.5M4 15v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3',
    download: 'M12 4v12m0 0-4.5-4.5M12 16l4.5-4.5M4 20h16',
    trash:    'M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V4h6v3',
    copy:     'M9 9h10a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H9a1 1 0 0 1-1-1V10a1 1 0 0 1 1-1zM16 9V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3',
    check:    'M5 12.5l4.5 4.5L19 7.5',
    paste:    'M9 4h6v3H9zM9 5.5H7a1 1 0 0 0-1 1V20a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V6.5a1 1 0 0 0-1-1h-2M9 12h6M9 16h4',
    send:     'M21 3 10.5 13.5M21 3l-6.5 18-4-7.5L3 9.5 21 3z',
    file:     'M14 3H7a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V7zM14 3v4h4',
    link:     'M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1',
    text:     'M5 6h14M5 12h14M5 18h9',
    x:        'M6 6l12 12M18 6 6 18',
    alert:    'M12 8v5M12 16.5h.01M10.3 4.2 2.9 17a2 2 0 0 0 1.7 3h14.8a2 2 0 0 0 1.7-3L13.7 4.2a2 2 0 0 0-3.4 0z',
  };

  function setIcon(svg, name) {
    const path = document.createElementNS(SVG_NS, 'path');
    path.setAttribute('d', ICONS[name] || '');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('data-icon', name);
    svg.setAttribute('aria-hidden', 'true');
    svg.replaceChildren(path);
  }

  function icon(name) {
    const svg = document.createElementNS(SVG_NS, 'svg');
    setIcon(svg, name);
    return svg;
  }

  function hydrateIcons(root = document) {
    root.querySelectorAll('svg[data-icon]').forEach((s) => setIcon(s, s.getAttribute('data-icon')));
  }

  // ═══════════════════════════ Đa ngôn ngữ ═══════════════════════════
  // Ngôn ngữ nằm trong assets/i18n/<mã>.json và được máy chủ liệt kê ở /api/locales.
  let locales = [];
  let base = {};   // tiếng Anh, dùng khi ngôn ngữ hiện tại thiếu khóa
  let dict = {};
  let lang = 'en';

  function t(key, params) {
    let s = dict[key] ?? base[key] ?? key;
    if (params) s = s.replace(/\{(\w+)\}/g, (_, k) => (k in params ? params[k] : ''));
    return s;
  }

  async function fetchDict(code) {
    const res = await fetch(`/i18n/${encodeURIComponent(code)}`);
    if (!res.ok) throw new Error(String(res.status));
    return res.json();
  }

  function pickLang() {
    const has = (c) => locales.some((l) => l.code === c);
    const saved = store.get('ld-lang');
    if (saved && has(saved)) return saved;
    for (const tag of navigator.languages || [navigator.language]) {
      const low = String(tag).toLowerCase();
      if (has(low)) return low;
      if (has(low.split('-')[0])) return low.split('-')[0];
    }
    return 'en';
  }

  const touchDevice = window.matchMedia('(hover: none) and (pointer: coarse)').matches;

  function applyStatic() {
    document.documentElement.lang = lang;
    document.title = t('app.title');
    document.querySelector('#drop .hint').dataset.i18n = touchDevice ? 'drop.hintTouch' : 'drop.hint';
    document.querySelectorAll('[data-i18n]').forEach((el) => { el.textContent = t(el.dataset.i18n); });
    document.querySelectorAll('[data-i18n-placeholder]').forEach((el) => { el.placeholder = t(el.dataset.i18nPlaceholder); });
    document.querySelectorAll('[data-i18n-aria]').forEach((el) => { el.setAttribute('aria-label', t(el.dataset.i18nAria)); });
    document.querySelectorAll('[data-i18n-title]').forEach((el) => { el.title = t(el.dataset.i18nTitle); });
    $('langCode').textContent = lang.toUpperCase();
    $('langSelect').value = lang;
    applyTheme();
    setConn(connState);
  }

  async function setLang(code, persist) {
    try {
      dict = code === 'en' ? base : await fetchDict(code);
      lang = code;
    } catch {
      dict = base;
      lang = 'en';
    }
    if (persist) store.set('ld-lang', lang);
    applyStatic();
    renderFiles();
    renderTexts();
  }

  // ═══════════════════════════ Giao diện sáng/tối ═══════════════════════════
  const MODES = ['auto', 'light', 'dark'];
  const THEME_ICON = { auto: 'monitor', light: 'sun', dark: 'moon' };
  let mode = MODES.includes(store.get('ld-theme')) ? store.get('ld-theme') : 'auto';

  function applyTheme() {
    const root = document.documentElement;
    if (mode === 'auto') delete root.dataset.theme;
    else root.dataset.theme = mode;
    setIcon($('themeIcon'), THEME_ICON[mode]);
    const label = t('theme.label', { mode: t(`theme.${mode}`) });
    $('themeBtn').setAttribute('aria-label', label);
    $('themeBtn').title = label;
  }

  // ═══════════════════════════ Tiện ích ═══════════════════════════
  const files = new Map(); // name -> {name, size, timestamp}
  let texts = [];          // mới nhất ở đầu

  // Tạo phần tử DOM. Nội dung luôn đi qua textContent nên không có nguy cơ XSS.
  function h(tag, props = {}, ...kids) {
    const node = document.createElement(tag);
    for (const [k, v] of Object.entries(props)) {
      if (k === 'class') node.className = v;
      else if (k === 'text') node.textContent = v;
      else if (k.startsWith('on')) node.addEventListener(k.slice(2), v);
      else node.setAttribute(k, v);
    }
    node.append(...kids);
    return node;
  }

  function fmtSize(n) {
    const units = ['b', 'kb', 'mb', 'gb', 'tb'];
    let i = 0;
    while (n >= 1024 && i < units.length - 1) { n /= 1024; i++; }
    const digits = i === 0 || n >= 100 ? 0 : 1;
    return `${n.toLocaleString(lang, { maximumFractionDigits: digits })} ${t(`unit.${units[i]}`)}`;
  }

  function fmtTime(ts) {
    const d = new Date(ts * 1000);
    const time = d.toLocaleTimeString(lang, { hour: '2-digit', minute: '2-digit' });
    if (d.toDateString() === new Date().toDateString()) return time;
    return `${d.toLocaleDateString(lang, { day: '2-digit', month: '2-digit' })} ${time}`;
  }

  let toastTimer;
  function toast(msg) {
    const el = $('toast');
    el.textContent = msg;
    el.classList.add('show');
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.remove('show'), 3500);
  }

  // Máy chủ trả về { code, error }; giao diện dịch theo `code`.
  async function errorMessage(res) {
    try {
      const j = await res.json();
      const key = `err.${j.code}`;
      if (j.code && (key in dict || key in base)) return t(key);
    } catch { /* không phải JSON */ }
    return t('err.generic', { status: res.status });
  }

  // Biến URL trong đoạn text thành liên kết bấm được (chỉ http/https).
  function linkify(text) {
    const frag = document.createDocumentFragment();
    const re = /https?:\/\/[^\s<>"']+/g;
    let last = 0, m;
    while ((m = re.exec(text))) {
      let url = m[0];
      const trail = url.match(/[.,;:!?)\]]+$/);
      if (trail) url = url.slice(0, -trail[0].length);
      frag.append(text.slice(last, m.index));
      frag.append(h('a', { href: url, target: '_blank', rel: 'noopener noreferrer', text: url }));
      last = m.index + url.length;
      re.lastIndex = last;
    }
    frag.append(text.slice(last));
    return frag;
  }

  // Trên http:// (không phải localhost) navigator.clipboard không dùng được, nên cần phương án dự phòng.
  async function copyText(text) {
    if (navigator.clipboard && window.isSecureContext) {
      try { await navigator.clipboard.writeText(text); return true; } catch { /* thử cách khác */ }
    }
    const ta = h('textarea', { readonly: '', 'aria-hidden': 'true' });
    ta.value = text;
    ta.style.cssText = 'position:fixed;top:0;left:0;opacity:0;';
    document.body.append(ta);
    ta.focus();
    ta.select();
    ta.setSelectionRange(0, text.length);
    let ok = false;
    try { ok = document.execCommand('copy'); } catch { /* bỏ qua */ }
    ta.remove();
    return ok;
  }

  // ═══════════════════════════ Hiển thị danh sách ═══════════════════════════
  function renderTexts() {
    const list = $('textList');
    if (!texts.length) {
      list.replaceChildren(h('li', { class: 'row empty', text: t('texts.empty') }));
      return;
    }
    list.replaceChildren(...texts.map((item) => {
      const isUrl = /^https?:\/\/\S+$/.test(item.content);
      const ic = icon('copy');
      const label = h('span', { text: t('copy.copy') });
      const btn = h('button', { type: 'button', class: 'btn' }, ic, label);
      let timer;
      btn.addEventListener('click', async () => {
        if (!(await copyText(item.content))) { toast(t('copy.failed')); return; }
        setIcon(ic, 'check');
        label.textContent = t('copy.done');
        clearTimeout(timer);
        timer = setTimeout(() => { setIcon(ic, 'copy'); label.textContent = t('copy.copy'); }, 2000);
      });
      return h('li', { class: 'row' },
        h('span', { class: 'tile' }, icon(isUrl ? 'link' : 'text')),
        h('div', {},
          h('div', { class: 'text' }, linkify(item.content)),
          h('div', { class: 'meta' }, h('span', { text: fmtTime(item.timestamp) }))),
        h('div', { class: 'actions' }, btn));
    }));
  }

  function renderFiles() {
    const list = $('fileList');
    const sorted = [...files.values()].sort((a, b) => b.timestamp - a.timestamp || a.name.localeCompare(b.name));
    $('fileCount').textContent = sorted.length ? `(${sorted.length})` : '';
    if (!sorted.length) {
      list.replaceChildren(h('li', { class: 'row empty', text: t('files.empty') }));
      return;
    }
    list.replaceChildren(...sorted.map((f) => {
      const del = h('button', {
        type: 'button', class: 'btn icon-only danger',
        'aria-label': t('file.delete'), title: t('file.delete'),
        onclick: () => removeFile(f.name),
      }, icon('trash'));
      const dl = h('a', {
        class: 'btn primary', href: `/api/download/${encodeURIComponent(f.name)}`, download: f.name,
      }, icon('download'), h('span', { text: t('file.download') }));
      return h('li', { class: 'row' },
        h('span', { class: 'tile' }, icon('file')),
        h('div', {},
          h('div', { class: 'name', text: f.name }),
          h('div', { class: 'meta' },
            h('span', { text: fmtSize(f.size) }),
            h('span', { text: fmtTime(f.timestamp) }))),
        h('div', { class: 'actions' }, dl, del));
    }));
  }

  async function removeFile(name) {
    if (!confirm(t('file.confirmDelete', { name }))) return;
    try {
      const res = await fetch(`/api/files/${encodeURIComponent(name)}`, { method: 'DELETE' });
      if (!res.ok && res.status !== 404) throw new Error(await errorMessage(res));
      files.delete(name);
      renderFiles();
    } catch (e) {
      toast(e.message || t('err.delete'));
    }
  }

  function addText(item) {
    if (texts.some((x) => x.id === item.id)) return;
    texts.unshift(item);
    texts = texts.slice(0, MAX_TEXTS);
    renderTexts();
  }

  // ═══════════════════════════ Đồng bộ thời gian thực (SSE) ═══════════════════════════
  let connState = 'retry';

  function setConn(state) {
    connState = state;
    $('conn').dataset.state = state;
    $('connText').textContent = t(`conn.${state}`);
    setIcon($('connIcon'), state === 'down' ? 'wifi-off' : 'wifi');
  }

  async function loadInit() {
    try {
      const res = await fetch('/api/init', { cache: 'no-store' });
      if (!res.ok) throw new Error(await errorMessage(res));
      const data = await res.json();
      files.clear();
      for (const f of data.files) files.set(f.name, f);
      texts = data.texts;
      renderFiles();
      renderTexts();
      return true;
    } catch (e) {
      toast(e.message || t('err.load'));
      return false;
    }
  }

  function handleEvent(ev) {
    switch (ev.type) {
      case 'FileAdded':
        files.set(ev.name, { name: ev.name, size: ev.size, timestamp: ev.timestamp });
        renderFiles();
        break;
      case 'FileDeleted':
        files.delete(ev.name);
        renderFiles();
        break;
      case 'TextAdded':
        addText({ id: ev.id, content: ev.content, timestamp: ev.timestamp });
        break;
      case 'Resync':
        loadInit();
        break;
    }
  }

  function connect() {
    const es = new EventSource('/api/events');
    es.onopen = () => { setConn('ok'); loadInit(); }; // tải lại để bù sự kiện bị lỡ khi mất kết nối
    es.onmessage = (m) => {
      try { handleEvent(JSON.parse(m.data)); } catch { /* bỏ qua gói lỗi */ }
    };
    es.onerror = () => {
      if (es.readyState === EventSource.CLOSED) {
        setConn('down');
        es.close();
        setTimeout(connect, 3000);
      } else {
        setConn('retry'); // trình duyệt tự thử lại
      }
    };
  }

  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible') loadInit(); // điện thoại vừa mở lại màn hình
  });

  // ═══════════════════════════ Upload ═══════════════════════════
  const queue = [];
  let running = false;

  function enqueue(list) {
    for (const f of list) queue.push(f);
    pump();
  }

  async function pump() {
    if (running) return;
    running = true;
    while (queue.length) await uploadOne(queue.shift());
    running = false;
  }

  function uploadRow(name) {
    const pct = h('span', { text: '0%' });
    const speed = h('span');
    const stat = h('span', { class: 'up-stat' }, pct, speed);
    const fill = h('i');
    const bar = h('div', { class: 'bar', role: 'progressbar', 'aria-valuemin': '0', 'aria-valuemax': '100', 'aria-valuenow': '0' }, fill);
    const li = h('li', { class: 'up' }, h('span', { class: 'up-name', text: name }), stat, bar);
    $('uploads').append(li);

    return {
      progress(p, bytesPerSec) {
        fill.style.width = `${p}%`;
        bar.setAttribute('aria-valuenow', String(Math.floor(p)));
        pct.textContent = `${Math.floor(p)}%`;
        speed.textContent = t('unit.perSecond', { size: fmtSize(bytesPerSec) });
      },
      done() {
        fill.style.width = '100%';
        li.classList.add('is-done');
        stat.replaceChildren(icon('check'), h('span', { text: t('upload.done') }));
        setTimeout(() => li.remove(), 2500);
      },
      fail(msg) {
        li.classList.add('is-fail');
        fill.style.width = '100%';
        stat.replaceChildren(
          icon('alert'),
          h('span', { text: msg }),
          h('button', {
            type: 'button', class: 'icon-btn', 'aria-label': t('dismiss'), title: t('dismiss'),
            onclick: () => li.remove(),
          }, icon('x')));
      },
    };
  }

  function uploadOne(file) {
    return new Promise((resolve) => {
      const row = uploadRow(file.name);
      const fd = new FormData();
      fd.append('file', file, file.name);

      const xhr = new XMLHttpRequest();
      const t0 = performance.now();
      xhr.open('POST', '/api/upload');
      xhr.upload.onprogress = (e) => {
        if (!e.lengthComputable) return;
        const secs = Math.max((performance.now() - t0) / 1000, 0.001);
        row.progress((e.loaded / e.total) * 100, e.loaded / secs);
      };
      xhr.onload = () => {
        if (xhr.status >= 200 && xhr.status < 300) {
          row.done();
          try {
            for (const f of JSON.parse(xhr.responseText).files) files.set(f.name, f);
            renderFiles();
          } catch { /* SSE sẽ cập nhật */ }
        } else {
          let msg = t('err.generic', { status: xhr.status });
          try {
            const j = JSON.parse(xhr.responseText);
            const key = `err.${j.code}`;
            if (j.code && (key in dict || key in base)) msg = t(key);
          } catch { /* giữ thông báo mặc định */ }
          row.fail(msg);
        }
        resolve();
      };
      xhr.onerror = () => { row.fail(t('err.network')); resolve(); };
      xhr.onabort = () => { row.fail(t('err.aborted')); resolve(); };
      xhr.send(fd);
    });
  }

  // ═══════════════════════════ Sự kiện giao diện ═══════════════════════════
  const drop = $('drop');
  const input = $('fileInput');

  input.addEventListener('change', () => {
    enqueue(input.files);
    input.value = ''; // cho phép chọn lại cùng một file
  });

  const hasFiles = (e) => e.dataTransfer && Array.from(e.dataTransfer.types || []).includes('Files');
  let depth = 0;
  window.addEventListener('dragenter', (e) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    depth++;
    drop.classList.add('is-over');
  });
  window.addEventListener('dragover', (e) => { if (hasFiles(e)) e.preventDefault(); });
  window.addEventListener('dragleave', (e) => {
    if (!hasFiles(e)) return;
    depth = Math.max(0, depth - 1);
    if (!depth) drop.classList.remove('is-over');
  });
  window.addEventListener('drop', (e) => {
    if (!hasFiles(e)) return;
    e.preventDefault();
    depth = 0;
    drop.classList.remove('is-over');
    enqueue(e.dataTransfer.files);
  });

  // Dán ảnh/file từ clipboard (ví dụ ảnh chụp màn hình) bằng Ctrl+V.
  window.addEventListener('paste', (e) => {
    const list = e.clipboardData && e.clipboardData.files;
    if (list && list.length) { e.preventDefault(); enqueue(list); }
  });

  const form = $('textForm');
  const textInput = $('textInput');
  const sendBtn = $('sendBtn');

  form.addEventListener('submit', async (e) => {
    e.preventDefault();
    const content = textInput.value.trim();
    if (!content) return;
    sendBtn.disabled = true;
    try {
      const res = await fetch('/api/text', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ content }),
      });
      if (!res.ok) throw new Error(await errorMessage(res));
      addText(await res.json());
      textInput.value = '';
    } catch (err) {
      toast(err.message || t('err.send'));
    } finally {
      sendBtn.disabled = false;
    }
  });

  textInput.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) form.requestSubmit();
  });

  $('pasteBtn').addEventListener('click', async () => {
    if (navigator.clipboard && navigator.clipboard.readText && window.isSecureContext) {
      try {
        const text = await navigator.clipboard.readText();
        if (text) { textInput.value = text; textInput.focus(); return; }
      } catch { /* bị từ chối quyền */ }
    }
    textInput.focus();
    toast(t('paste.blocked'));
  });

  $('refreshBtn').addEventListener('click', async () => {
    if (await loadInit()) toast(t('refreshed'));
  });

  $('themeBtn').addEventListener('click', () => {
    mode = MODES[(MODES.indexOf(mode) + 1) % MODES.length];
    store.set('ld-theme', mode);
    applyTheme();
  });

  $('langSelect').addEventListener('change', (e) => setLang(e.target.value, true));

  // ═══════════════════════════ Khởi động ═══════════════════════════
  async function start() {
    hydrateIcons();

    try { locales = await (await fetch('/api/locales')).json(); }
    catch { locales = [{ code: 'en', name: 'English' }]; }
    try { base = await fetchDict('en'); } catch { base = {}; }

    $('langSelect').replaceChildren(...locales.map((l) => h('option', { value: l.code, text: l.name })));

    dict = base;
    lang = pickLang();
    if (lang !== 'en') {
      try { dict = await fetchDict(lang); } catch { lang = 'en'; dict = base; }
    }
    applyStatic();
    document.documentElement.classList.add('ready');

    renderFiles();
    renderTexts();
    connect();
  }

  start();
})();
