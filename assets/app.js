(() => {
  'use strict';

  const $ = (id) => document.getElementById(id);
  const SVG_NS = 'http://www.w3.org/2000/svg';
  const MAX_TEXTS = 50;
  const TEXT_PREVIEW_BYTES = 256 * 1024;
  const MAX_TRIES = 3;
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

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
    'file-text': 'M14 3H7a1 1 0 0 0-1 1v16a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V7zM14 3v4h4M9 13h6M9 17h6',
    image:    'M4 5h16a1 1 0 0 1 1 1v12a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1zM8.5 11a1.5 1.5 0 1 0 0-3 1.5 1.5 0 0 0 0 3zM21 16l-5-5-8 8',
    video:    'M4 6h11a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1zM16 10l5-3v10l-5-3',
    music:    'M9 18V5l11-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z',
    archive:  'M4 4h16a1 1 0 0 1 1 1v3H3V5a1 1 0 0 1 1-1zM5 8v11a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1V8M10 12h4',
    link:     'M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1',
    text:     'M5 6h14M5 12h14M5 18h9',
    lock:     'M7 11V8a5 5 0 0 1 10 0v3M6 11h12a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1v-8a1 1 0 0 1 1-1zM12 15v2',
    mic:      'M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5 11a7 7 0 0 0 14 0M12 18v3',
    stop:     'M7 7h10v10H7z',
    external: 'M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5',
    'chevron-left':  'M15 6l-6 6 6 6',
    'chevron-right': 'M9 6l6 6-6 6',
    x:        'M6 6l12 12M18 6 6 18',
    plus:     'M12 5v14M5 12h14',
    minus:    'M5 12h14',
    fit:      'M4 9V5a1 1 0 0 1 1-1h4M20 9V5a1 1 0 0 0-1-1h-4M4 15v4a1 1 0 0 0 1 1h4M20 15v4a1 1 0 0 1-1 1h-4',
    search:   'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4',
    sort:     'M7 4v16M7 20l-3-3M7 20l3-3M17 20V4M17 4l-3 3M17 4l3 3',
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
  const hasKey = (key) => key in dict || key in base;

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
    buildSortOptions();
    applyTheme();
    setConn(connState);
    renderExpiry();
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
  let maxAgeHours = null;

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

  // Máy chủ trả về { code, error, retry_after }; giao diện dịch theo `code`.
  function messageFromJson(j, status) {
    const key = `err.${j && j.code}`;
    if (j && j.code && hasKey(key)) return t(key, { seconds: j.retry_after });
    return t('err.generic', { status });
  }

  async function errorMessage(res) {
    try { return messageFromJson(await res.json(), res.status); }
    catch { return t('err.generic', { status: res.status }); }
  }

  const isUrlText = (s) => /^https?:\/\/\S+$/.test(s.trim());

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

  // Nút "Chép": đổi thành "Đã chép!" trong 2 giây.
  function copyButton(getText) {
    const ic = icon('copy');
    const label = h('span', { text: t('copy.copy') });
    const btn = h('button', { type: 'button', class: 'btn' }, ic, label);
    let timer;
    btn.addEventListener('click', async () => {
      if (!(await copyText(getText()))) { toast(t('copy.failed')); return; }
      setIcon(ic, 'check');
      label.textContent = t('copy.done');
      clearTimeout(timer);
      timer = setTimeout(() => { setIcon(ic, 'copy'); label.textContent = t('copy.copy'); }, 2000);
    });
    return btn;
  }

  // ═══════════════════════════ Loại file (khớp với src/mime.rs) ═══════════════════════════
  const KIND_EXT = {
    image: 'jpg jpeg jpe png gif webp avif bmp ico heic heif svg',
    video: 'mp4 m4v mov webm ogv',
    audio: 'mp3 m4a aac wav ogg oga opus flac weba caf',
    pdf: 'pdf',
    text: 'txt md markdown json csv tsv log xml html htm css js mjs ts tsx jsx rs py c h cpp hpp cs java go rb php sh bat ps1 yml yaml toml ini conf cfg sql tex srt vtt diff patch env gitignore kt swift lua',
  };
  const EXT_KIND = {};
  for (const [kind, list] of Object.entries(KIND_EXT)) for (const e of list.split(' ')) EXT_KIND[e] = kind;
  const KIND_ICON = { image: 'image', video: 'video', audio: 'music', pdf: 'file-text', text: 'file-text', other: 'file' };

  function kindOf(name) {
    const i = name.lastIndexOf('.');
    return (i > 0 && EXT_KIND[name.slice(i + 1).toLowerCase()]) || 'other';
  }
  const previewUrl = (name) => `/api/preview/${encodeURIComponent(name)}`;
  const downloadUrl = (name) => `/api/download/${encodeURIComponent(name)}`;

  // ═══════════════════════════ Đăng nhập bằng PIN ═══════════════════════════
  let locked = false;

  async function getSession() {
    try { return await (await fetch('/api/session', { cache: 'no-store' })).json(); }
    catch { return { auth_required: false, authed: true, numeric: false }; }
  }

  async function sessionOk() {
    const s = await getSession();
    return !s.auth_required || s.authed;
  }

  // fetch có kèm xử lý "hết phiên": máy chủ khởi động lại thì cookie cũ không còn giá trị.
  async function api(url, opts) {
    const res = await fetch(url, opts);
    if (res.status === 401) onUnauthorized();
    return res;
  }

  function onUnauthorized() {
    if (locked) return;
    locked = true;
    stopLive();
    closeViewerNow();
    showLock();
  }

  async function showLock(sess) {
    const s = sess || await getSession();
    $('main').hidden = true;
    $('conn').hidden = true;
    $('lock').hidden = false;
    $('refreshBtn').hidden = true;
    $('pinInput').inputMode = s.numeric ? 'numeric' : 'text';
    $('pinInput').value = '';
    $('lockError').textContent = '';
    setTimeout(() => $('pinInput').focus(), 50);
  }

  function enterApp() {
    locked = false;
    $('lock').hidden = true;
    $('main').hidden = false;
    $('conn').hidden = false;
    $('refreshBtn').hidden = false;
    renderFiles();
    renderTexts();
    connect();
  }

  // ═══════════════════════════ Hiển thị danh sách ═══════════════════════════
  // ── Hộp thoại xác nhận tự chế (thay cho confirm() của trình duyệt) ──
  const dlg = { el: $('dialog'), resolve: null, opener: null };

  // `opener`: nút đã kích hoạt hộp thoại; truyền rõ ràng vì Safari/Firefox macOS không focus nút khi bấm chuột.
  function confirmDialog({ title, message, confirmLabel, danger = true, opener = null }) {
    return new Promise((resolve) => {
      if (dlg.resolve) closeDialog(false);
      dlg.resolve = resolve;
      dlg.opener = opener || document.activeElement;
      $('dialogTitle').textContent = title;
      $('dialogMsg').textContent = message;
      $('dialogOkText').textContent = confirmLabel;
      $('dialogOk').classList.toggle('danger-solid', danger);
      $('dialogOk').classList.toggle('primary', !danger);
      dlg.el.hidden = false;
      document.documentElement.classList.add('dialog-open');
      $('dialogCancel').focus(); // với thao tác xóa, tiêu điểm mặc định ở "Hủy" cho an toàn
    });
  }

  function closeDialog(result) {
    if (!dlg.resolve) return;
    const done = dlg.resolve;
    dlg.resolve = null;
    dlg.el.hidden = true;
    document.documentElement.classList.remove('dialog-open');
    const o = dlg.opener;
    dlg.opener = null;
    if (o && o.isConnected) o.focus();
    done(result);
  }

  $('dialogOk').addEventListener('click', () => closeDialog(true));
  $('dialogCancel').addEventListener('click', () => closeDialog(false));
  dlg.el.addEventListener('click', (e) => { if (e.target === dlg.el) closeDialog(false); });
  // Bắt phím ở pha capture để khung xem trước phía dưới không nhận Esc/mũi tên khi popup đang mở.
  document.addEventListener('keydown', (e) => {
    if (dlg.el.hidden) return;
    e.stopImmediatePropagation();
    if (e.key === 'Escape') { e.preventDefault(); closeDialog(false); }
    else if (e.key === 'Tab') { // giữ tiêu điểm trong hộp thoại
      e.preventDefault();
      const order = [$('dialogCancel'), $('dialogOk')];
      const i = order.indexOf(document.activeElement);
      order[(i + (e.shiftKey ? -1 : 1) + order.length) % order.length].focus();
    }
  }, true);

  // ── Tìm kiếm / lọc theo loại / sắp xếp / chọn nhiều (áp dụng cho danh sách file) ──
  const SORTS = ['date-desc', 'date-asc', 'name-asc', 'name-desc', 'type', 'size-desc', 'size-asc'];
  const GROUP = { image: 'image', video: 'video', audio: 'audio', pdf: 'doc', text: 'doc', other: 'other' };
  const GROUP_ORDER = ['image', 'video', 'audio', 'doc', 'other'];
  const selected = new Set();
  let query = '';
  let kindFilter = 'all';
  let sortKey = SORTS.includes(store.get('ld-sort')) ? store.get('ld-sort') : 'date-desc';
  let shownNames = []; // tên các file đang hiển thị, đúng thứ tự trên màn hình

  const extOf = (n) => { const i = n.lastIndexOf('.'); return i > 0 ? n.slice(i + 1).toLowerCase() : ''; };
  // Bỏ dấu để gõ "bao cao" vẫn tìm ra "Báo cáo".
  const norm = (s) => s.normalize('NFD').replace(/\p{M}/gu, '').replace(/[đĐ]/g, 'd').toLowerCase();

  function compareFiles(a, b) {
    const byName = (x, y) => x.name.localeCompare(y.name, lang, { numeric: true, sensitivity: 'base' });
    switch (sortKey) {
      case 'date-asc': return a.timestamp - b.timestamp || byName(a, b);
      case 'name-asc': return byName(a, b);
      case 'name-desc': return byName(b, a);
      case 'size-desc': return b.size - a.size || byName(a, b);
      case 'size-asc': return a.size - b.size || byName(a, b);
      case 'type': {
        const ga = GROUP_ORDER.indexOf(GROUP[kindOf(a.name)]);
        const gb = GROUP_ORDER.indexOf(GROUP[kindOf(b.name)]);
        return ga - gb || extOf(a.name).localeCompare(extOf(b.name)) || byName(a, b);
      }
      default: return b.timestamp - a.timestamp || byName(a, b);
    }
  }

  function buildSortOptions() {
    const sel = $('sortSelect');
    sel.replaceChildren(...SORTS.map((k) => h('option', { value: k, text: t(`sort.${k}`) })));
    sel.value = sortKey;
  }

  function textRow(item, index) {
    const open = h('button', { type: 'button', class: 'row-open', title: t('preview.open') },
      h('span', { class: 'tile' }, icon(isUrlText(item.content) ? 'link' : 'text')),
      h('span', { class: 'row-body' },
        h('span', { class: 'text', text: item.content }),
        h('span', { class: 'meta' }, h('span', { text: fmtTime(item.timestamp) }))));
    open.addEventListener('click', () => openViewer(texts.map((x) => ({ type: 'text', id: x.id })), index, open));

    const del = h('button', {
      type: 'button', class: 'btn icon-only danger',
      'aria-label': t('text.delete'), title: t('text.delete'),
      onclick: () => deleteText(item.id),
    }, icon('trash'));
    return h('li', { class: 'row' }, open, h('div', { class: 'actions' }, copyButton(() => item.content), del));
  }

  function renderTexts() {
    const list = $('textList');
    if (!texts.length) {
      list.replaceChildren(h('li', { class: 'row empty', text: t('texts.empty') }));
      return;
    }
    list.replaceChildren(...texts.map(textRow));
  }

  function updateSelectionUi() {
    const sa = $('selectAll');
    sa.disabled = shownNames.length === 0;
    sa.checked = shownNames.length > 0 && selected.size === shownNames.length;
    sa.indeterminate = selected.size > 0 && selected.size < shownNames.length;
    $('selBar').hidden = selected.size === 0;
    $('selCount').textContent = t('select.count', { count: selected.size });
  }

  function fileRow(f, index, all) {
    const open = h('button', { type: 'button', class: 'row-open', title: t('preview.open') },
      h('span', { class: 'tile' }, icon(KIND_ICON[kindOf(f.name)])),
      h('span', { class: 'row-body' },
        h('span', { class: 'name', text: f.name }),
        h('span', { class: 'meta' },
          h('span', { text: fmtSize(f.size) }),
          h('span', { text: fmtTime(f.timestamp) }))));
    open.addEventListener('click', () => openViewer(all.map((x) => ({ type: 'file', name: x.name })), index, open));

    const dl = h('a', { class: 'btn primary', href: downloadUrl(f.name), download: f.name },
      icon('download'), h('span', { text: t('file.download') }));
    const del = h('button', {
      type: 'button', class: 'btn icon-only danger',
      'aria-label': t('file.delete'), title: t('file.delete'),
      onclick: (e) => deleteFile(f.name, e.currentTarget),
    }, icon('trash'));

    const cb = h('input', { type: 'checkbox', 'aria-label': t('select.row', { name: f.name }) });
    cb.checked = selected.has(f.name);
    const li = h('li', { class: `row has-check${cb.checked ? ' is-selected' : ''}` },
      h('label', { class: 'check rowcheck' }, cb, h('span', { class: 'box' }, icon('check'))),
      open, h('div', { class: 'actions' }, dl, del));
    cb.addEventListener('change', () => {
      if (cb.checked) selected.add(f.name); else selected.delete(f.name);
      li.classList.toggle('is-selected', cb.checked);
      updateSelectionUi();
    });
    return li;
  }

  function renderExpiry() {
    const el = $('expiry');
    if (maxAgeHours) {
      const n = new Intl.NumberFormat(lang, { maximumFractionDigits: 3 }).format(maxAgeHours);
      el.textContent = t('files.expiry', { hours: n });
      el.hidden = false;
    } else {
      el.hidden = true;
    }
  }

  function renderChips(counts, totals) {
    const nonEmpty = GROUP_ORDER.filter((g) => totals[g] > 0).length;
    $('chips').hidden = nonEmpty < 2 && kindFilter === 'all'; // chỉ một loại file thì lọc vô nghĩa
    for (const chip of $('chips').children) {
      const kind = chip.dataset.kind;
      chip.querySelector('.n').textContent = counts[kind];
      chip.setAttribute('aria-pressed', String(kind === kindFilter));
      chip.hidden = kind !== 'all' && totals[kind] === 0;
    }
  }

  function renderFiles() {
    const list = $('fileList');
    const q = norm(query.trim());
    const counts = { all: 0, image: 0, video: 0, audio: 0, doc: 0, other: 0 }; // theo kết quả tìm kiếm
    const totals = { image: 0, video: 0, audio: 0, doc: 0, other: 0 };          // toàn bộ file
    for (const f of files.values()) {
      const g = GROUP[kindOf(f.name)];
      totals[g]++;
      if (!q || norm(f.name).includes(q)) { counts.all++; counts[g]++; }
    }
    if (kindFilter !== 'all' && totals[kindFilter] === 0) kindFilter = 'all'; // nhóm đã hết file

    const shown = [...files.values()]
      .filter((f) => (!q || norm(f.name).includes(q)) && (kindFilter === 'all' || GROUP[kindOf(f.name)] === kindFilter))
      .sort(compareFiles);
    shownNames = shown.map((f) => f.name);
    // Vùng chọn luôn nằm trong số file đang hiển thị: không bao giờ xóa/tải nhầm file đang bị ẩn bởi bộ lọc.
    const visible = new Set(shownNames);
    for (const n of [...selected]) if (!visible.has(n)) selected.delete(n);

    const total = files.size;
    $('fileCount').textContent = total ? (shown.length === total ? `(${total})` : `(${shown.length} / ${total})`) : '';
    $('zipBtn').hidden = total < 2;
    $('fileBar').hidden = total === 0;
    $('searchClear').hidden = !query;
    renderChips(counts, totals);
    updateSelectionUi();
    renderExpiry();
    if (!total) { list.replaceChildren(h('li', { class: 'row empty', text: t('files.empty') })); return; }
    if (!shown.length) { list.replaceChildren(h('li', { class: 'row empty', text: t('files.noMatch') })); return; }
    list.replaceChildren(...shown.map((f, i) => fileRow(f, i, shown)));
  }

  // Tải ZIP các file đã chọn: gửi form POST vào iframe ẩn nên trình duyệt ghi thẳng xuống đĩa, không giữ cả ZIP trong RAM.
  function downloadSelected(names) {
    if (!names.length) return;
    let frame = document.getElementById('dlFrame');
    if (!frame) {
      frame = h('iframe', { id: 'dlFrame', name: 'dlFrame', title: 'download', tabindex: '-1', 'aria-hidden': 'true' });
      frame.style.display = 'none';
      document.body.append(frame);
    }
    const form = h('form', { method: 'post', action: '/api/download-selected', target: 'dlFrame' },
      ...names.map((n) => h('input', { type: 'hidden', name: 'name', value: n })));
    form.style.display = 'none';
    document.body.append(form);
    form.submit();
    form.remove();
  }

  async function deleteSelected() {
    const names = shownNames.filter((n) => selected.has(n));
    if (!names.length) return;
    const ok = await confirmDialog({
      title: t('dialog.deleteTitle'),
      message: t('select.confirmDelete', { count: names.length }),
      confirmLabel: t('file.delete'),
      opener: $('selDelete'),
    });
    if (!ok) return;
    let failed = 0;
    for (const name of names) {
      try {
        const res = await api(`/api/files/${encodeURIComponent(name)}`, { method: 'DELETE' });
        if (res.ok || res.status === 404) { files.delete(name); selected.delete(name); } else failed++;
        if (locked) return;
      } catch { failed++; }
    }
    renderFiles();
    for (const n of names) viewerRemove((it) => it.type === 'file' && it.name === n);
    if (failed) toast(t('select.failed', { count: failed }));
  }

  // Trả về true nếu đã xóa (hoặc đã không còn).
  async function deleteFile(name, opener) {
    const ok = await confirmDialog({
      title: t('dialog.deleteTitle'),
      message: t('file.confirmDelete', { name }),
      confirmLabel: t('file.delete'),
      opener,
    });
    if (!ok) return false;
    try {
      const res = await api(`/api/files/${encodeURIComponent(name)}`, { method: 'DELETE' });
      if (!res.ok && res.status !== 404) throw new Error(await errorMessage(res));
      files.delete(name);
      renderFiles();
      viewerRemove((it) => it.type === 'file' && it.name === name);
      return true;
    } catch (e) {
      if (!locked) toast(e.message || t('err.delete'));
      return false;
    }
  }

  async function deleteText(id) {
    try {
      const res = await api(`/api/text/${id}`, { method: 'DELETE' });
      if (!res.ok && res.status !== 404) throw new Error(await errorMessage(res));
      texts = texts.filter((x) => x.id !== id);
      renderTexts();
      viewerRemove((it) => it.type === 'text' && it.id === id);
      return true;
    } catch (e) {
      if (!locked) toast(e.message || t('err.delete'));
      return false;
    }
  }

  function addText(item) {
    if (texts.some((x) => x.id === item.id)) return;
    texts.unshift(item);
    texts = texts.slice(0, MAX_TEXTS);
    renderTexts();
  }

  // ═══════════════════════════ Xem trước ═══════════════════════════
  const viewerEl = $('viewer');
  const stage = $('viewerStage');
  const V = { items: [], i: 0, opener: null, token: 0 };

  function openViewer(items, index, opener) {
    if (!items.length) return;
    V.items = items;
    V.i = index;
    V.opener = opener || null;
    viewerEl.hidden = false;
    document.documentElement.classList.add('viewer-open');
    history.pushState({ ldv: 1 }, ''); // nút Back của điện thoại sẽ đóng khung xem trước
    showItem();
    viewerEl.focus({ preventScroll: true }); // focus vào khung (không phải nút X) để không hiện vòng focus thừa
  }

  function closeViewerNow() {
    if (viewerEl.hidden) return;
    viewerEl.hidden = true;
    document.documentElement.classList.remove('viewer-open');
    unmountZoom();
    stage.replaceChildren(); // dừng video/âm thanh đang phát
    V.token++;
    const o = V.opener;
    V.opener = null;
    if (o && o.isConnected) o.focus();
  }

  function requestClose() {
    if (history.state && history.state.ldv) history.back(); else closeViewerNow();
  }
  window.addEventListener('popstate', () => { if (!viewerEl.hidden) closeViewerNow(); });

  // Bỏ một mục khỏi danh sách đang xem (do xóa ở máy này hoặc máy khác).
  function viewerRemove(match) {
    if (viewerEl.hidden) return;
    const idx = V.items.findIndex(match);
    if (idx < 0) return;
    V.items.splice(idx, 1);
    if (!V.items.length) { requestClose(); return; }
    if (idx < V.i) V.i--;
    V.i = Math.min(V.i, V.items.length - 1);
    showItem();
  }

  function go(delta) {
    const next = V.i + delta;
    if (next < 0 || next >= V.items.length) return;
    V.i = next;
    showItem();
  }

  function fallbackPanel(name, kind, msgKey) {
    return h('div', { class: 'v-fallback' },
      h('span', { class: 'tile big' }, icon(KIND_ICON[kind])),
      h('p', { class: 'v-fname', text: name }),
      h('p', { class: 'v-note', text: t(msgKey) }),
      h('a', { class: 'btn primary', href: downloadUrl(name), download: name }, icon('download'), h('span', { text: t('file.download') })));
  }

  function setBar(title, metaParts, actions) {
    $('viewerTitle').textContent = title;
    $('viewerMeta').textContent = metaParts.filter(Boolean).join('  ');
    $('viewerActions').replaceChildren(...actions);
  }

  function showItem() {
    const it = V.items[V.i];
    const token = ++V.token;
    unmountZoom();
    stage.replaceChildren();
    const total = V.items.length;
    $('viewerCount').textContent = total > 1 ? t('preview.count', { current: V.i + 1, total }) : '';
    $('viewerPrev').hidden = $('viewerNext').hidden = total < 2;
    $('viewerPrev').disabled = V.i === 0;
    $('viewerNext').disabled = V.i === total - 1;
    if (it.type === 'text') renderTextItem(it); else renderFileItem(it, token);
    preloadNeighbours();
  }

  function renderTextItem(it) {
    const item = texts.find((x) => x.id === it.id);
    if (!item) { viewerRemove((x) => x === it); return; }
    const actions = [copyButton(() => item.content)];
    if (isUrlText(item.content)) {
      actions.push(h('a', { class: 'btn', href: item.content.trim(), target: '_blank', rel: 'noopener noreferrer' },
        icon('external'), h('span', { text: t('preview.openLink') })));
    }
    actions.push(h('button', {
      type: 'button', class: 'btn icon-only danger', 'aria-label': t('text.delete'), title: t('text.delete'),
      onclick: () => deleteText(item.id),
    }, icon('trash')));
    setBar(t('preview.text'), [fmtTime(item.timestamp)], actions);
    stage.append(h('div', { class: 'v-textwrap' }, h('pre', { class: 'v-text' }, linkify(item.content))));
  }

  function renderFileItem(it, token) {
    const f = files.get(it.name);
    if (!f) { viewerRemove((x) => x === it); return; }
    const kind = kindOf(f.name);
    const url = previewUrl(f.name);

    const actions = [h('a', { class: 'btn primary', href: downloadUrl(f.name), download: f.name },
      icon('download'), h('span', { text: t('file.download') }))];
    if (kind === 'pdf') {
      actions.push(h('a', { class: 'btn icon-only', href: url, target: '_blank', rel: 'noopener noreferrer',
        'aria-label': t('preview.openTab'), title: t('preview.openTab') }, icon('external')));
    }
    actions.push(h('button', {
      type: 'button', class: 'btn icon-only danger', 'aria-label': t('file.delete'), title: t('file.delete'),
      onclick: (e) => deleteFile(f.name, e.currentTarget),
    }, icon('trash')));
    setBar(f.name, [fmtSize(f.size), fmtTime(f.timestamp)], actions);

    const fail = (key) => { if (token === V.token) stage.replaceChildren(fallbackPanel(f.name, kind, key)); };
    const loading = h('p', { class: 'v-loading', text: t('preview.loading') });
    const ready = () => loading.remove();

    if (kind === 'image') {
      stage.append(loading);
      mountZoom(url, f.name, token, loading, fail);
    } else if (kind === 'video') {
      stage.append(loading);
      const v = h('video', { class: 'v-media', controls: '', playsinline: '', preload: 'metadata' });
      v.addEventListener('loadedmetadata', () => { ready(); if (!v.videoWidth) v.classList.add('audio-only'); });
      v.addEventListener('error', () => fail('preview.unsupported'));
      v.src = url;
      stage.append(v);
    } else if (kind === 'audio') {
      const a = h('audio', { controls: '', preload: 'metadata' });
      a.addEventListener('error', () => fail('preview.unsupported'));
      a.src = url;
      stage.append(h('div', { class: 'v-audio' }, h('span', { class: 'tile big' }, icon('music')), a));
    } else if (kind === 'pdf') {
      stage.append(h('iframe', { class: 'v-frame', src: url, title: f.name }));
    } else if (kind === 'text') {
      stage.append(loading);
      renderTextFile(f, url, token, ready, fail);
    } else {
      stage.append(fallbackPanel(f.name, kind, 'preview.none'));
    }
  }

  async function renderTextFile(f, url, token, ready, fail) {
    try {
      const res = await api(url, { headers: { Range: `bytes=0-${TEXT_PREVIEW_BYTES - 1}` } });
      if (!res.ok) throw new Error(String(res.status));
      const buf = new Uint8Array(await res.arrayBuffer());
      if (token !== V.token) return; // người dùng đã chuyển sang mục khác
      if (buf.subarray(0, 8000).includes(0)) { fail('preview.binary'); return; }
      ready();
      const pre = h('pre', { class: 'v-text', text: new TextDecoder('utf-8').decode(buf) });
      const wrap = h('div', { class: 'v-textwrap' }, pre);
      if (f.size > TEXT_PREVIEW_BYTES) {
        wrap.append(h('p', { class: 'v-note', text: t('preview.truncated', { size: fmtSize(TEXT_PREVIEW_BYTES) }) }));
      }
      stage.append(wrap);
    } catch {
      if (token === V.token) fail('preview.unsupported');
    }
  }

  // ── Xem ảnh: vừa khít màn hình; zoom bằng cuộn chuột / chụm hai ngón / nút / phím; kéo để di chuyển ──
  const ZOOM_MAX = 8;
  let Z = null;
  const zoomedIn = (z) => z.s > z.fit * 1.02;

  function updateZoomUi() {
    if (!Z) return;
    $('zoomLabel').textContent = `${Math.round(Z.s * 100)}%`;
    $('zoomOut').disabled = Z.s <= Z.minS * 1.001;
    $('zoomIn').disabled = Z.s >= Z.maxS * 0.999;
    Z.box.classList.toggle('can-pan', zoomedIn(Z));
  }

  function unmountZoom() {
    if (Z) { Z.ro.disconnect(); Z = null; }
    $('viewerZoom').hidden = true;
  }

  function mountZoom(url, name, token, loading, fail) {
    const box = h('div', { class: 'zoom' });
    const img = h('img', { class: 'zoom-img', alt: name, draggable: 'false', decoding: 'async' });
    box.append(img);
    // s = tỉ lệ hiện tại so với kích thước thật (1 = 100%); (tx, ty) = vị trí góc trên trái của ảnh trong khung.
    const z = { box, img, nw: 0, nh: 0, s: 1, tx: 0, ty: 0, fit: 1, minS: 0.1, maxS: ZOOM_MAX, ready: false, touchedAt: 0 };
    const cw = () => box.clientWidth;
    const ch = () => box.clientHeight;

    z.clamp = () => { // ảnh nhỏ hơn khung thì căn giữa; lớn hơn thì không cho kéo lòi khoảng trống
      const sw = z.nw * z.s, sh = z.nh * z.s;
      z.tx = sw <= cw() ? (cw() - sw) / 2 : Math.min(0, Math.max(cw() - sw, z.tx));
      z.ty = sh <= ch() ? (ch() - sh) / 2 : Math.min(0, Math.max(ch() - sh, z.ty));
    };
    z.apply = () => {
      z.clamp();
      img.style.transform = `translate(${z.tx}px, ${z.ty}px) scale(${z.s})`;
      updateZoomUi();
    };
    z.refit = () => { // "vừa khít" = thu nhỏ cho vừa khung, nhưng không phóng to ảnh nhỏ
      z.fit = Math.min(cw() / z.nw, ch() / z.nh, 1);
      z.minS = Math.min(z.fit, 1) * 0.5;
      z.maxS = Math.max(ZOOM_MAX, z.fit);
    };
    z.fitNow = () => { z.s = z.fit; z.tx = (cw() - z.nw * z.s) / 2; z.ty = (ch() - z.nh * z.s) / 2; z.apply(); };
    z.zoomAt = (ns, cx, cy) => { // giữ nguyên điểm ảnh đang nằm dưới (cx, cy)
      ns = Math.min(z.maxS, Math.max(z.minS, ns));
      if (Math.abs(ns - z.fit) / z.fit < 0.03) ns = z.fit; // gần tới "vừa khít" thì hút về cho khớp hẳn
      const k = ns / z.s;
      z.tx = cx - (cx - z.tx) * k;
      z.ty = cy - (cy - z.ty) * k;
      z.s = ns;
      z.apply();
    };
    z.zoomBy = (f) => z.zoomAt(z.s * f, cw() / 2, ch() / 2);
    z.actual = () => z.zoomAt(1, cw() / 2, ch() / 2);
    z.pan = (dx, dy) => { z.tx += dx; z.ty += dy; z.apply(); };
    z.toggleAt = (clientX, clientY) => { // bấm đúp: vừa khít <-> 100% (hoặc 3x với ảnh nhỏ)
      const r = box.getBoundingClientRect();
      if (zoomedIn(z)) z.fitNow();
      else z.zoomAt(z.fit >= 0.99 ? Math.min(z.fit * 3, ZOOM_MAX) : 1, clientX - r.left, clientY - r.top);
    };

    img.addEventListener('load', () => {
      if (token !== V.token || Z !== z) return;
      z.nw = img.naturalWidth || 800;
      z.nh = img.naturalHeight || 600;
      img.style.width = `${z.nw}px`;
      img.style.height = `${z.nh}px`;
      z.ready = true;
      z.refit();
      z.fitNow();
      img.classList.add('ready');
      loading.remove();
      $('viewerZoom').hidden = false;
      updateZoomUi();
    });
    img.addEventListener('error', () => { if (Z === z) { unmountZoom(); fail('preview.unsupported'); } });

    // Đổi kích thước cửa sổ / xoay điện thoại: đang ở "vừa khít" thì khít lại, đang zoom thì giữ nguyên.
    z.ro = new ResizeObserver(() => {
      if (!z.ready || !cw() || !ch()) return;
      const wasFit = Math.abs(z.s - z.fit) < 1e-6;
      z.refit();
      if (wasFit) z.fitNow();
      else { z.s = Math.min(z.maxS, Math.max(z.minS, z.s)); z.apply(); }
    });

    box.addEventListener('wheel', (e) => {
      if (!z.ready) return;
      e.preventDefault();
      const dy = e.deltaMode === 1 ? e.deltaY * 16 : e.deltaMode === 2 ? e.deltaY * 400 : e.deltaY;
      const r = box.getBoundingClientRect();
      z.zoomAt(z.s * Math.exp(-dy * (e.ctrlKey ? 0.01 : 0.0015)), e.clientX - r.left, e.clientY - r.top);
    }, { passive: false });
    box.addEventListener('dblclick', (e) => {
      if (!z.ready || performance.now() - z.touchedAt < 600) return; // cảm ứng đã được xử lý ở pointer events
      z.toggleAt(e.clientX, e.clientY);
    });

    // Pointer events dùng chung cho chuột, bút và cảm ứng: kéo, chụm hai ngón, vuốt chuyển ảnh, chạm đúp.
    const ptrs = new Map();
    let pinch = null, pan = null, swipe = null, pinched = false, lastTap = { t: 0, x: 0, y: 0 };

    box.addEventListener('pointerdown', (e) => {
      if (!z.ready) return;
      if (e.pointerType !== 'mouse') z.touchedAt = performance.now();
      if (e.pointerType === 'mouse' && e.button !== 0) return;
      box.setPointerCapture(e.pointerId);
      ptrs.set(e.pointerId, { x: e.clientX, y: e.clientY });
      if (ptrs.size === 1) {
        pinched = false;
        pan = { x: e.clientX, y: e.clientY, tx: z.tx, ty: z.ty };
        swipe = { x: e.clientX, y: e.clientY, type: e.pointerType };
        if (zoomedIn(z) && e.pointerType === 'mouse') box.classList.add('panning');
      } else if (ptrs.size === 2) {
        const [a, b] = [...ptrs.values()];
        const r = box.getBoundingClientRect();
        const mx = (a.x + b.x) / 2 - r.left, my = (a.y + b.y) / 2 - r.top;
        pinch = { d: Math.hypot(a.x - b.x, a.y - b.y) || 1, s: z.s, ix: (mx - z.tx) / z.s, iy: (my - z.ty) / z.s };
        pinched = true; pan = null; swipe = null;
      }
    });
    box.addEventListener('pointermove', (e) => {
      const p = ptrs.get(e.pointerId);
      if (!p) return;
      p.x = e.clientX; p.y = e.clientY;
      if (ptrs.size === 2 && pinch) {
        const [a, b] = [...ptrs.values()];
        const r = box.getBoundingClientRect();
        const d = Math.hypot(a.x - b.x, a.y - b.y) || 1;
        const ns = Math.min(z.maxS, Math.max(z.minS * 0.8, (pinch.s * d) / pinch.d));
        z.s = ns; // điểm ảnh ban đầu giữa hai ngón bám theo điểm giữa hiện tại
        z.tx = (a.x + b.x) / 2 - r.left - pinch.ix * ns;
        z.ty = (a.y + b.y) / 2 - r.top - pinch.iy * ns;
        z.apply();
      } else if (ptrs.size === 1 && pan && zoomedIn(z)) {
        z.tx = pan.tx + (e.clientX - pan.x);
        z.ty = pan.ty + (e.clientY - pan.y);
        z.apply();
      }
    });
    const endPointer = (e) => {
      if (!ptrs.has(e.pointerId)) return;
      ptrs.delete(e.pointerId);
      box.classList.remove('panning');
      if (pinch && ptrs.size < 2) { pinch = null; if (z.s < z.fit) z.fitNow(); }
      if (ptrs.size === 1) { // nhả một ngón sau khi chụm: ngón còn lại tiếp tục kéo
        const [rest] = [...ptrs.values()];
        pan = { x: rest.x, y: rest.y, tx: z.tx, ty: z.ty };
        swipe = null;
        return;
      }
      if (ptrs.size > 0) return;
      const start = swipe;
      swipe = null; pan = null;
      if (!start || pinched || e.type !== 'pointerup') return;
      const dx = e.clientX - start.x, dy = e.clientY - start.y;
      if (!zoomedIn(z) && start.type !== 'mouse' && Math.abs(dx) > 60 && Math.abs(dy) < 50) { go(dx < 0 ? 1 : -1); return; }
      if (Math.hypot(dx, dy) < 10 && start.type !== 'mouse') {
        const now = performance.now();
        if (now - lastTap.t < 320 && Math.hypot(e.clientX - lastTap.x, e.clientY - lastTap.y) < 30) { lastTap.t = 0; z.toggleAt(e.clientX, e.clientY); }
        else lastTap = { t: now, x: e.clientX, y: e.clientY };
      }
    };
    box.addEventListener('pointerup', endPointer);
    box.addEventListener('pointercancel', endPointer);

    stage.append(box);
    Z = z;
    z.ro.observe(box);
    img.src = url;
  }

  $('zoomIn').addEventListener('click', () => { if (Z) Z.zoomBy(1.25); });
  $('zoomOut').addEventListener('click', () => { if (Z) Z.zoomBy(1 / 1.25); });
  $('zoomFit').addEventListener('click', () => { if (Z) Z.fitNow(); });
  $('zoomLabel').addEventListener('click', () => { if (Z) Z.actual(); });

  // Tải trước ảnh kề bên để lật qua lại mượt (rất hữu ích khi xem cả chục ảnh).
  function preloadNeighbours() {
    for (const d of [-1, 1]) {
      const n = V.items[V.i + d];
      if (n && n.type === 'file' && kindOf(n.name) === 'image') new Image().src = previewUrl(n.name);
    }
  }

  function trapTab(e) {
    const focusable = [...viewerEl.querySelectorAll('button, a[href], video[controls], audio[controls]')]
      .filter((el) => !el.disabled && !el.hidden && el.getClientRects().length);
    if (!focusable.length) return;
    const first = focusable[0], last = focusable[focusable.length - 1];
    const a = document.activeElement;
    if (!viewerEl.contains(a) || (a === viewerEl && e.shiftKey)) { e.preventDefault(); (e.shiftKey ? last : first).focus(); }
    else if (e.shiftKey && a === first) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  }

  document.addEventListener('keydown', (e) => {
    if (viewerEl.hidden || !dlg.el.hidden) return;
    const typing = /^(VIDEO|AUDIO|INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName);
    const live = Z && Z.ready;
    const zoomed = live && zoomedIn(Z);
    if (e.key === 'Escape') { e.preventDefault(); requestClose(); }
    else if (e.key === 'Tab') trapTab(e);
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') { // Ctrl+A khi xem văn bản: chọn đúng nội dung văn bản
      const pre = stage.querySelector('pre.v-text');
      if (pre) {
        e.preventDefault();
        const r = document.createRange();
        r.selectNodeContents(pre);
        const sel = getSelection();
        sel.removeAllRanges();
        sel.addRange(r);
      }
    } else if (typing || e.ctrlKey || e.metaKey || e.altKey) { /* để trình duyệt tự xử lý */ }
    else if (live && (e.key === '+' || e.key === '=')) { e.preventDefault(); Z.zoomBy(1.25); }
    else if (live && (e.key === '-' || e.key === '_')) { e.preventDefault(); Z.zoomBy(1 / 1.25); }
    else if (live && e.key === '0') { e.preventDefault(); Z.fitNow(); }
    else if (live && e.key === '1') { e.preventDefault(); Z.actual(); }
    else if (zoomed && e.key.startsWith('Arrow')) { // đang zoom thì mũi tên để di chuyển ảnh
      e.preventDefault();
      Z.pan(e.key === 'ArrowLeft' ? 80 : e.key === 'ArrowRight' ? -80 : 0, e.key === 'ArrowUp' ? 80 : e.key === 'ArrowDown' ? -80 : 0);
    } else if (e.key === 'ArrowLeft') go(-1);
    else if (e.key === 'ArrowRight') go(1);
  });

  $('viewerClose').addEventListener('click', requestClose);
  $('viewerPrev').addEventListener('click', () => go(-1));
  $('viewerNext').addEventListener('click', () => go(1));
  stage.addEventListener('click', (e) => { if (e.target === stage) requestClose(); }); // bấm nền để đóng

  // Vuốt ngang để chuyển mục (bỏ qua khi đang thao tác trên thanh tua video/âm thanh).
  let touch = null;
  stage.addEventListener('touchstart', (e) => {
    touch = /^(VIDEO|AUDIO)$/.test(e.target.tagName) || e.target.closest('.zoom') || e.touches.length > 1 ? null : { x: e.touches[0].clientX, y: e.touches[0].clientY };
  }, { passive: true });
  stage.addEventListener('touchend', (e) => {
    if (!touch) return;
    const dx = e.changedTouches[0].clientX - touch.x;
    const dy = e.changedTouches[0].clientY - touch.y;
    touch = null;
    if (Math.abs(dx) > 60 && Math.abs(dy) < 50) go(dx < 0 ? 1 : -1);
  }, { passive: true });

  // ═══════════════════════════ Đồng bộ thời gian thực (SSE) ═══════════════════════════
  let connState = 'retry';
  let live = null;
  let liveTimer = null;

  function setConn(state) {
    connState = state;
    $('conn').dataset.state = state;
    $('connText').textContent = t(`conn.${state}`);
    setIcon($('connIcon'), state === 'down' ? 'wifi-off' : 'wifi');
  }

  async function loadInit() {
    try {
      const res = await api('/api/init', { cache: 'no-store' });
      if (!res.ok) throw new Error(await errorMessage(res));
      const data = await res.json();
      files.clear();
      for (const f of data.files) files.set(f.name, f);
      texts = data.texts;
      maxAgeHours = data.max_age_hours || null;
      renderFiles();
      renderTexts();
      // Mục đang xem mà đã biến mất thì bỏ đi.
      for (const it of [...V.items]) {
        if (it.type === 'file' && !files.has(it.name)) viewerRemove((x) => x === it);
        else if (it.type === 'text' && !texts.some((x) => x.id === it.id)) viewerRemove((x) => x === it);
      }
      return true;
    } catch (e) {
      if (!locked) toast(e.message || t('err.load'));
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
        viewerRemove((it) => it.type === 'file' && it.name === ev.name);
        break;
      case 'TextAdded':
        addText({ id: ev.id, content: ev.content, timestamp: ev.timestamp });
        break;
      case 'TextDeleted':
        texts = texts.filter((x) => x.id !== ev.id);
        renderTexts();
        viewerRemove((it) => it.type === 'text' && it.id === ev.id);
        break;
      case 'Resync':
        loadInit();
        break;
    }
  }

  function stopLive() {
    clearTimeout(liveTimer);
    if (live) { live.close(); live = null; }
  }

  function connect() {
    stopLive();
    const es = new EventSource('/api/events');
    live = es;
    es.onopen = () => { setConn('ok'); loadInit(); }; // tải lại để bù sự kiện bị lỡ khi mất kết nối
    es.onmessage = (m) => {
      try { handleEvent(JSON.parse(m.data)); } catch { /* bỏ qua gói lỗi */ }
    };
    es.onerror = async () => {
      if (es.readyState !== EventSource.CLOSED) { setConn('retry'); return; } // trình duyệt tự thử lại
      es.close();
      if (live === es) live = null;
      if (!(await sessionOk())) { onUnauthorized(); return; }
      setConn('down');
      liveTimer = setTimeout(connect, 3000);
    };
  }

  document.addEventListener('visibilitychange', () => {
    if (document.visibilityState === 'visible' && !locked) loadInit(); // điện thoại vừa mở lại màn hình
  });

  // ═══════════════════════════ Upload ═══════════════════════════
  // Tuần tự từng file (ổn định nhất trên điện thoại), tự thử lại khi mạng chập chờn.
  const queue = [];
  let running = false;
  let batch = { total: 0, done: 0, failed: 0 };
  let batchEl = null;
  let batchTimer = null;

  function updateBatch() {
    if (batch.total < 2) return;
    clearTimeout(batchTimer);
    if (!batchEl || !batchEl.isConnected) {
      batchEl = h('li', { class: 'batch' });
      $('uploads').prepend(batchEl);
    }
    batchEl.textContent = t('upload.batch', { done: batch.done, total: batch.total });
    batchEl.classList.toggle('has-failed', batch.failed > 0);
  }

  function finishBatch() {
    if (batchEl && !batch.failed) {
      const el = batchEl;
      batchTimer = setTimeout(() => el.remove(), 3000);
    }
  }

  // QUAN TRỌNG: chụp danh sách file ngay (Array.from) vì FileList của <input> là danh sách "sống".
  function enqueue(list) {
    const items = Array.from(list);
    if (!items.length) return;
    if (!running && !queue.length) {
      batch = { total: 0, done: 0, failed: 0 };
      if (batchEl) { batchEl.remove(); batchEl = null; }
    }
    for (const f of items) { queue.push(f); batch.total++; }
    updateBatch();
    pump();
  }

  async function pump() {
    if (running) return;
    running = true;
    while (queue.length) {
      const ok = await uploadWithRetry(queue.shift());
      if (ok) batch.done++; else batch.failed++;
      updateBatch();
    }
    running = false;
    finishBatch();
    // Chỉ làm rỗng ô chọn file SAU KHI mọi file đã gửi xong. Trên iOS, file chọn từ thư viện ảnh là bản
    // sao tạm; xóa ô chọn quá sớm có thể làm các file còn chờ trong hàng đợi không đọc được nữa.
    for (const inp of [$('fileInput'), $('recFallback')]) { try { inp.value = ''; } catch { /* bỏ qua */ } }
  }

  function uploadRow(name, onRetry) {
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
      retrying(n) {
        fill.style.width = '0%';
        stat.replaceChildren(h('span', { text: t('upload.retrying', { n, max: MAX_TRIES }) }));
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
            type: 'button', class: 'btn', onclick: () => { li.remove(); onRetry(); },
          }, icon('refresh'), h('span', { text: t('upload.retry') })),
          h('button', {
            type: 'button', class: 'icon-btn', 'aria-label': t('dismiss'), title: t('dismiss'),
            onclick: () => li.remove(),
          }, icon('x')));
      },
    };
  }

  async function uploadWithRetry(file) {
    const name = file.name || `file-${Date.now()}`;
    const row = uploadRow(name, () => enqueue([file]));
    for (let attempt = 1; attempt <= MAX_TRIES; attempt++) {
      const r = await sendOnce(file, name, row);
      if (r.ok) { row.done(); return true; }
      if (!r.retry || attempt === MAX_TRIES) { row.fail(r.msg); return false; }
      row.retrying(attempt + 1);
      await sleep(attempt === 1 ? 800 : 2500);
    }
    return false;
  }

  // Một lần gửi. `retry` = có đáng thử lại không (lỗi mạng/5xx thì có, lỗi 4xx thì không).
  function sendOnce(file, name, row) {
    return new Promise((resolve) => {
      const fd = new FormData();
      fd.append('file', file, name);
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
          try {
            for (const f of JSON.parse(xhr.responseText).files) files.set(f.name, f);
            renderFiles();
          } catch { /* SSE sẽ cập nhật */ }
          resolve({ ok: true });
          return;
        }
        if (xhr.status === 401) onUnauthorized();
        let msg = t('err.generic', { status: xhr.status });
        try { msg = messageFromJson(JSON.parse(xhr.responseText), xhr.status); } catch { /* giữ mặc định */ }
        resolve({ ok: false, retry: xhr.status >= 500 || xhr.status === 408 || xhr.status === 429, msg });
      };
      xhr.onerror = () => resolve({ ok: false, retry: true, msg: t('err.network') });
      xhr.onabort = () => resolve({ ok: false, retry: false, msg: t('err.aborted') });
      try { xhr.send(fd); } catch { resolve({ ok: false, retry: true, msg: t('err.network') }); }
    });
  }

  // ═══════════════════════════ Ghi âm ═══════════════════════════
  // getUserMedia chỉ chạy trên HTTPS hoặc localhost (quy định bảo mật của trình duyệt). Trên http://IP-LAN
  // nút này mở trình ghi âm/chọn file của thiết bị thay vì ghi trong trang.
  const canRecordInPage = () => !!(window.isSecureContext && navigator.mediaDevices
    && navigator.mediaDevices.getUserMedia && window.MediaRecorder);

  const R = { stream: null, mr: null, chunks: [], t0: 0, timer: null, blob: null, cancelled: false, url: null };

  function pad(n) { return String(n).padStart(2, '0'); }

  function recordingName(ext) {
    const d = new Date();
    return `recording-${d.getFullYear()}${pad(d.getMonth() + 1)}${pad(d.getDate())}-${pad(d.getHours())}${pad(d.getMinutes())}${pad(d.getSeconds())}.${ext}`;
  }

  function pickRecorderMime() {
    return ['audio/webm;codecs=opus', 'audio/webm', 'audio/mp4', 'audio/ogg;codecs=opus']
      .find((m) => window.MediaRecorder && MediaRecorder.isTypeSupported(m)) || '';
  }

  function recReset() {
    clearInterval(R.timer);
    if (R.stream) R.stream.getTracks().forEach((tr) => tr.stop());
    if (R.url) URL.revokeObjectURL(R.url);
    Object.assign(R, { stream: null, mr: null, chunks: [], blob: null, url: null, timer: null });
    $('recorder').hidden = true;
    $('recLive').hidden = false;
    $('recDone').hidden = true;
    $('recAudio').removeAttribute('src');
    document.querySelector('.send-tools').hidden = false;
    $('recTime').textContent = '00:00';
  }

  async function startRecording() {
    if (!canRecordInPage()) { $('recFallback').click(); return; }
    let stream;
    try {
      stream = await navigator.mediaDevices.getUserMedia({ audio: true });
    } catch (e) {
      toast(e && /NotAllowed|Security|Permission/i.test(e.name) ? t('rec.denied') : t('rec.unavailable'));
      return;
    }
    const type = pickRecorderMime();
    let mr;
    try { mr = new MediaRecorder(stream, type ? { mimeType: type } : undefined); }
    catch { stream.getTracks().forEach((tr) => tr.stop()); toast(t('rec.unavailable')); return; }

    R.stream = stream; R.mr = mr; R.chunks = []; R.cancelled = false; R.t0 = Date.now();
    mr.ondataavailable = (e) => { if (e.data && e.data.size) R.chunks.push(e.data); };
    mr.onstop = () => {
      if (R.cancelled) { recReset(); return; }
      const mime = mr.mimeType || type || 'audio/webm';
      R.blob = new Blob(R.chunks, { type: mime });
      R.stream.getTracks().forEach((tr) => tr.stop());
      clearInterval(R.timer);
      R.url = URL.createObjectURL(R.blob);
      $('recAudio').src = R.url;
      $('recLive').hidden = true;
      $('recDone').hidden = false;
    };
    mr.start(1000);

    document.querySelector('.send-tools').hidden = true;
    $('recorder').hidden = false;
    $('recLive').hidden = false;
    $('recDone').hidden = true;
    const tick = () => {
      const s = Math.floor((Date.now() - R.t0) / 1000);
      $('recTime').textContent = `${pad(Math.floor(s / 60))}:${pad(s % 60)}`;
    };
    tick();
    R.timer = setInterval(tick, 250);
  }

  function recExtension(mime) {
    if (/mp4|aac/.test(mime)) return 'm4a';
    if (/ogg/.test(mime)) return 'ogg';
    return 'webm';
  }

  $('recBtn').addEventListener('click', startRecording);
  $('recStop').addEventListener('click', () => { if (R.mr && R.mr.state !== 'inactive') R.mr.stop(); });
  $('recCancel').addEventListener('click', () => {
    R.cancelled = true;
    if (R.mr && R.mr.state !== 'inactive') R.mr.stop(); else recReset();
  });
  $('recDiscard').addEventListener('click', recReset);
  $('recSend').addEventListener('click', () => {
    if (!R.blob) return;
    const file = new File([R.blob], recordingName(recExtension(R.blob.type)), { type: R.blob.type });
    recReset();
    enqueue([file]);
  });
  $('recFallback').addEventListener('change', (e) => enqueue(e.target.files));

  // ═══════════════════════════ Sự kiện giao diện ═══════════════════════════
  const drop = $('drop');
  const input = $('fileInput');

  input.addEventListener('change', () => enqueue(input.files));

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
      const res = await api('/api/text', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ content }),
      });
      if (!res.ok) throw new Error(await errorMessage(res));
      addText(await res.json());
      textInput.value = '';
    } catch (err) {
      if (!locked) toast(err.message || t('err.send'));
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

  // Thanh công cụ danh sách file
  $('searchInput').addEventListener('input', (e) => { query = e.target.value; renderFiles(); });
  $('searchInput').addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && query) { e.preventDefault(); e.target.value = ''; query = ''; renderFiles(); }
  });
  $('searchClear').addEventListener('click', () => { $('searchInput').value = ''; query = ''; renderFiles(); $('searchInput').focus(); });
  $('chips').addEventListener('click', (e) => {
    const chip = e.target.closest('.chip');
    if (!chip) return;
    kindFilter = chip.dataset.kind;
    renderFiles();
  });
  $('sortSelect').addEventListener('change', (e) => { sortKey = e.target.value; store.set('ld-sort', sortKey); renderFiles(); });
  $('selectAll').addEventListener('change', (e) => {
    if (e.target.checked) shownNames.forEach((n) => selected.add(n)); else selected.clear();
    renderFiles();
  });
  $('selClear').addEventListener('click', () => { selected.clear(); renderFiles(); });
  $('selZip').addEventListener('click', () => downloadSelected(shownNames.filter((n) => selected.has(n))));
  $('selDelete').addEventListener('click', deleteSelected);

  $('langSelect').addEventListener('change', (e) => setLang(e.target.value, true));

  $('lockForm').addEventListener('submit', async (e) => {
    e.preventDefault();
    const pin = $('pinInput').value.trim();
    if (!pin) return;
    $('lockBtn').disabled = true;
    $('lockError').textContent = '';
    try {
      // Dùng fetch thường (không qua api()) để không tự kích hoạt lại màn hình khóa.
      const res = await fetch('/api/login', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ pin }),
      });
      if (res.ok) enterApp();
      else { $('lockError').textContent = await errorMessage(res); $('pinInput').select(); }
    } catch {
      $('lockError').textContent = t('err.network');
    } finally {
      $('lockBtn').disabled = false;
    }
  });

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
    $('recNote').hidden = canRecordInPage();
    applyStatic();
    document.documentElement.classList.add('ready');

    const s = await getSession();
    if (s.auth_required && !s.authed) { locked = true; showLock(s); }
    else enterApp();
  }

  start();
})();
