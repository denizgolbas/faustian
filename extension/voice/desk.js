// The conversation of voice mode (03-etkilesim-tasarimi.md §1.4–1.5, §4.3): what is said in which
// order, the questions that wait for the owner, and what an answer does. No editor here: speech,
// listening and the actions come in as functions, so the rules can be tested alone.
//
// - Questions (a permission card, an agent that finished with a question) wait in a queue that
//   loses nothing: an entry leaves it only when it was answered here, or answered or gone elsewhere
//   (`isOpen` says no). The oldest is asked first.
// - Finished turns and errors are said once, in the next gap, after the questions; nothing else
//   (progress, streamed text, notices) is said at all.
// - "tekrar" / "anlamadım" / "bir daha söyle": the last sentence again, slower; again: its core
//   form, shorter; a third time: it is left to the screen and the phone, nothing done.
// - "sonra sor" puts the question aside; "şimdi müsaitim" asks what waits, in order.
// - An answer that is unclear, low-confidence or silence never acts: "Evet mi, hayır mı?" once,
//   then the question is put aside, still waiting.
// - Voice approves only tier-1 cards and questions; "hayır" works for every one.
// - A question cut short while it is said (barge-in, a failed voice) is put aside half heard; an
//   answer counts only for a question heard to the end.
const grammar = require('./grammar');
const { SAY, waiting } = require('./phrases');

/** Speech rates, relative to the voice's own: a repeat is 15% slower. */
const SLOW = 0.85;

class Desk {
  /**
   * @param {{
   *   speak: (text: string, opts: {rate: number}) => Promise<{completed: boolean}>,
   *   stopSpeaking?: () => void,
   *   listen?: () => void,
   *   decide: (entry: object, answer: 'allow'|'reject') => Promise<{ok: boolean, error?: string}>,
   *   reply?: (entry: object, text: string) => Promise<{ok: boolean, error?: string}>,
   *   isOpen: (entry: object) => boolean,
   *   log?: (what: string, data?: object) => void,
   * }} io
   */
  constructor(io) {
    this.io = io;
    /** Questions by id, in the order they came. */
    this.pending = new Map();
    /** Lines said once (finished, errors), waiting for a gap. */
    this.info = [];
    /** The question asked last, waiting for its answer; null when none. */
    this.current = null;
    /** What was said last, for "tekrar": { text, core, entry }. */
    this.last = null;
    /** How many times the last sentence was asked again. */
    this.repeats = 0;
    this.speaking = false;
    /** "sus": nothing is said until "şimdi müsaitim"; questions still wait. */
    this.quiet = false;
    /** While above 0 the owner is being listened to: nothing new is said meanwhile. */
    this.holding = 0;
    /** Owner's answers and what they did, for tests and the log. */
    this.history = [];
  }

  log(what, data) { if (this.io.log) { try { this.io.log(what, data); } catch { /* the log's own problem */ } } }

  /** A question for the owner: { id, kind: 'perm'|'question', name, text, core, tier, … }. */
  ask(entry) {
    if (!entry || !entry.id || this.pending.has(entry.id)) { return; }
    this.pending.set(entry.id, { heard: 'no', unclear: 0, deferred: false, at: Date.now(), ...entry });
    this.log('voice queued', { kind: entry.kind, tier: entry.tier || 0 });
    this.pump();
  }

  /** A line said once in the next gap: { text, core }. */
  tell(line) {
    // Kept quiet ("sus"): a line said once is not kept for later either.
    if (!line || !line.text || this.quiet) { return; }
    this.info.push(line);
    this.pump();
  }

  /** The questions still waiting, oldest first. */
  waiting() { return [...this.pending.values()]; }

  /** Drops what was answered or went away elsewhere; the one being asked is cut short. */
  sweep() {
    for (const e of [...this.pending.values()]) { if (!this.io.isOpen(e)) { this.resolved(e.id); } }
  }

  /** A question answered elsewhere (the screen, the phone) or gone: it leaves the queue quietly. */
  resolved(id) {
    const e = this.pending.get(id);
    if (!e) { return; }
    this.pending.delete(id);
    if (this.current === e) {
      this.current = null;
      if (this.speaking && this.io.stopSpeaking) { this.io.stopSpeaking(); }
    }
    if (this.last && this.last.entry === e) { this.last = { ...this.last, entry: null }; }
    this.log('voice resolved elsewhere', { kind: e.kind });
    this.pump();
  }

