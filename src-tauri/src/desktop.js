// 3rio desktop helper. Runs inside every 3rio page in the desktop app.
// 1) Real computer notifications (also when 3rio is hidden in the tray).
// 2) Links to other websites open in the normal browser.
(function () {
  'use strict';
  if (window.__3rioDesk) return;
  window.__3rioDesk = true;
  window.__3RIO_DESKTOP = true;
  if (location.hostname !== '3rio.app') return;
  document.documentElement.classList.add('desk');

  const T = () => window.__TAURI__ || {};
  const notifyApi = () => (T().notification || null);
  const openUrl = u => { try { T().opener.openUrl(u); } catch (e) { location.href = u; } };

  // ---------- notifications ----------
  let allowed = null;
  async function canNotify() {
    const n = notifyApi(); if (!n) return false;
    if (allowed === null) {
      try {
        allowed = await n.isPermissionGranted();
        if (!allowed) allowed = (await n.requestPermission()) === 'granted';
      } catch (e) { allowed = false; }
    }
    return allowed;
  }
  async function show(title, body) {
    if (!(await canNotify())) return;
    try { notifyApi().sendNotification({ title: String(title || '3rio'), body: String(body || '').slice(0, 200) }); } catch (e) {}
  }
  // Web code that does "new Notification(...)" shows a real one.
  function DeskNote(title, opt) { show(title, opt && opt.body); }
  DeskNote.permission = 'granted';
  DeskNote.requestPermission = async () => ((await canNotify()) ? 'granted' : 'denied');
  try { Object.defineProperty(window, 'Notification', { value: DeskNote, configurable: true, writable: true }); } catch (e) {}

  // The app's "Turn on notifications" button: no web push needed in the desktop app.
  const OBK = '3rio-ob';
  const ob = () => { try { return JSON.parse(localStorage.getItem(OBK) || '{}'); } catch (e) { return {}; } };
  const setOb = (k, v) => { const o = ob(); o[k] = v; try { localStorage.setItem(OBK, JSON.stringify(o)); } catch (e) {} };
  function patchPush() {
    const P = window.PUSH; if (!P || P.__desk) return;
    P.__desk = true;
    P.can = () => true;
    P.iosNeedsInstall = () => false;
    P.on = async () => { if (!(await canNotify())) throw new Error('denied'); setOb('push', 1); return true; };
    P.off = async () => { setOb('push', 0); };
  }
  const pt = setInterval(() => { patchPush(); if (window.PUSH && window.PUSH.__desk) clearInterval(pt); }, 500);
  setTimeout(() => clearInterval(pt), 30000);

  // Check for new alerts every 15 s. 3rio shows its own pop-up when you are looking at it,
  // so a computer notification is shown only when the window is hidden or in the background.
  const SK = '3rio-desk-seen';
  const keyOf = n => n.at + '|' + String(n.text || '').slice(0, 30);
  let seen = null;
  try { const s = JSON.parse(localStorage.getItem(SK) || 'null'); if (Array.isArray(s)) seen = new Set(s); } catch (e) {}
  const save = () => { try { localStorage.setItem(SK, JSON.stringify([...seen].slice(-400))); } catch (e) {} };
  const kind = n => {
    const t = n.text || '';
    if (/mentioned you/i.test(t)) return 'Mention';
    if (n.tc) return n.tc === 'g' ? 'Team chat' : n.tc[0] === 'u' ? 'Private message' : 'Client team chat';
    if (n.go === 'chat' || /^New (message|file)/i.test(t)) return 'New message';
    if (/payment|invoice|paid|slip/i.test(t)) return 'Payment';
    return '3rio';
  };
  const get = u => fetch(u, { credentials: 'same-origin' }).then(r => (r.ok ? r.json() : null)).catch(() => null);
  async function poll() {
    if (ob().push === 0) return;
    let all = [];
    const notes = await get('/api/notes');
    if (Array.isArray(notes)) all = all.concat(notes.filter(n => !n.read));
    if (!Array.isArray(notes) || !notes.length) {
      const cl = await get('/api/clients');
      if (Array.isArray(cl)) cl.forEach(c => (c.alerts || []).forEach(a => all.push(a)));
    }
    all = all.filter(n => n && n.at);
    if (seen === null) { seen = new Set(all.map(keyOf)); save(); return; }
    const fresh = all.filter(n => !seen.has(keyOf(n)));
    fresh.forEach(n => seen.add(keyOf(n)));
    if (fresh.length) save();
    const away = document.hidden || !document.hasFocus();
    if (!away) return;
    fresh.slice(-3).forEach(n => show(kind(n), n.text));
  }
  setTimeout(poll, 4000);
  setInterval(poll, 15000);

  // ---------- links ----------
  const outside = u => {
    try {
      const x = new URL(u, location.href);
      if (/^(mailto|tel|whatsapp|sms):$/.test(x.protocol)) return true;
      if (!/^https?:$/.test(x.protocol)) return false;
      return x.hostname !== location.hostname && x.hostname !== 'accounts.google.com';
    } catch (e) { return false; }
  };
  document.addEventListener('click', e => {
    const a = e.target.closest && e.target.closest('a[href]');
    if (!a || e.defaultPrevented) return;
    const h = a.getAttribute('href') || '';
    if (outside(a.href) || (/^mailto:|^tel:/.test(h))) { e.preventDefault(); openUrl(a.href); }
  }, true);
  const wo = window.open;
  window.open = function (u) {
    if (u && outside(String(u))) { openUrl(new URL(String(u), location.href).href); return null; }
    return wo.apply(this, arguments);
  };
})();
