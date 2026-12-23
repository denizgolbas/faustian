// The panels the top bar opens over the shell's areas (docs/plans/redesign: 14-komut, 15-bildirimler,
// 8-hesaplar, 6-bilgisayarlar and 19-coklu-bilgisayar, 18-eslesme, 17-ayarlar). Each file registers
// one with shell.registerPanel; their page code is media/shell/panels/<name>.js.
const PANELS = ['command', 'bell', 'accounts', 'computers', 'pair', 'settings'];

/**
 * @param {import('../window').Shell} shell
 * @param {object} deps What the extension gives (see the call in extension.js): its data and actions.
 */
function register(shell, deps) {
  // Usage is read by the Accounts side bar only while it is shown, and the shell hides the side bar:
  // the shell reads it itself (at start, every five minutes and when a panel that shows it opens).
  // The readings keep their own limits (usage.js), so asking often costs nothing.
  const usage = async (force) => {
    try { if (deps.accountAction && deps.accountAction.refresh) { await deps.accountAction.refresh(force); } } catch { /* the next time */ }
    shell.refresh();
  };
  deps.readUsage = usage;
  if (shell.enabled && shell.enabled()) { const first = setTimeout(() => usage(false), 3000); if (first.unref) { first.unref(); } }
  const usageTimer = setInterval(() => { if (shell.panel) { usage(false); } }, 5 * 60000);
  if (usageTimer.unref) { usageTimer.unref(); }
  if (deps.context && deps.context.subscriptions) { deps.context.subscriptions.push({ dispose: () => clearInterval(usageTimer) }); }
  // Toasts go to the bell while a drawn area is shown (shell/notices.js): Faustian's own messages
  // from here, the editor's from the frame through the page.
  const vscode = require('vscode');
  const { Notices, routeToBell, toastOf, wrapMessages } = require('../notices');
  const notices = new Notices(() => shell.refresh());
  deps.notices = notices;
  const unwrap = wrapMessages(vscode.window, notices, () => routeToBell({ open: !!shell.panel, area: shell.area, drawn: shell.drawn() }));
  if (!unwrap) { deps.log('shell notices: messages stay toasts'); } else if (deps.context && deps.context.subscriptions) { deps.context.subscriptions.push({ dispose: unwrap }); }
  const inDrawnArea = () => routeToBell({ open: !!shell.panel, area: shell.area, drawn: shell.drawn() });
  // An update's progress (updateprogress.js) has its own row in the bell, kept up to date: the
  // editor's progress notification, which the frame passes on once with its first text, is left out.
  const update = require('../../updateprogress');
  shell.onToast = (m) => {
    const toast = toastOf(m);
    if (toast && !update.isProgressText(toast.text) && inDrawnArea()) { notices.add(toast); }
  };
  // "Kur ve yeniden başlat" pressed again while it downloads: in a drawn area the bell shows where it stands.
  const focuser = update.addFocuser(async () => { if (!inDrawnArea()) { return false; } await shell.openLayer('bell'); return true; });
  // Drawn again as it goes: a new phase at once (the bell's count), the figures at most once a second
  // while the bell or Ayarlar is open.
  let drawnAt = 0;
  const watch = update.onChange((st, before) => {
    const now = Date.now();
    if (st.phase !== before || ((shell.layer === 'bell' || shell.layer === 'settings') && now - drawnAt >= 1000)) { drawnAt = now; shell.refresh(); }
  });
  if (deps.context && deps.context.subscriptions) { deps.context.subscriptions.push(focuser, watch); }
  for (const name of PANELS) {
    try { require(`./${name}`).register(shell, deps); } catch (err) { deps.log('shell panel not registered', { panel: name, error: String(err && err.message || err) }); }
  }
  // What a page shows changes on its own (usage, computers, notifications): drawn again now and
  // then while one is open. The command bar keeps what is typed and is left alone.
  const timer = setInterval(() => { if (shell.layer && shell.layer !== 'command') { shell.refresh(); } }, 5000);
  if (timer.unref) { timer.unref(); }
  if (deps.context && deps.context.subscriptions) { deps.context.subscriptions.push({ dispose: () => clearInterval(timer) }); }
}

module.exports = { register, PANELS };
