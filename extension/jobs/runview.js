// An ended job run, drawn as a read-only page: its outcome, when it ran, with which account, and
// what was said. Words come from i18n (`t`); nothing here needs the editor, so it is tested alone.
'use strict';

const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

/** Why a run did not start, in the interface language (the hub writes these in English). */
const SKIPS = [
  [/^missed/, 'jobSkip.missed'], [/^paused/, 'jobSkip.paused'], [/^quota/, 'jobSkip.quota'], [/^overlap/, 'jobSkip.overlap'], [/^busy/, 'jobSkip.busy'],
  [/^runsPerDay/, 'jobSkip.daily'], [/^daily(Tokens|Cost)/, 'jobSkip.daily'], [/^jobs are turned off/, 'jobSkip.off'], [/^invalid/, 'jobSkip.invalid'],
  [/^automatic approval/, 'jobSkip.unconfirmed'], [/^the (record|runner) could not/, 'jobSkip.notStarted'],
];
function skipReason(reason, t) {
  for (const [re, key] of SKIPS) { if (re.test(String(reason || ''))) { return t(key); } }
  return t('jobSkip.other');
}

/** A run's reason as words: skips and stops are Faustian's own; a failure keeps the agent's text. */
function reasonWords(outcome, reason, t) {
  const raw = String(reason || '').trim();
  if (outcome === 'skipped') { return skipReason(raw, t); }
  if (!raw) { return ''; }
  if (outcome === 'cancelled') { const m = /^by (.+?)( before it started)?$/.exec(raw); return m ? t('jobCancelledBy', m[1]) : raw; }
  if (/^the runner /.test(raw)) { return t('jobRunnerGone'); }
  // Out of balance or credit: said in words, with the provider's own reason after it.
  if (/^balance: /.test(raw)) { return t('jobFailBalance', raw.replace(/^balance: /, '')); }
  return raw.replace(/^the agent: /, '');
}

/** The account a run used, by its label ("Claude · İş"), never its id; '' when it is gone. */
function accountWords(id, accounts, toolName) {
  const a = id && (accounts || []).find((x) => x.id === id);
  return a ? [toolName ? toolName(a.tool) : '', a.label].filter(Boolean).join(' · ') : '';
}

const ANSWERS = { allow_once: 'jobAnswer.allow', allow_always: 'jobAnswer.allow', reject_once: 'jobAnswer.reject', reject_always: 'jobAnswer.reject' };
const TOOL_MARK = { completed: '✓', failed: '✗', in_progress: '…', pending: '…' };

/**
 * The page's HTML (no scripts): `opts` = { t, when(ms), accounts, toolName, cspSource }.
 * Text is escaped; the agent's Markdown is shown as written, in its own paragraphs.
 */
function runHtml(rec, opts) {
  const { t, when } = opts;
  const out = [];
  const outcome = t(`jobOutcome.${rec.outcome}`);
  const reason = reasonWords(rec.outcome, rec.reason, t);
  const facts = [];
  if (rec.trigger === 'schedule' || rec.trigger === 'launch') { facts.push(t(`jobTrigger.${rec.trigger}`)); }
  const account = accountWords(rec.account, opts.accounts, opts.toolName);
  if (account) { facts.push(account); }
  const span = [when(rec.start), when(rec.end)].filter(Boolean).join(' → ');
  if (span) { facts.push(span); }
  if (rec.outcome !== 'skipped') { facts.push(t('jobRunStats', rec.turns || 0, rec.tokens || 0)); }
  out.push(`<header><h1>⏱ ${esc(rec.name)}</h1><p class="tag ${esc(rec.outcome)}">${esc(outcome)}${reason ? `: ${esc(reason)}` : ''}</p><p class="facts">${facts.map(esc).join(' · ')}</p></header>`);
  if ((rec.decisions || []).length) {
    out.push(`<h2>${esc(t('jobDecisions'))}</h2><ul>`);
    for (const d of rec.decisions) {
      const answer = ANSWERS[d.answer] ? t(ANSWERS[d.answer]) : d.answer ? String(d.answer) : (d.verdict === 'allow' ? t('jobAnswer.allow') : '—');
      const by = d.by === 'editor' ? t('jobAnswerBy.you') : d.by === 'policy' ? t('jobAnswerBy.rule') : '';
      out.push(`<li><code>${esc(d.what)}</code> → ${esc(answer)}${by ? ` <span class="dim">(${esc(by)})</span>` : ''}</li>`);
    }
    out.push('</ul>');
  }
  const items = ((rec.transcript || {}).items || []);
  if (items.length) { out.push(`<h2>${esc(t('jobTranscript'))}</h2>`); }
  for (const i of items) {
    if (i.kind === 'user') {
      const who = String(i.label || '').trim();
      out.push(`<section class="user"><div class="who">${esc(who || t('jobPromptWord'))}</div><div class="text">${esc(i.text)}</div></section>`);
    } else if (i.kind === 'agent' && String(i.text || '').trim()) {
      out.push(`<section class="agent"><div class="text">${esc(i.text)}</div></section>`);
    } else if (i.kind === 'tool') {
      out.push(`<div class="tool"><span class="mark">${esc(TOOL_MARK[i.status] || '·')}</span> ${esc(i.title || i.toolKind || '')}</div>`);
    } else if (i.kind === 'permission') {
      out.push(`<div class="tool">${esc(t('jobPermissionCard'))}: ${esc(i.title || '')}${i.decision ? ` → ${esc(ANSWERS[i.decision] ? t(ANSWERS[i.decision]) : i.decision)}` : ''}</div>`);
    } else if ((i.kind === 'notice' || i.kind === 'error') && i.text) {
      out.push(`<div class="notice">${esc(i.text)}</div>`);
    }
  }
  if (!items.length && rec.outcome !== 'skipped') { out.push(`<p class="dim">${esc(t('jobNoTranscript'))}</p>`); }
  const csp = `default-src 'none'; style-src ${opts.cspSource || "'none'"} 'unsafe-inline';`;
  return `<!DOCTYPE html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${csp}"><style>
body{font-family:var(--vscode-font-family);font-size:var(--vscode-font-size);color:var(--vscode-foreground);padding:16px 24px;max-width:860px;line-height:1.5}
h1{font-size:1.4em;margin:0 0 4px}h2{font-size:1.05em;margin:20px 0 8px;color:var(--vscode-descriptionForeground)}
.tag{margin:0;font-weight:600}.tag.failed{color:var(--vscode-errorForeground)}.facts,.dim{color:var(--vscode-descriptionForeground);margin:2px 0}
section{margin:10px 0;padding:8px 12px;border-radius:6px}section.user{background:var(--vscode-textBlockQuote-background)}
.who{font-weight:600;margin-bottom:4px}.text{white-space:pre-wrap;word-break:break-word;user-select:text}
.tool,.notice{color:var(--vscode-descriptionForeground);margin:2px 0;font-size:.95em;word-break:break-word}.notice{font-style:italic}
code{font-family:var(--vscode-editor-font-family)}ul{padding-left:18px}
</style></head><body>${out.join('\n')}</body></html>`;
}

module.exports = { runHtml, skipReason, reasonWords, accountWords };
