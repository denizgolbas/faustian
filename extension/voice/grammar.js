// The fixed vocabulary of voice mode (03-etkilesim-tasarimi.md §1.4, §2.4): what the owner may
// answer, matched against a small word list, never by an LLM. Speech recognition on this Mac is
// weak on near words ("tekrar sor" heard as "tekrar zor"), so phrases match loosely (edit distance
// on Turkish letters folded to ASCII); but an answer that acts (evet, hayır) needs a clear match,
// a confident recognizer and no contradiction. Anything else is `unclear`, and unclear never acts.
//
// match(text, confidence) → { intent, score, heard, why }
//   intent: yes | no | later | repeat | slower | shorter | available | stop | silence | unclear

/** Intents and the phrases that say them. */
const PHRASES = {
  yes: ['evet', 'onayla', 'onaylıyorum', 'onayladım', 'izin ver', 'ver', 'ver gitsin', 'olur', 'evet onayla', 'evet izin ver', 'tamam ver', 'tamam onayla', 'kabul', 'kabul ediyorum', 'yap', 'evet yap'],
  no: ['hayır', 'reddet', 'olmaz', 'istemiyorum', 'yok', 'verme', 'izin verme', 'hayır reddet', 'reddediyorum', 'yapma', 'hayır yapma'],
  later: ['sonra', 'sonra sor', 'daha sonra', 'sonraya bırak', 'sonra bak', 'şimdi değil', 'bekle', 'beklesin', 'sonra söyle', 'daha sonra sor'],
  repeat: ['tekrar', 'tekrarla', 'tekrar et', 'tekrar söyle', 'tekrar sor', 'bir daha', 'bir daha söyle', 'bir daha sor', 'anlamadım', 'duyamadım', 'duymadım', 'ne dedin', 'efendim', 'pardon', 'son soruyu tekrar sor', 'tekrar söyler misin', 'bir daha söyler misin', 'tekrar eder misin', 'ne'],
  slower: ['yavaş', 'yavaş söyle', 'daha yavaş', 'yavaşça'],
  shorter: ['kısaca', 'kısa söyle', 'özetle', 'kısaca söyle'],
  available: ['şimdi müsaitim', 'müsaitim', 'döndüm', 'hazırım', 'neler bekliyor', 'ne bekliyor', 'şimdi sor', 'sor bakalım', 'bekleyenleri sor'],
  stop: ['sus', 'dur', 'sessiz', 'sessiz ol', 'kes', 'yeter'],
};
/**
 * Words that change or take back an answer ("evet değil", "evet ama", "evet şimdi değil"): with an
 * acting answer they make it unclear.
 */
const NEGATORS = new Set(['değil', 'degil', 'ama', 'fakat', 'ancak', 'lakin', 'sonra', 'şimdi', 'simdi', 'bekle', 'belki', 'dur', 'yoksa', 'galiba', 'sanırım', 'emin', 'değilim']);
/** Intents that act on a card or a chat: they need the strict thresholds. */
const ACTING = new Set(['yes', 'no']);
/** Words that only fill an utterance; "tamam" alone is one too (said all the time, §2.3). */
const FILLERS = new Set(['ıı', 'ıı', 'ee', 'eee', 'hmm', 'hım', 'şey', 'yani', 'lütfen', 'abi', 'ya', 'tamam', 'peki', 'hadi', 'faustian', 'aa', 'ah', 'öf', 'of', 'eh']);

/**
 * Thresholds. The recognizer's confidence (0–1, Apple's per-word average) and the phrase match
 * (1 exact, less for near words) both have to clear them; acting answers need more.
 */
const LIMITS = {
  act: { confidence: 0.6, score: 0.85 },
  other: { confidence: 0.35, score: 0.75 },
  /** An acting answer must win over any other intent by this much. */
  margin: 0.15,
};

const lower = (s) => String(s || '').toLocaleLowerCase('tr');
/** Turkish letters folded to ASCII, for the loose comparison only. */
const fold = (s) => s.replace(/ı/g, 'i').replace(/ş/g, 's').replace(/ğ/g, 'g').replace(/ü/g, 'u').replace(/ö/g, 'o').replace(/ç/g, 'c').replace(/â/g, 'a').replace(/î/g, 'i').replace(/û/g, 'u');