  /** Says the next thing when nothing is being said and no answer is awaited. */
  pump() {
    if (this.speaking || this.current || this.holding > 0 || this.quiet) { return; }
    const next = [...this.pending.values()].find((e) => !e.deferred && e.heard !== 'full');
    if (next) { this.repeats = 0; this.put(next); return; }
    const line = this.info.shift();
    if (line) { this.repeats = 0; }
    if (line) { this.say(line.text, { rate: 1 }, { text: line.text, core: line.core || line.text, entry: null }).then(() => this.pump()); }
  }

  /** Asks a question and opens the answer window when it was heard to the end. */
  async put(e, rate = 1, text = e.text) {
    this.current = e;
    e.asked = (e.asked || 0) + 1;
    const done = await this.say(text, { rate }, { text: e.text, core: e.core, entry: e });
    if (this.current !== e) { return; } // answered elsewhere while it was said
    if (!done) {
      // Cut short (barge-in, "sus") or the voice failed: half heard, put aside, still waiting.
      if (e.heard !== 'full') { e.heard = 'half'; }
      e.deferred = true;
      this.current = null;
      this.pump();
      return;
    }
    e.heard = 'full';
    if (this.io.listen) { this.io.listen(); } else { this.release(); }
  }

  /** Nothing can be heard (no microphone): the question asked stays on the screen and the phone. */
  release() {
    const e = this.current;
    if (!e) { return; }
    e.deferred = true;
    this.current = null;
    this.pump();
  }

  /** The owner is being listened to (`on`) or no longer; nothing new is said meanwhile. */
  hold(on) {
    this.holding = Math.max(0, this.holding + (on ? 1 : -1));
    if (!this.holding) { this.pump(); }
  }

  /** Speaks one sentence; resolves whether it was said to the end (not cut by "sus" or a new answer). */
  async say(text, opts, last) {
    if (last) { this.last = last; }
    this.speaking = true;
    let completed = false;
    try { completed = !!(await this.io.speak(text, opts)).completed; } catch { completed = false; }
    this.speaking = false;
    return completed;
  }

  /** Short words said between questions ("Verdim."); the next question follows. */
  async note(text) {
    await this.say(text, { rate: 1 }, { text, core: text, entry: null });
    this.pump();
  }

  /** The owner started talking (push-to-talk): what is being said stops at once. */
  bargeIn() { if (this.speaking && this.io.stopSpeaking) { this.io.stopSpeaking(); } }

  /**
   * What the owner said, as heard: { text, confidence } (or an error: heard as silence). Returns
   * the match and what was done, for the log and tests.
   */
  async hear(said) {
    const m = said && !said.error ? grammar.match(said.text, said.confidence) : { intent: 'silence', score: 0, heard: '', why: said && said.error ? String(said.error) : 'nothing heard' };
    const did = await this.act(m);
    this.history.push({ intent: m.intent, heard: m.heard, why: m.why, did });
    this.log('voice heard', { intent: m.intent, why: m.why, did });
    return { ...m, did };
  }

  async act(m) {
    const e = this.current;
    if (m.intent !== 'repeat' && m.intent !== 'slower' && m.intent !== 'shorter') { this.repeats = 0; }
    switch (m.intent) {
      case 'repeat': case 'slower': case 'shorter': return this.repeat(m.intent);
      case 'later': {
        if (e) { e.deferred = true; this.current = null; await this.note(SAY.later); return 'deferred'; }
        const open = this.waiting().filter((x) => !x.deferred);
        for (const x of open) { x.deferred = true; }
        await this.note(open.length ? SAY.laterAll : SAY.noneWaiting);
        return open.length ? 'deferred all' : 'nothing';
      }
      case 'available': {
        // Everything put aside comes back, oldest first, after one line of what waits.
        this.quiet = false;
        if (e) { e.deferred = true; this.current = null; }
        const list = this.waiting();
        for (const x of list) { x.deferred = false; x.heard = 'no'; x.unclear = 0; }
        await this.say(waiting(list), { rate: 1 }, null);
        this.pump();
        return list.length ? 'replaying' : 'nothing';
      }
      case 'stop': {
        // Quiet until "şimdi müsaitim": what waits is put aside, the lines said once are dropped.
        if (this.io.stopSpeaking) { this.io.stopSpeaking(); }
        for (const x of this.waiting()) { x.deferred = true; }
        this.info = [];
        this.current = null;
        this.quiet = true;
        return 'quiet';
      }
      case 'yes': case 'no': return this.answer(m.intent);
      default: return this.unclear(m);
    }
  }

