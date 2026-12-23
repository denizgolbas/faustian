// The panels the top bar opens over the shell's areas (docs/plans/redesign: 14-komut, 15-bildirimler,
// 8-hesaplar, 6-bilgisayarlar and 19-coklu-bilgisayar, 18-eslesme, 17-ayarlar). Each file registers
// one with shell.registerPanel; their page code is media/shell/panels/<name>.js.
const PANELS = ['command', 'bell', 'accounts', 'computers', 'pair', 'settings'];

/**
 * @param {import('../window').Shell} shell
 * @param {object} deps What the extension gives (see the call in extension.js): its data and actions.
 */
function register(shell, deps) {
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