/** Lower case, no marks, single spaces; a trailing question mark is kept apart as `asks`. */
function normalize(text) {
  const raw = lower(text).trim();
  const asks = /\?\s*$/.test(raw);
  const words = raw.replace(/['’]/g, '').replace(/[^\p{L}\p{N}\s]/gu, ' ').split(/\s+/).filter(Boolean);
  return { words, asks };
}

function distance(a, b) {
  if (a === b) { return 0; }
  const m = a.length;
  const n = b.length;
  let prev = Array.from({ length: n + 1 }, (_, j) => j);
  for (let i = 1; i <= m; i++) {
    const cur = [i];
    for (let j = 1; j <= n; j++) { cur[j] = Math.min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1)); }
    prev = cur;
  }
  return prev[n];
}
/** 1 for the same folded text, less as they differ; short words must match exactly. */
function similar(a, b) {
  const x = fold(a);
  const y = fold(b);
  if (x === y) { return 1; }
  const len = Math.max(x.length, y.length);
  if (len <= 3) { return 0; }
  return Math.max(0, 1 - distance(x, y) / len);
}

/** The best phrase match per intent for a list of words: { intent: score }. */
function scores(words) {
  const said = words.join(' ');
  const out = {};
  for (const [intent, list] of Object.entries(PHRASES)) {
    let best = 0;
    for (const p of list) { best = Math.max(best, similar(said, p)); }
    out[intent] = best;
  }
  return out;
}

/** The intents each word says on its own (exact or very near), for contradictions ("evet… yok, hayır"). */
function wordIntents(words) {
  const found = new Set();
  for (const w of words) {
    for (const [intent, list] of Object.entries(PHRASES)) {
      if (list.some((p) => !p.includes(' ') && similar(w, p) >= 0.85)) { found.add(intent); }
    }
  }
  return found;
}

/**
 * What an utterance means. `confidence` is the recognizer's (0–1); a missing one counts as 0, so
 * nothing acts on it.
 */
function match(text, confidence) {
  const conf = typeof confidence === 'number' && Number.isFinite(confidence) ? confidence : 0;
  const { words: all, asks } = normalize(text);
  const heard = all.join(' ');
  if (!all.length) { return { intent: 'silence', score: 0, heard, why: 'nothing heard' }; }
  const words = all.filter((w) => !FILLERS.has(w));
  if (!words.length) { return { intent: 'unclear', score: 0, heard, why: 'only filler words' }; }
  // A question back ("olur mu?", "evet mi?") is not an answer.
  if (asks || ['mi', 'mı', 'mu', 'mü'].includes(words[words.length - 1])) { return { intent: 'unclear', score: 0, heard, why: 'a question, not an answer' }; }
  const s = scores(words);
  const ranked = Object.entries(s).sort((a, b) => b[1] - a[1]);
  let [intent, score] = ranked[0];
  const second = ranked[1][1];
  // Both yes and no in one utterance: unclear, whatever scores highest.
  const said = wordIntents(words);
  if (said.has('yes') && said.has('no')) { return { intent: 'unclear', score, heard, why: 'both yes and no' }; }
  // A longer utterance whose words name one intent ("tekrar söyler misin" is near no phrase as a
  // whole). An acting one needs every word known: "sorun yok" is not a "no".
  if (score < LIMITS.other.score && said.size === 1 && words.length <= 4) {
    const only = [...said][0];
    const known = words.filter((w) => Object.values(PHRASES).some((list) => list.some((p) => p.split(' ').some((q) => similar(w, q) >= 0.85)))).length;
    if (ACTING.has(only) ? known === words.length : known / words.length >= 0.5) { intent = only; score = LIMITS.other.score + 0.05 + (ACTING.has(only) ? 0.05 : 0); }
  }
  // An acting answer is that answer alone: every other word is a filler or says the same, and
  // nothing takes it back.
  if (ACTING.has(intent)) {
    if (words.some((w) => NEGATORS.has(w))) { return { intent: 'unclear', score, heard, why: 'taken back or put off' }; }
    const same = (w) => PHRASES[intent].some((p) => p.split(' ').some((q) => similar(w, q) >= 0.85));
    if (!words.every(same)) { return { intent: 'unclear', score, heard, why: 'more than the answer' }; }
  }
  const lim = ACTING.has(intent) ? LIMITS.act : LIMITS.other;
  if (score < lim.score) { return { intent: 'unclear', score, heard, why: 'no phrase matches well' }; }
  if (conf < lim.confidence) { return { intent: 'unclear', score, heard, why: `low confidence ${conf.toFixed(2)}` }; }
  if (ACTING.has(intent) && score - second < LIMITS.margin && ranked[1][0] !== intent) { return { intent: 'unclear', score, heard, why: 'too close to another answer' }; }
  return { intent, score, heard, why: '' };
}

/** The phrases as one list, given to the recognizer as hints (contextual strings). */
const hints = () => [...new Set(Object.values(PHRASES).flat())];

module.exports = { NEGATORS, match, normalize, similar, hints, PHRASES, LIMITS, ACTING, FILLERS };
