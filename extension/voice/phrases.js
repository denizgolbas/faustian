// What voice mode says (docs: faustian-v3 plan, arastirma-ses/03-etkilesim-tasarimi.md §1): short
// Turkish sentences built from templates, no LLM. An agent finished: "[kim] bitirdi: [ne]. [sonuç].
// [ne istiyor]"; a permission card: "[kim] izin istiyor: [kısa iş]. Onaylayayım mı?". Every sentence
// has a core form, said when the owner did not understand it twice ("Cemal: npm install. Evet mi,
// hayır mı?"). Nothing that looks like a secret, code, a path, a URL or a hash is ever said: such
// words are dropped before a sentence is built (clean).
//
// A card's tier (§3): 1 ordinary, inside and undoable, may be approved by voice; 2 outward (push,
// PR, publish, network scripts); 3 destructive or a release. Tiers 2 and 3 are never approved by
// voice: the owner is told to tap on the screen or the phone. "Hayır" still works for every tier.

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
 * 'cancelled', …), `state` the chat's state after it ('failed' when its agent exited).
 * Returns null when nothing is said (the owner stopped it), else
 * { text, core, kind: 'done'|'question'|'error', question }: a 'question' waits for an answer.
 */
function done({ nickname, message, reply, stop, state }) {
  const name = nameOf(nickname);
  if (stop === 'cancelled') { return null; }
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

/** Commands and words that make a card outward-facing (2) or destructive / a release (3). */
const TIER3 = [
  /\brm\s+-\w*[rf]/, /\bgit\s+(push\s+.*(--force|-f\b)|reset\s+--hard|clean\s+-\w*f|branch\s+-D|tag\b.*\bpush)/, /\bnpm\s+(publish|unpublish)\b/, /\b(yarn|pnpm)\s+publish\b/,
  /\bgh\s+release\b/, /\bdocker\s+(rm|rmi|system\s+prune|volume\s+(rm|prune)|image\s+prune|compose\s+down\s+.*-v)/, /\bsimctl\s+(erase|delete)\b/, /\bemulator\b.*-wipe-data/,
  /\b(drop|truncate)\s+(table|database)\b/i, /\bkubectl\s+delete\b/, /\bterraform\s+(apply|destroy)\b/, /\b(release|sürüm çıkar|deploy|publish)\b/i, /\bmkfs\b|\bdd\s+if=/, /\bsudo\b/,
];
const TIER2 = [
  /\bgit\s+push\b/, /\bgh\s+pr\s+(create|merge|close|comment|review)\b/, /\bgh\s+(issue|api|repo|secret|workflow)\b/, /\bgit\s+merge\b/, /\b(curl|wget)\b[^|]*\|\s*(sh|bash|zsh|node|python)/,
  /\b(scp|rsync|ssh|ftp|sftp)\b/, /\bnpm\s+(login|adduser|token)\b/, /\b(vercel|netlify|fly|heroku|firebase)\b/, /\bmail\b|\bsendmail\b/, /\bchmod\s+-R\b|\bchown\b/,
];

/** Turkish words that make an agent's question destructive (silme, zorla) or outward (gönder, yayınla). */
const Q_TIER3 = /\b(sil|siliyim|sileyim|silelim|silinsin|silmemi|silmek|zorla|geri alınamaz|biçimlendir|sıfırla)\b|\b(yayınla|yayınlayayım|sürüm çıkar)/i;
const Q_TIER2 = /\b(gönder|göndereyim|push|pushla|merge|birleştir|paylaş)/i;

/** The tier of an agent's question at the end of its reply, by the same rules as a card. */
function questionTier(reply) {
  const s = String(reply || '').trim();
  const last = s.split(/(?<=[.!?])\s+|\n+/).filter(Boolean).pop() || '';
  const t = tierOf({ detail: last });
  if (t >= 3 || Q_TIER3.test(last)) { return 3; }
  if (t >= 2 || Q_TIER2.test(last)) { return 2; }
  return 1;
}

/** A card's tier: 1 ordinary, 2 outward-facing, 3 destructive or a release. */
function tierOf({ title, detail, toolKind }) {
  const s = `${title || ''} ${detail || ''}`;
  if (toolKind === 'delete' || TIER3.some((r) => r.test(s))) { return 3; }
  if (TIER2.some((r) => r.test(s))) { return 2; }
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
function permission({ nickname, title, detail, toolKind }) {
  const name = nameOf(nickname);
  const work = workOf({ title, detail, toolKind });
  const tier = tierOf({ title, detail, toolKind });
  if (tier >= 2) {
    const why = tier === 3 ? 'Geri alınamaz' : 'Bu dışarı gider';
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

module.exports = { questionTier, clean, unsayable, nameOf, topicOf, testsOf, questionOf, done, permission, tierOf, workOf, suffix, fixSuffix, waiting, SAY };
