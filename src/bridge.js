/* Runs before the scene. The scene is an ordinary web page: the desktop hands it ordinary pointer events. */
(() => {
  const raf = window.requestAnimationFrame.bind(window), T0 = Element.prototype.setPointerCapture;
  let paused = false, waiting = [], held = null, lx = 0, ly = 0;
  /* nothing is drawn while a window covers the whole desktop */
  window.requestAnimationFrame = f => paused ? (waiting.push(f), 0) : raf(f);
  Element.prototype.setPointerCapture = function (id) { try { T0.call(this, id); } catch (e) {} };
  /* a scene may appear late, so what the tray menu says is remembered until it does */
  let S = null; const now = {};
  const scene = (name, v) => { now[name] = v; try { S && S[name] && S[name](v); } catch (e) { console.error(e); } };
  Object.defineProperty(window, 'desktopScene', { get: () => S, set(s) { S = s; for (const k in now) scene(k, now[k]); } });
  const say = t => window.ipc && window.ipc.postMessage(t);
  const fire = (type, x, y, buttons) => {
    const at = held || document.elementFromPoint(x, y) || document.body; if (!at) return;
    const o = { bubbles: true, cancelable: true, composed: true, view: window, clientX: x, clientY: y, screenX: x, screenY: y, movementX: x - lx, movementY: y - ly, button: type === 'pointermove' ? -1 : 0, buttons, pointerId: 1, pointerType: 'mouse', isPrimary: true };
    at.dispatchEvent(new PointerEvent(type, o));
    const m = { pointerdown: 'mousedown', pointermove: 'mousemove', pointerup: 'mouseup' }[type]; o.button = 0; at.dispatchEvent(new MouseEvent(m, o)); return at;
  };
  window.__desktop = {
    down(x, y) { lx = x; ly = y; held = null; held = fire('pointerdown', x, y, 1); },
    move(x, y) { fire('pointermove', x, y, held ? 1 : 0); lx = x; ly = y; },
    up(x, y) { const at = fire('pointerup', x, y, 0); held = null; if (at) at.dispatchEvent(new MouseEvent('click', { bubbles: true, clientX: x, clientY: y })); lx = x; ly = y; },
    double(x, y) { const at = document.elementFromPoint(x, y); at && at.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, clientX: x, clientY: y })); },
    pause(b) { if (paused === b) return; paused = b; if (!b) { const l = waiting; waiting = []; l.forEach(f => raf(f)); } scene('pause', b); },
    sound(b) { scene('sound', b); },
    /* auto, left, center or right */
    place(p) { scene('place', p); },
    /* where the icons are: [[left, top, width, height], ...] in CSS pixels */
    icons(l) { scene('icons', l); },
    /* 0: the figure of the scene itself; otherwise the picture at /character, the number changes with it */
    character(n) { scene('character', n); },
  };
  /* for the scene: which round parts of the picture can be touched, in CSS pixels: desktop.region([[x, y, r], ...]) */
  window.desktop = { region(list) { say('region ' + list.map(c => c.map(v => Math.round(v)).join(',')).join(';')); } };
  addEventListener('contextmenu', e => e.preventDefault());
  addEventListener('load', () => say('ready'));
})();
