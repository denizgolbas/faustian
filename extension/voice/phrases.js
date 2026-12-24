// What voice mode says (docs: faustian-v3 plan, arastirma-ses/03-etkilesim-tasarimi.md §1): short
// Turkish sentences built from templates, no LLM. An agent finished: "[kim] bitirdi: [ne]. [sonuç].
// [ne istiyor]"; a permission card: "[kim] izin istiyor: [kısa iş]. Onaylayayım mı?". Every sentence
// has a core form, said when the owner did not understand it twice ("Cemal: npm install. Evet mi,
// hayır mı?"). Nothing that looks like a secret, code, a path, a URL or a hash is ever said: such
// words are dropped before a sentence is built (clean).
//
// A card's tier (§3) comes from an allowlist: 1 is work known to be safe (reading, searching, an
// edit inside the chat's folder that holds no secrets, a few test, build and install commands) and
// may be approved by voice; anything else is 2, and destructive work or a release is 3. Tiers 2
// and 3 are never approved by voice: the owner is told to tap on the screen or the phone. "Hayır"
// still works for every tier. An agent's closing question is said (at most 12 words, filtered as
// above) and is approvable only when it names nothing risky.

/** Words that only fill an utterance or a title. */
const POLITE = new Set(['lütfen', 'rica', 'ederim', 'please', 'abi', 'hocam']);
/** A trailing Turkish imperative in the owner's message ("giriş sayfasını yap"): kept, it reads as the task. */
const MAX_TOPIC_WORDS = 5;