  /** "tekrar": the same words slower; then the core form; then the screen and the phone. */
  async repeat(how) {
    const target = this.last;
    if (!target) { await this.note(SAY.nothingToRepeat); return 'nothing'; }
    this.repeats += 1;
    const level = how === 'slower' ? 1 : how === 'shorter' ? 2 : this.repeats;
    const e = target.entry && this.pending.has(target.entry.id) ? target.entry : null;
    if (level >= 3) {
      this.repeats = 0;
      if (e) { e.deferred = true; if (this.current === e) { this.current = null; } }
      await this.note(SAY.toScreen);
      return 'left to the screen';
    }
    const text = level === 1 ? target.text : target.core;
    const rate = level === 1 ? SLOW : 1;
    if (e) { this.current = null; await this.put(e, rate, text); this.last = target; return level === 1 ? 'repeated slower' : 'repeated shorter'; }
    await this.say(text, { rate }, target);
    this.pump();
    return level === 1 ? 'repeated slower' : 'repeated shorter';
  }

  /** Unclear, low-confidence or silent: never acts. Asks once more, then puts the question aside. */
  async unclear(m) {
    const e = this.current;
    if (!e) { if (m.intent !== 'silence') { await this.note(SAY.notUnderstood); } return 'nothing'; }
    e.unclear += 1;
    if (e.unclear >= 2) {
      e.deferred = true;
      e.unclear = 0;
      this.current = null;
      await this.note(SAY.parked);
      return 'parked';
    }
    await this.say(SAY.whichOrYes, { rate: 1 }, null);
    if (this.current === e && this.io.listen) { this.io.listen(); }
    return 'asked again';
  }

  /** "evet" / "hayır" to the question asked last. */
  async answer(intent) {
    const e = this.current;
    if (!e) { await this.note(SAY.noQuestion); return 'no question'; }
    // Heard to the end before the answer counts (an answer while it was being read does not).
    if (e.heard !== 'full') { return this.unclear({ intent: 'unclear' }); }
    if (!this.io.isOpen(e)) { this.resolved(e.id); await this.note(SAY.answeredElsewhere); return 'answered elsewhere'; }
    // Destructive or outward work (a card, or an agent's question about it) needs a tap, never a voice.
    if (intent === 'yes' && (e.tier || 1) >= 2) {
      e.deferred = true;
      this.current = null;
      await this.note(SAY.tapNeeded);
      return 'needs a tap';
    }
    if (e.kind === 'perm') {
      this.current = null;
      let r;
      try { r = await this.io.decide(e, intent === 'yes' ? 'allow' : 'reject'); } catch (err) { r = { ok: false, error: String(err && err.message || err) }; }
      if (r && r.ok) { this.pending.delete(e.id); await this.note(intent === 'yes' ? SAY.allowed : SAY.rejected); return intent === 'yes' ? 'allowed' : 'rejected'; }
      if (!this.io.isOpen(e)) { this.pending.delete(e.id); await this.note(SAY.answeredElsewhere); return 'answered elsewhere'; }
      e.deferred = true;
      await this.note(SAY.failed);
      return 'failed';
    }
    // An agent's question: a short "Evet." or "Hayır." goes to its chat, as a phone's message does.
    if (!this.io.reply) { e.deferred = true; this.current = null; await this.note(SAY.toScreen); return 'left to the screen'; }
    this.current = null;
    let r;
    try { r = await this.io.reply(e, intent === 'yes' ? 'Evet.' : 'Hayır.'); } catch (err) { r = { ok: false, error: String(err && err.message || err) }; }
    if (r && r.ok) { this.pending.delete(e.id); await this.note(SAY.replied); return 'replied'; }
    e.deferred = true;
    await this.note(SAY.failed);
    return 'failed';
  }
}

module.exports = { Desk, SLOW };
