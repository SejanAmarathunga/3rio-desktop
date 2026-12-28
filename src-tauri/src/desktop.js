// 3rio desktop helper. Runs inside every 3rio page in the desktop app.
// 1) Real computer notifications (also when 3rio is hidden in the tray).
// 2) Links to other websites open in the normal browser.
(function () {
  'use strict';
  if (window.__3rioDesk) return;
  window.__3rioDesk = true;
  window.__3RIO_DESKTOP = true;
  if (location.hostname !== '3rio.app') return;
  // This script runs before the page exists, so <html> may not be there yet: wait for it (this was why 1.2.0 showed no buttons and no glass).
  const glass = /Mac/i.test(navigator.platform); // Windows: solid window, no see-through glass (D01)
  const mark = () => { const h = document.documentElement; if (!h) return false; h.classList.add('desk'); if (glass) h.classList.add('dglass'); return true; };
  if (!mark()) { const mo = new MutationObserver(() => { if (mark()) mo.disconnect(); }); mo.observe(document, { childList: true }); }
  document.addEventListener('DOMContentLoaded', () => {
    mark();
    if (location.pathname !== '/app' || new URLSearchParams(location.search).has('mini')) return;
    const glass = document.createElement('style');
    glass.id = 'light-desktop-acrylic';
    glass.textContent = `
      html.desk.dglass.light#ui#ui#ui body{background:rgba(250,248,240,.26)!important}
      html.desk.dglass.light#ui #shell :is(.hv-head,.cv-hd,.mt-hd){
        background:rgba(255,255,250,.76);border-radius:16px;padding:12px 16px;
      }
      html.desk.dglass.light#ui #shell :is(aside,.top){background:rgba(255,255,250,.70)!important}
      html.desk.dglass.light#ui #mn .hv-grid .hv-card{--rio-pane:rgba(252,252,248,.79)}
    `;
    document.head.appendChild(glass);
  });

  // ---------- own window buttons (Windows / Linux): no system title bar ----------
  // The top 12 px is a drag strip; - / square / x sit in the top-right corner. X hides 3rio to the tray.
  if (!/Mac/i.test(navigator.platform) && location.search.indexOf('mini=1') < 0) {
    const WIN = () => { try { return T().window.getCurrentWindow(); } catch (e) { return null; } };
    const build = () => {
      if (document.getElementById('dk-wc') || !document.body) return;
      const st = document.createElement('style');
      st.textContent = '#dk-drag{position:fixed;top:0;left:0;right:140px;height:12px;z-index:2147483000}' +
        '#dk-wc{position:fixed;top:0;right:0;z-index:2147483001;display:flex;height:28px;border-bottom-left-radius:12px;overflow:hidden;background:rgba(12,13,11,.78);box-shadow:0 1px 0 rgba(255,255,255,.06)}' +
        '#dk-wc button{all:unset;box-sizing:border-box;width:46px;height:28px;display:grid;place-items:center;color:#E9E8DF;cursor:default}' +
        '#dk-wc button:hover{background:rgba(255,255,255,.12)}#dk-wc button.x:hover{background:#C42B1C;color:#fff}' +
        '#dk-wc button:focus-visible{outline:2px solid #B7CF67;outline-offset:-2px}#dk-wc svg{width:11px;height:11px;fill:none;stroke:currentColor;stroke-width:1.4}';
      document.head.appendChild(st);
      const d = document.createElement('div'); d.id = 'dk-drag'; d.setAttribute('data-tauri-drag-region', '');
      const w = document.createElement('div'); w.id = 'dk-wc';
      w.innerHTML = '<button type="button" data-w="min" aria-label="Minimise"><svg viewBox="0 0 11 11"><path d="M1 5.5h9"/></svg></button>' +
        '<button type="button" data-w="max" aria-label="Maximise or restore"><svg viewBox="0 0 11 11"><rect x="1.2" y="1.2" width="8.6" height="8.6" rx="1"/></svg></button>' +
        '<button type="button" class="x" data-w="close" aria-label="Hide to tray"><svg viewBox="0 0 11 11"><path d="M1.2 1.2l8.6 8.6M9.8 1.2l-8.6 8.6"/></svg></button>';
      w.addEventListener('click', e => {
        const b = e.target.closest('button'); if (!b) return;
        const x = WIN(); if (!x) return;
        try { if (b.dataset.w === 'min') x.minimize(); else if (b.dataset.w === 'max') x.toggleMaximize(); else x.close(); } catch (er) {}
      });
      document.body.appendChild(d); document.body.appendChild(w);
    };
    if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', build); else build();
  }

  const T = () => window.__TAURI__ || {};

  // A question box or the print window holds the page on purpose. The guard of the app must know that, or it thinks 3rio is frozen.
  ['alert', 'confirm', 'prompt', 'print'].forEach(k => { const f = window[k]; if (typeof f !== 'function') return;
    const say = v => { try { T().event.emit('rio-busy', v); } catch (e) {} };
    window[k] = function () { say(true); try { return f.apply(window, arguments); } finally { say(false); } }; });
  // The pop-ups go straight to the app itself. Never use the ready-made sendNotification here: it calls "new Notification",
  // which is our own DeskNote below, which calls it again, without end. That was the freeze (found 28 Dec 2026).
  const ask = (cmd, args) => { try { return window.__TAURI_INTERNALS__.invoke('plugin:notification|' + cmd, args); } catch (e) { return Promise.reject(e); } };
  const openUrl = u => { try { T().opener.openUrl(u); } catch (e) { location.href = u; } };

  // ---------- notifications ----------
  let allowed = null;
  async function canNotify() {
    if (allowed === null) {
      try {
        allowed = await ask('is_permission_granted') === true;
        if (!allowed) allowed = (await ask('request_permission')) === 'granted';
      } catch (e) { allowed = false; }
    }
    return allowed;
  }
  async function show(title, body) {
    if (!(await canNotify())) return;
    try { await ask('notify', { options: { title: String(title || '3rio'), body: String(body || '').slice(0, 200) } }); } catch (e) {}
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
