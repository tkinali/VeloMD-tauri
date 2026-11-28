// Modal dialogs in the page's own look (the same in the app and in a browser).
import { t } from './i18n.js';

/**
 * Shows a dialog and resolves with the `value` of the button pressed (`null` for Esc).
 * `buttons`: `[{ label, value, primary?, danger? }]`, the primary one answers Enter.
 */
export function ask({ title, body = '', buttons }) {
  return new Promise((resolve) => {
    const back = document.createElement('div');
    back.className = 'modal-back';
    const box = document.createElement('div');
    box.className = 'modal';
    box.setAttribute('role', 'dialog');
    box.setAttribute('aria-modal', 'true');
    const h = document.createElement('h2');
    h.textContent = title;
    const p = document.createElement('p');
    p.textContent = body;
    const row = document.createElement('div');
    row.className = 'modal-buttons';
    const finish = (v) => {
      document.removeEventListener('keydown', onKey, true);
      back.remove();
      resolve(v);
    };
    let primary = null;
    for (const b of buttons) {
      const el = document.createElement('button');
      el.textContent = b.label;
      el.className = `btn${b.primary ? ' primary' : ''}${b.danger ? ' danger' : ''}`;
      el.addEventListener('click', () => finish(b.value));
      if (b.primary) primary = el;
      row.append(el);
    }
    function onKey(e) {
      if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); finish(null); }
      else if (e.key === 'Enter' && primary && document.activeElement?.tagName !== 'BUTTON') { e.preventDefault(); e.stopPropagation(); primary.click(); }
    }
    document.addEventListener('keydown', onKey, true);
    back.addEventListener('mousedown', (e) => { if (e.target === back) finish(null); });
    box.append(h);
    if (body) box.append(p);
    box.append(row);
    back.append(box);
    document.body.append(back);
    (primary ?? row.firstChild)?.focus();
  });
}

export const confirmDialog = (title, body, ok = t('OK')) =>
  ask({ title, body, buttons: [{ label: t('Cancel'), value: false }, { label: ok, value: true, primary: true }] });

export const message = (title, body) => ask({ title, body, buttons: [{ label: t('OK'), value: true, primary: true }] });
