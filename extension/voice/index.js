// Voice mode, trial (setting faustian.voice.enabled, off by default; macOS only for now): when an
// agent finishes or asks for permission, it is said in Turkish with the system voice Yelda, and a
// short spoken answer is listened for on this Mac (voice/stt.js, on-device only). The rules of the
// conversation are in desk.js, the sentences in phrases.js, the vocabulary in grammar.js.
//
// No editor here either: the extension gives the actions, which are the very ones a click takes
// (`decide` and `send` go through the chat screen's own path), so a voice answer is a click.
const phrases = require('./phrases');
const { Desk } = require('./desk');

/** How long the answer window stays open after a question (03-etkilesim-tasarimi.md §1.4). */
const ANSWER_SECONDS = 8;

class VoiceMode {
  /**
   * @param {{
   *   speaker: {speak: Function, stop: Function},
   *   listener: {supported: () => boolean, listen: Function, check: Function, listening: () => boolean, stop: Function, cancel: Function},
   *   decide: (session: object, itemId: string, optionId: string) => void,
   *   send: (session: object, text: string) => boolean|Promise<boolean>,
   *   notify?: (text: string) => void,
   *   log?: (what: string, data?: object) => void,
   *   platform?: string,
   *   sweepMs?: number,
   * }} deps
   */
  constructor(deps) {
    this.deps = deps;
    this.platform = deps.platform || process.platform;
    this.log = deps.log || (() => {});
    this.enabled = false;
    this.desk = null;
    /** Why nothing can be heard ('denied' or 'unavailable'), once known; the owner is told once. */
    this.deaf = '';
    this.timer = null;
  }

  /** Voice mode runs on macOS only for now; elsewhere the setting does nothing. */
  supported() { return this.platform === 'darwin'; }

  /** Turns voice mode on or off (the setting changed, or the window opened with it on). */
  setEnabled(on, { quiet = false } = {}) {
    const want = !!on && this.supported();
    if (want === this.enabled) { return; }
    this.enabled = want;
    if (!want) {
      clearInterval(this.timer);
      this.timer = null;
      this.deps.speaker.stop();
      this.deps.listener.cancel();
      this.desk = null;
      this.log('voice off');
      return;
    }
    this.deaf = '';
    this.checking = null;
    this.desk = new Desk({
      speak: (text, opts) => this.deps.speaker.speak(text, opts),
      stopSpeaking: () => this.deps.speaker.stop(),
      listen: () => { this.listen(); },
      decide: async (entry, answer) => this.decide(entry, answer),
      reply: async (entry, text) => ({ ok: (await this.deps.send(entry.session, text)) !== false }),
      isOpen: (entry) => this.isOpen(entry),
      log: this.log,
    });
    // Questions answered on the screen or the phone leave the queue quietly.
    this.timer = setInterval(() => { if (this.desk && this.desk.pending.size) { this.desk.sweep(); } }, this.deps.sweepMs || 1000);
    if (this.timer.unref) { this.timer.unref(); }
    this.log('voice on');
    if (!quiet) { this.desk.tell({ text: phrases.SAY.on }); }
    // The system asks for the microphone and speech recognition now, not in the middle of a question.
    const checking = this.checking = Promise.resolve(this.deps.listener.check()).then((r) => { if (r && r.error) { this.cannotHear(r); } }, () => {});
    checking.finally(() => { if (this.checking === checking) { this.checking = null; } });
  }

  /** A permission card waits for a person (session.onPermission). */
  permission(session, item) {
    if (!this.enabled || !item || item.decision) { return; }
    const p = phrases.permission({ nickname: session.nickname, title: item.title, detail: item.detail, toolKind: item.toolKind, cwd: session.cwd });
    this.desk.ask({ id: `${session.id}:${item.id}`, kind: 'perm', name: phrases.nameOf(session.nickname), text: p.text, core: p.core, tier: p.tier, session, item });
  }

  /** A chat's turn ended (session.onTurnEnd): said once, or asked when it ends with a question. */
  turnEnded(session, reply, stop, outcome) {
    if (!this.enabled) { return; }
    const users = session.items.filter((i) => i.kind === 'user');
    const last = users[users.length - 1];
    const d = phrases.done({ nickname: session.nickname, message: last ? last.text : '', reply, stop, state: session.state, outcome });
    if (!d) { return; }
    if (d.kind !== 'question') { this.desk.tell({ text: d.text, core: d.core }); return; }
    this.desk.ask({ id: `${session.id}:turn:${users.length}`, kind: 'question', name: phrases.nameOf(session.nickname), text: d.text, core: d.core, tier: d.tier, session, users: users.length });
  }

  /** Whether a question still waits: the card unanswered, or the chat idle with no newer message. */
  isOpen(entry) {
    const s = entry.session;
    if (!s || ['ended', 'failed'].includes(s.state)) { return false; }
    // A card counts only while its agent still waits on it: a cancelled turn leaves cards undecided
    // that nobody waits on any more.
    if (entry.kind === 'perm') {
      return s.state === 'permission' && !!s.waiters && s.waiters.has(entry.item.id) && !entry.item.decision && !entry.item.chosenId && s.items.includes(entry.item);
    }
    return s.state === 'idle' && s.items.filter((i) => i.kind === 'user').length === entry.users;
  }

  /** "Evet" / "hayır" to a card: the option a click on "allow once" / "reject" would pick. */
  decide(entry, answer) {
    const item = entry.item;
    const pick = item.options.find((o) => o.kind === (answer === 'allow' ? 'allow_once' : 'reject_once'));
    if (!pick) { return { ok: false, error: `no ${answer} option` }; }
    this.deps.decide(entry.session, item.id, pick.id);
    return { ok: item.chosenId === pick.id };
  }

  /** Opens the answer window: one utterance, then what it means. */
  async listen(seconds = ANSWER_SECONDS) {
    const desk = this.desk;
    if (!desk) { return; }
    desk.hold(true);
    try {
      // The permission check of turning on may still be open (up to a minute): wait for it.
      if (this.checking) { await this.checking; }
      if (desk !== this.desk) { return; }
      // Nothing can be heard, or another listen holds the microphone: the question is left to the
      // screen and the phone, and the queue goes on.
      if (this.deaf || this.deps.listener.listening()) { desk.release(); return; }
      const said = await this.deps.listener.listen({ seconds });
      if (desk !== this.desk) { return; }
      if (said && said.error && (said.code === 'denied' || said.code === 'unavailable')) { this.cannotHear(said); return; }
      await desk.hear(said);
    } finally {
      desk.hold(false);
    }
  }

  /** Nothing can be heard: told once, by voice and on the screen; questions stay there. */
  cannotHear(r) {
    if (!this.desk || this.deaf) { return; }
    this.deaf = r.code || 'unavailable';
    this.log('voice cannot hear', { code: this.deaf });
    this.desk.release();
    this.desk.tell({ text: phrases.SAY.noMic });
    if (this.deps.notify) { this.deps.notify(this.deaf); }
  }

  /**
   * Push-to-talk (the "Sesli cevap ver" command): what is being said stops and the owner is heard;
   * pressed again while listening, the listen ends and what was heard is used.
   */
  talk() {
    if (!this.enabled) { return 'off'; }
    if (this.deps.listener.listening()) { this.deps.listener.stop(); return 'stopped'; }
    if (this.deaf) { if (this.deps.notify) { this.deps.notify(this.deaf); } return 'deaf'; }
    this.desk.bargeIn();
    this.listen();
    return 'listening';
  }

  dispose() { this.setEnabled(false); }
}

module.exports = { VoiceMode, ANSWER_SECONDS };
