// The timeline's words, taken from the editor (extension/i18n.js) so the app says what the chat
// screen says, in English and Turkish. Writes src/chat/words.json; the app's tests fail when the
// file and the editor's words part ways (run this script again then).
//   node scripts/words.js
const fs = require('fs');
const path = require('path');

const KEYS = [
  'vRead', 'vEdit', 'vDelete', 'vMove', 'vSearch', 'vExecute', 'vThink', 'vFetch', 'vOther', 'failed',
  'thought', 'plan', 'permission', 'decision', 'diffTooLong',
  'vSubagent', 'subTask', 'subResult', 'subStopped', 'subTool1', 'subTools', 'subRunning1', 'subRunning',
  'mcpLine1', 'mcpLine', 'mcpNeedsSignIn', 'mcpNoStart', 'mcpSignInTitle', 'mcpSignInText', 'mcpSignInWaiting', 'mcpSignInDone', 'mcpSignInSkipped',
  'compacting', 'compacted', 'compactFailed', 'compactCancelled',
  'ready', 'starting', 'working', 'waiting', 'waking',
  'placeholder', 'placeholderBusy', 'placeholderSteer', 'queued', 'context',
  'modeMenu', 'autoApproveItem', 'autoApproveHint', 'autoApproveTag', 'noOptions',
  'copy', 'copied', 'startAgain', 'sleepingMark', 'earlierLoading',
];

function make() {
  const file = path.join(__dirname, '..', '..', 'extension', 'i18n.js');
  delete require.cache[require.resolve(file)];
  const i18n = require(file);
  const out = {};
  for (const lang of ['en', 'tr']) {
    i18n.setLanguage(lang);
    const all = i18n.all();
    out[lang] = Object.fromEntries(KEYS.map((k) => {
      if (typeof all[k] !== 'string') { throw new Error(`extension/i18n.js has no ${lang} word for ${k}`); }
      return [k, all[k]];
    }));
  }
  return out;
}

if (require.main === module) {
  const target = path.join(__dirname, '..', 'src', 'chat', 'words.json');
  fs.writeFileSync(target, JSON.stringify(make(), null, 2) + '\n');
  console.log(`wrote ${path.relative(process.cwd(), target)}`);
}

module.exports = { make, KEYS };