/** A word that must not be said: code, a path, a URL, a hash, a key, an address or a long number. */
function unsayable(w) {
  if (!w) { return true; }
  if (/[\\/]/.test(w)) { return true; } // a path or a URL
  if (/[`$<>{}[\]()=;|&*^%#@~]/.test(w)) { return true; } // code, an address, an assignment
  if (/^(https?|ftp|ssh|git):/i.test(w) || /^www\./i.test(w)) { return true; }
  if (/^[0-9a-f]{7,}$/i.test(w) && /\d/.test(w)) { return true; } // a hash
  if (/^(sk|pk|ghp|gho|github_pat|xox[bpas]|AKIA|AIza|eyJ)[-_A-Za-z0-9]*$/.test(w) && w.length >= 12) { return true; }
  if (w.length >= 20 && /\d/.test(w) && /[A-Za-z]/.test(w)) { return true; } // a token
  if (/^\d{5,}$/.test(w)) { return true; }
  if (/^[-_.]+$/.test(w)) { return true; }
  if (/^\.\w/.test(w)) { return true; } // a hidden file (.env, .npmrc)
  if (w.length >= 16 && /[A-Z]/.test(w) && /[a-z]/.test(w) && /\d/.test(w)) { return true; } // a key in mixed case
  if (/^(password|passwd|parola|şifre|secret|token|apikey|api_key)[:=]/i.test(w)) { return true; }
  if (/^--?\w/.test(w)) { return true; } // a command's flag
  return false;
}

/** A file name said by its name only: "giris.test.ts" → "giris". */
const bare = (w) => (/^[\w-]+\.[A-Za-z]{1,5}(\.[A-Za-z]{1,5})?$/.test(w) && !/^\d/.test(w) ? w.split('.')[0] : w);

/**
 * Text made safe to say: code spans and fenced blocks out, then word by word, dropping what must
 * not be said; at most `max` words. '' when nothing sayable is left.
 */
function clean(text, max = 12) {
  let s = String(text || '').replace(/```[\s\S]*?```/g, ' ').replace(/`[^`]*`/g, ' ');
  s = s.replace(/\s+/g, ' ').trim();
  const out = [];
  for (const raw of s.split(' ')) {
    // Sentence marks around a word are kept off it while it is judged.
    const m = /^(["'“‘(]*)(.*?)([.,:;!?"'”’)]*)$/.exec(raw);
    const word = bare(m[2]);
    if (unsayable(word)) { continue; }
    out.push(word + (/[.,!?:]/.test(m[3]) ? m[3].replace(/[^.,!?:]/g, '').slice(0, 1) : ''));
    if (out.length >= max) { break; }
  }
  return out.join(' ').replace(/[,:]$/, '').trim();
}

/** An agent's nickname as said: cleaned, at most three words; "Ajan" when nothing is left. */
const nameOf = (nick) => clean(nick, 3).replace(/[.,!?:]+$/, '') || 'Ajan';

/** A sentence's end mark, added once. */
const end = (s) => (s && !/[.!?]$/.test(s) ? `${s}.` : s);
const cap = (s) => (s ? s.charAt(0).toLocaleUpperCase('tr') + s.slice(1) : s);

/** What a turn's task was, from the owner's own message (never the agent's text): a few words. */
function topicOf(message) {
  const line = String(message || '').split('\n').map((l) => l.trim()).find(Boolean) || '';
  const words = clean(line, 24).replace(/[.!?]+$/, '').split(' ').filter((w) => w && !POLITE.has(w.toLocaleLowerCase('tr').replace(/[.,!?:]/g, '')));
  return words.slice(0, MAX_TOPIC_WORDS).join(' ').replace(/[,:]$/, '').toLocaleLowerCase('tr');
}

/**
 * The tests' result as the agent reported it, read from its reply (no command is taken from it):
 * { failed: n|null } when tests failed, 'pass' when they passed, null when it said nothing of them.
 */
function testsOf(reply) {
  const s = String(reply || '').toLocaleLowerCase('tr');
  const n = /(\d+)\s*(test|tests|testler|testten)?\s*(failed|failing|fail|kırık|kırıldı|başarısız|geçmedi)/.exec(s) || /(failed|failing)[: ]+(\d+)/.exec(s);
  if (n) { const k = Number(n[1]) || Number(n[2]) || 0; if (k > 0) { return { failed: k }; } }
  if (/(tests?|testler)\s*(are\s+)?(failing|failed|kırık|kırıldı|geçmedi|başarısız)/.test(s)) { return { failed: null }; }
  if (/(all\s+)?(tests?|testler(in)?|testlerin hepsi)\s*(hepsi\s*)?(pass|passed|passing|geçti|geçiyor|başarılı|yeşil)/.test(s) || /\b\d+\s*(passed|passing)\b/.test(s) || /\d+\s*test\s*geçti/.test(s)) { return 'pass'; }
  return null;
}

/**
 * The question the agent ends its reply with, made safe and short, or null: '' when it asks but
 * the question cannot be said (code, too long), so only "bir sorusu var" is said.
 */
function questionOf(reply) {
  const s = String(reply || '').replace(/```[\s\S]*?```/g, ' ').trim();
  if (!/\?\s*$/.test(s)) { return null; }
  const sentences = s.split(/(?<=[.!?])\s+|\n+/).map((x) => x.trim()).filter(Boolean);
  const last = sentences[sentences.length - 1] || '';
  const words = last.split(/\s+/);
  const said = clean(last, 12);
  // Cut words, or more than 12: the question is not read, only announced.
  if (words.length > 12 || said.split(' ').length < Math.min(words.length, 12) - 1) { return ''; }
  return said;
}

/**
 * The sentence said when an agent finished a turn. `stop` is the turn's end ('end_turn', 'error',
 * 'cancelled', …), `state` the chat's state after it ('failed' when its agent exited), `outcome`
 * where its work stands (chatoutcome.js outcomeOf: interrupted or limit are said as such).
 * Returns null when nothing is said (the owner stopped it), else
 * { text, core, kind: 'done'|'question'|'error', question }: a 'question' waits for an answer.
 */
function done({ nickname, message, reply, stop, state, outcome }) {
  const name = nameOf(nickname);
  if (stop === 'cancelled') { return null; }
  // Never "bitirdi" for work that did not finish (chatoutcome.js): cut off half way, or on the limit.
  if (outcome && outcome.key === 'limit') {
    const at = outcome.resetsAt ? require('../chatoutcome').opensAt(outcome.resetsAt) : '';
    return { kind: 'error', text: fixSuffix(at ? `${name}'in limiti doldu, ${at}'de açılır.` : `${name}'in limiti doldu.`), core: fixSuffix(`${name}'in limiti doldu.`), question: null };
  }
  if (outcome && outcome.key === 'interrupted') { return { kind: 'error', text: `${name} yarım kaldı.`, core: `${name} yarım kaldı.`, question: null }; }
  if (state === 'failed' || stop === 'error' || stop === 'refusal') {
    const text = state === 'failed' ? `${name}'in oturumu düştü.` : `${name} hata ile durdu.`;
    return { kind: 'error', text: fixSuffix(text), core: fixSuffix(`${name}: hata.`), question: null };
  }
  const topic = topicOf(message);
  const tests = testsOf(reply);
  const q = questionOf(reply);
  const parts = [topic ? `${name} bitirdi: ${topic}.` : `${name} bitirdi.`];
  if (tests === 'pass') { parts.push('Testler geçti.'); }
  else if (tests && tests.failed) { parts.push(`${tests.failed} test kırık.`); }
  else if (tests) { parts.push('Testler kırık.'); }
  if (q === null) {
    return { kind: 'done', text: parts.join(' '), core: tests && tests !== 'pass' ? `${name}: test kırık.` : `${name} bitirdi.`, question: null };
  }
  parts.push(q ? `Bir sorusu var: ${end(cap(q))}` : 'Bir sorusu var, ekrana bak.');
  // "Evet" to a question about something destructive or outward is never given by voice alone.
  const tier = questionTier(reply);
  return { kind: 'question', text: parts.join(' '), core: `${name} soruyor. Evet mi, hayır mı?`, question: q, tier };
}

/**
 * Voice may approve only work known to be safe (an allowlist, §3): reading and searching, editing
 * a file inside the chat's folder that holds no secrets, and a short list of commands that only
 * test, build, install or look. Everything else is tier 2 or 3: "hayır" by voice, "evet" by a tap.
 */
const SAFE_KINDS = new Set(['read', 'search', 'think']);
const SAFE_COMMANDS = [
  /^(npm|pnpm|yarn|bun) (test|t|install|i|ci)$/,
  /^(npm|pnpm|yarn|bun) run (test|lint|build|typecheck|check|format)(:[\w-]+)?$/,
  /^npx (tsc --noEmit|jest|vitest run)$/,
  /^git (status|diff|log|show)( (-{1,2}[a-z][\w-]*|[\w.~^/-]+))*$/,
  /^(ls|pwd)( -[a-zA-Z]+)?( [\w./-]+)?$/,
];
/** Files whose change voice never approves: secrets, keys, the repository's own data. */
const SENSITIVE = /(^|[\\/])(\.env[^\\/]*|\.git|\.ssh|\.aws|\.gnupg|\.npmrc|\.netrc|\.pypirc|id_[a-z0-9]+|[^\\/]*\.(pem|key|p12|pfx|keystore)|credentials[^\\/]*|secrets?[^\\/]*)([\\/]|$)/i;
/** Destructive work, only to say "Geri alınamaz" rather than "Bu dışarı gider". */
const TIER3 = [
  /\brm\b/, /\brmdir\b/, /\bunlink\b/, /\bfind\b.*\s-delete\b/, /\bgit\s+(push\b.*(--force|-f\b)|reset\b|clean\b|branch\s+-D|checkout\s+--|restore\b|stash\s+(drop|clear)|rebase\b)/,
  /\b(npm|yarn|pnpm)\s+(publish|unpublish)\b/, /\bgh\s+release\b/, /\bdocker\s+(rm|rmi|system|volume|image|compose\s+down)/, /\bsimctl\s+(erase|delete)\b/, /-wipe-data/,
  /\b(drop|truncate)\s+(table|database)\b/i, /\bkubectl\s+delete\b/, /\bterraform\s+(apply|destroy)\b/, /\b(release|deploy|publish)\b/i, /\bmkfs\b|\bdd\s+if=/, /\bsudo\b/, /-X\s*DELETE\b/i, /\bkill(all)?\b/,
];

/** True for a file path inside `cwd` (relative paths are taken from it) that is not sensitive. */
function insideFolder(file, cwd) {
  const f = String(file || '').trim();
  if (!f || !cwd || SENSITIVE.test(f)) { return false; }
  const path = require('path');
  const full = path.resolve(cwd, f);
  const rel = path.relative(path.resolve(cwd), full);
  return !!rel && !rel.startsWith('..') && !path.isAbsolute(rel) && !SENSITIVE.test(rel);
}

/** A command that only tests, builds, installs or looks: one command, no chaining, no redirection. */
function safeCommand(cmd) {
  const c = String(cmd || '').trim().replace(/\s+/g, ' ');
  if (!c || /[;&|<>`$(){}\n\\]/.test(c)) { return false; }
  return SAFE_COMMANDS.some((r) => r.test(c));
}

/** A card's tier: 1 voice may approve, 2 outward or unknown, 3 destructive or a release. */
function tierOf({ title, detail, toolKind, cwd }) {
  const s = `${title || ''} ${detail || ''}`;
  if (toolKind === 'delete' || TIER3.some((r) => r.test(s))) { return 3; }
  if (SAFE_KINDS.has(toolKind)) { return 1; }
  if ((toolKind === 'edit' || toolKind === 'move') && insideFolder(detail, cwd)) { return 1; }
  if (toolKind === 'execute' && safeCommand(detail || title)) { return 1; }
  return 2;
}

/**
 * Stems of verbs that destroy, undo or send something, Turkish and English, matched at a word's
 * start so every suffix counts ("silip", "silinecek", "kaldırayım", "deleting").
 */
const Q_RISKY = /(^|[^\p{L}])(sil|kaldır|geri al|temizle|sıfırla|zorla|ez|üzerine yaz|boşalt|biçimlendir|yayınla|yayımla|gönder|birleştir|paylaş|sürüm|dağıt|yükle|iptal|delete|remov|drop|reset|wipe|eras|purg|prun|destroy|truncat|overwrit|forc|push|publish|merge|deploy|releas|upload|send|revert|rebase|uninstall|kill|rm|sudo)/iu;

/**
 * The tier of an agent's question at the end of its reply. When in doubt it is not approvable: a
 * risky verb, a command or path in it, or a question too long to say.
 */
function questionTier(reply) {
  const s = String(reply || '').replace(/```[\s\S]*?```/g, ' ').trim();
  const last = s.split(/(?<=[.!?])\s+|\n+/).filter(Boolean).pop() || '';
  if (TIER3.some((r) => r.test(last))) { return 3; }
  if (Q_RISKY.test(last)) { return 3; }
  const q = questionOf(reply);
  if (!q) { return 2; }
  const words = last.split(/\s+/).filter(Boolean).length;
  if (q.split(' ').length < words) { return 2; } // something in it could not be said: code, a path
  return 1;
}

/** The short name of a card's work: a command's first two words, a file's name, or its kind. */
function workOf({ title, detail, toolKind }) {
  const cmd = String(detail || title || '').replace(/`/g, '').trim();
  const KIND = { edit: 'dosya düzenlemek', delete: 'dosya silmek', move: 'dosya taşımak', read: 'dosya okumak', fetch: 'internete erişmek', search: 'arama yapmak', think: 'düşünmek' };
  if (toolKind === 'execute' || (!KIND[toolKind] && cmd)) {
    const words = clean(cmd.split(/&&|\|\||;|\|/)[0], 6).replace(/[.,!?:]+$/, '').split(' ').filter(Boolean);
    return words.slice(0, 2).join(' ') || 'bir komut';
  }
  return KIND[toolKind] || 'bir iş';
}

/**
 * The question said for a permission card: { text, core, tier }. Tiers 2 and 3 say that voice does
 * not approve them.
 */
function permission({ nickname, title, detail, toolKind, cwd }) {
  const name = nameOf(nickname);
  const work = workOf({ title, detail, toolKind });
  const tier = tierOf({ title, detail, toolKind, cwd });
  if (tier >= 2) {
    const why = tier === 3 ? 'Geri alınamaz' : 'Sesle onaylanmaz';
    return { tier, text: `${name} izin istiyor: ${work}. ${why}; onay için ekrana ya da telefona dokun.`, core: `${name}: ${work}. Ekrandan onayla.` };
  }
  return { tier, text: `${name} izin istiyor: ${work}. Onaylayayım mı?`, core: `${name}: ${work}. Evet mi, hayır mı?` };
}

/**
 * The Turkish possessive and dative after a name, by the last vowel (vowel harmony, with a buffer
 * consonant after a vowel): "Hasan'ın", "Ece'nin", "Bob'un"; written into templates as "'in".
 */
function suffix(name, kind) {
  const n = String(name).toLocaleLowerCase('tr');
  const vowels = n.match(/[aeıioöuü]/g) || ['e'];
  const v = vowels[vowels.length - 1];
  const endsVowel = /[aeıioöuü]$/.test(n);
  if (kind === 'gen') { const h = { a: 'ı', ı: 'ı', o: 'u', u: 'u', e: 'i', i: 'i', ö: 'ü', ü: 'ü' }[v]; return `${endsVowel ? 'n' : ''}${h}n`; }
  const d = /[aıou]/.test(v) ? 'a' : 'e';
  return `${endsVowel ? 'y' : ''}${d}`;
}
/** "Hasan'in" in a template becomes "Hasan'ın". */
const fixSuffix = (s) => s.replace(/([\p{L}]+)'in\b/gu, (m, w) => `${w}'${suffix(w, 'gen')}`);

/** The fixed sentences of the conversation. */
const SAY = {
  allowed: 'Verdim.',
  rejected: 'Reddettim.',
  replied: 'Söyledim.',
  later: 'Tamam, sonra sorarım.',
  laterAll: 'Tamam, hepsini sonraya bıraktım.',
  whichOrYes: 'Evet mi, hayır mı?',
  parked: 'Anlayamadım. Ekrana ve telefona bıraktım; bir şey yapmadım.',
  toScreen: 'Ekrana ve telefona bıraktım. Bir şey yapmadım.',
  noneWaiting: 'Bekleyen soru yok.',
  answeredElsewhere: 'Bu zaten cevaplandı.',
  noQuestion: 'Şu an bir soru sormadım. Şimdi müsaitim dersen bekleyenleri sorarım.',
  tapNeeded: 'Bunu sesle onaylayamam; ekrandan ya da telefondan dokunarak onayla.',
  notUnderstood: 'Anlamadım.',
  failed: 'Olmadı; ekrandan bak.',
  nothingToRepeat: 'Tekrar edecek bir şey yok.',
  noMic: 'Seni duyamıyorum; mikrofon ya da konuşma tanıma izni yok. Soruları ekranda ve telefonda bırakıyorum.',
  on: 'Sesli mod açık. Ajanlar bitirince ya da izin isteyince söylerim.',
  sample: 'Hasan bitirdi: giriş sayfası. Testler geçti. Cemal izin istiyor: npm install. Onaylayayım mı?',
};

/** "Şimdi müsaitim": one line on what waits, oldest first, with at most three names. */
function waiting(entries) {
  if (!entries.length) { return SAY.noneWaiting; }
  const names = [...new Set(entries.map((e) => e.name))];
  const shown = names.slice(0, 3).join(', ') + (names.length > 3 ? ` ve ${names.length - 3} kişi daha` : '');
  return `${entries.length} soru bekliyor: ${shown}. Sırayla soruyorum.`;
}

module.exports = { safeCommand, insideFolder, questionTier, clean, unsayable, nameOf, topicOf, testsOf, questionOf, done, permission, tierOf, workOf, suffix, fixSuffix, waiting, SAY };
