// The item page and the review page of a work item, drawn from the state workitems/page.js sends.
(function () {
  const vscode = acquireVsCodeApi();
  const S = window.STR || {};
  const T = (key, ...args) => { let s = S[key] || key; args.forEach((a, i) => { s = s.split(`{${i}}`).join(String(a)); }); return s; };
  const root = document.getElementById('root');
  const post = (m) => vscode.postMessage(m);
  let state = null;
  let editing = null; // { field, value } while a field is being edited

  const esc = (s) => String(s === undefined || s === null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const status = (s) => `<span class="chip st-${esc(s)}">${esc(T(`wiStatus.${s}`))}</span>`;
  const when = (iso) => { const d = new Date(iso); return isNaN(d) ? '' : d.toLocaleString(S.lang === 'tr' ? 'tr-TR' : 'en-GB', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }); };

  function bar(progress) {
    if (!progress || !progress.leaves) { return ''; }
    const b = progress.bar;
    const seg = (n, cls) => (n ? `<i class="${cls}" style="width:${(n / progress.leaves) * 100}%"></i>` : '');
    return `<span class="bar" title="${esc(T('wiProgressWords', b.accepted, progress.leaves, b.review))}">${seg(b.accepted, 'acc')}${seg(b.review, 'rev')}${seg(b.running, 'run')}</span>`;
  }

  function buttons(it, mode) {
    const blocked = it.blocked && it.blocked.length;
    const hasChat = (it.runtime && it.runtime.chats || []).some((c) => c.role === 'worker');
    const drafts = state.children.some((c) => c.draft);
    const b = [];
    const add = (name, label, pri) => b.push(`<button data-act="${name}"${pri ? ' class="pri"' : ''}>${esc(T(label))}</button>`);
    if (['done', 'toReview'].includes(it.status)) {
      add('accept', 'wiAccept', true);
      add('reopen', 'wiReopen');
      add('askReviewer', 'wiAskReviewer');
    } else if (mode === 'review' && it.status === 'accepted') {
      add('reopen', 'wiReopen');
    }
    if (mode !== 'review') {
      if (!it.draft && !blocked && it.status === 'todo' && !(it.progress && it.progress.complete)) { add('start', 'wiStart', true); }
      if (hasChat && ['running', 'reopened', 'todo'].includes(it.status)) { add('continue', 'wiContinue', it.status !== 'todo'); }
      const worker = (it.runtime && it.runtime.chats || []).filter((c) => c.role === 'worker').pop();
      if (worker && worker.closed && !worker.live) { add('openChat', 'wiOpenChat'); }
      if (['done', 'toReview'].includes(it.status)) { add('review', 'wiOpenReview'); }
      if (drafts) { add('acceptPlan', 'wiAcceptPlan', true); add('discardPlan', 'wiDiscardPlan'); }
      add('breakDown', state.project.isRoot ? 'wiPlanWithAgent' : 'wiBreakDown');
      add('addChild', 'wiAddChild');
      add('setStatus', 'wiSetStatus');
      add('blockedBy', 'wiBlockedByButton');
      if (!state.project.isRoot && it.status !== 'dropped') { add('drop', 'wiDrop'); }
    }
    return `<div class="btns">${b.join('')}</div>`;
  }

  function field(name, label, value, multi) {
    if (editing && editing.field === name) {
      return `<div class="edit">${multi ? `<textarea data-field="${name}" rows="${Math.max(4, String(editing.value).split('\n').length + 1)}">${esc(editing.value)}</textarea>` : `<input data-field="${name}" value="${esc(editing.value)}">`}
        <div class="btns"><button class="pri" data-save="${name}">${esc(T('wiSave'))}</button><button data-cancel>${esc(T('wiCancel'))}</button></div></div>`;
    }
    return `<div class="value${value ? '' : ' none'}" data-editfield="${name}" title="${esc(T('wiClickToEdit'))}">${value ? esc(value).replace(/\n/g, '<br>') : esc(T(label))}</div>`;
  }

  function criteria(it, mode) {
    const claims = state.claims || [];
    const verdicts = (state.reviews[state.reviews.length - 1] || {}).criteria || [];
    if (editing && editing.field === 'criteria') { return field('criteria', 'wiNoCriteria', '', true); }
    if (!it.criteria.length) { return `<div class="value none" data-editfield="criteria">${esc(T('wiNoCriteria'))}</div>`; }
    return `<ol class="crit" data-editfield="criteria" title="${esc(T('wiClickToEdit'))}">${it.criteria.map((c, i) => {
      const claim = claims[i];
      const v = verdicts[i];
      return `<li><label><input type="checkbox" data-crit="${i}"${c.done ? ' checked' : ''}> ${esc(c.text)}</label>
        ${claim ? `<div class="claim ${claim.met ? 'met' : 'not'}">${esc(T('wiAgentSays'))}: ${esc(claim.met ? T('wiMet') : T('wiNotMet'))}${claim.evidence ? ` · ${esc(claim.evidence)}` : ''}</div>` : ''}
        ${v ? `<div class="claim ${v.met ? 'met' : 'not'}">${esc(T('wiReviewerSays'))}: ${esc(v.met ? T('wiMet') : T('wiNotMet'))}${v.evidence ? ` · ${esc(v.evidence)}` : ''}</div>` : ''}</li>`;
    }).join('')}</ol>`;
  }

  function chats(it) {
    const list = (it.runtime && it.runtime.chats) || [];
    if (!list.length) { return `<div class="none">${esc(T('wiNoChats'))}</div>`; }
    return list.slice().reverse().map((c) => `<div class="line"><span class="grow"><b>${esc(c.nickname || '?')}</b> · ${esc(T(`wiRole.${c.role}`))} · ${esc(state.accountNames[c.account] || c.account)}${c.live ? ` · <span class="chip small">${esc(c.live)}</span>` : ''}${c.mayAccept ? ` · ${esc(T('wiMayAcceptShort'))}` : ''}</span><button data-chat="${esc(c.sessionId)}">${esc(T('wiOpen'))}</button></div>`).join('');
  }

  function gitBlock(mode) {
    const g = state.git;
    if (!g) { return mode === 'review' ? `<div class="none">${esc(T('wiNoBranch'))}</div>` : ''; }
    const warn = g.projectChanged.length ? `<div class="warn">${esc(T('wiProjectFilesChanged', g.projectChanged.length))}</div>` : '';
    const noCommits = !g.commits.length ? `<div class="warn">${esc(T('wiNoCommits', g.branch))}</div>` : '';
    const files = g.files.length ? g.files.map((f) => `<div class="line file${g.projectChanged.includes(f.path) ? ' flagged' : ''}" data-diff="${esc(f.path)}" data-status="${esc(f.status)}" data-from="${esc(f.from || '')}"><span class="fs fs-${esc(f.status)}">${esc(f.status)}</span><span class="grow">${esc(f.path)}${f.from ? ` ← ${esc(f.from)}` : ''}</span></div>`).join('') : `<div class="none">${esc(T('wiNoFiles'))}</div>`;
    const commits = g.commits.map((c) => `<div class="line"><code>${esc(c.hash.slice(0, 7))}</code><span class="grow">${esc(c.subject)}</span><small>${esc(c.author)} · ${esc(when(c.date))}</small></div>`).join('');
    return `${warn}${noCommits}
      <h3>${esc(T('wiFilesChanged'))} <small>${esc(g.base)} → ${esc(g.branch)}</small> ${g.files.length ? `<button data-branchdiff>${esc(T('wiWholeDiff'))}</button>` : ''}</h3>${files}
      ${commits ? `<h3>${esc(T('wiCommits'))}</h3>${commits}` : ''}`;
  }

  function findings() {
    if (!state.reviews.length) { return ''; }
    return `<h3>${esc(T('wiReviews'))}</h3>${state.reviews.slice().reverse().map((r) => `<div class="review">
      <div class="line"><b>${esc(r.by)}</b><span class="grow"></span>${r.verdict ? `<span class="chip ${r.applied ? 'st-accepted' : ''}">${esc(r.verdict)}${r.applied ? '' : ` · ${esc(T('wiRecommendation'))}`}</span>` : ''}<small>${esc(when(r.at))}</small></div>
      ${r.comment ? `<div class="value">${esc(r.comment)}</div>` : ''}
      ${(r.findings || []).map((f) => `<div class="line finding" data-file="${esc(f.file)}" data-line="${esc(f.line || '')}"><span class="sev sev-${esc(f.severity)}">${esc(f.severity)}</span><code>${esc(f.file)}${f.line ? `:${f.line}` : ''}</code><span class="grow">${esc(f.text)}</span></div>`).join('')}
    </div>`).join('')}`;
  }

  function logBlock() {
    if (!state.log.length) { return ''; }
    const text = (e) => {
      if (e.kind === 'status') { return `${T(`wiStatus.${e.from}`)} → ${T(`wiStatus.${e.to}`)}${e.comment ? `: ${e.comment}` : ''}`; }
      if (e.kind === 'question') { return `${T('wiAsked')}: ${e.text}`; }
      if (e.kind === 'refused') { return `${T('wiRefused')}: ${e.why}`; }
      if (e.kind === 'proposal') { return `${T('wiProposed')}: ${(e.criteria || []).join('; ') || (e.drop ? T('wiDrop') : '')}`; }
      if (e.kind === 'chat') { return `${T('wiChatBound')}: ${e.nickname} (${T(`wiRole.${e.role}`)})`; }
      if (e.kind === 'edit') { return `${T('wiEdited')}: ${(e.fields || []).join(', ')}`; }
      return e.kind;
    };
    return `<details class="log"><summary>${esc(T('wiLog'))} (${state.log.length})</summary>${state.log.map((e) => `<div class="line"><small>${esc(when(e.at))}</small><b>${esc(e.by)}</b><span class="grow">${esc(text(e))}</span></div>`).join('')}</details>`;
  }

  function render() {
    if (!state) { return; }
    const it = state.item;
    const mode = state.mode;
    const blocked = it.blocked && it.blocked.length;
    const q = it.runtime && it.runtime.question;
    const crumbs = state.ancestors.filter((a) => a.number).map((a) => `<a data-item="${esc(a.id)}">${esc(a.number)} ${esc(a.title)}</a>`).join(' › ');
    const deps = state.dependencies.map((d) => `<div class="line" data-item="${esc(d.id)}"><span class="grow">${esc(d.number)} ${esc(d.title)}</span>${status(d.status)}</div>`).join('');
    const kids = state.children.map((c) => `<div class="line click" data-item="${esc(c.id)}"><span class="grow">${esc(c.number)} ${c.draft ? `<i>${esc(c.title)}</i> <span class="chip small">${esc(T('wiDraft'))}</span>` : esc(c.title)}</span>${c.progress && c.progress.total ? `<small>${c.progress.done}/${c.progress.total}</small>${bar(c.progress)}` : ''}${status(c.status)}</div>`).join('');
    const p = it.progress;
    root.innerHTML = `
      <div class="crumbs"><a data-act="open-project">${esc(state.project.title)}</a>${crumbs ? ` › ${crumbs}` : ''}</div>
      <header>
        <div class="title">${it.number ? `<span class="num">${esc(it.number)}</span>` : ''}${field('title', 'wiTitle', it.title, false)}</div>
        <div class="meta">${mode === 'review' ? `<span class="chip">${esc(T('wiReviewPage'))}</span>` : ''}${status(it.status)}${it.draft ? `<span class="chip">${esc(T('wiDraft'))}</span>` : ''}${blocked ? `<span class="chip st-blocked">🔒 ${esc(T('wiBlocked'))}</span>` : ''}${it.needsYou ? `<span class="chip st-needs">${esc(T('wiNeedsYou'))}</span>` : ''}
          ${p && p.total ? `<span class="prog ${p.complete ? 'complete' : ''}">${p.done}/${p.total}${bar(p)}</span>` : ''}
          <span class="flags">${it.flags.map((f) => `<span class="flag">#${esc(f)}</span>`).join('')}<button class="mini" data-act="flags">${esc(T('wiFlags'))}</button></span></div>
        ${buttons(it, mode)}
      </header>
      ${q ? `<section class="ask"><h3>${esc(T('wiQuestion'))}</h3><div class="value">${esc(q.text)}</div><div class="edit"><textarea id="answer" rows="2" placeholder="${esc(T('wiAnswerHint'))}"></textarea><div class="btns"><button class="pri" data-answer>${esc(T('wiAnswer'))}</button></div></div></section>` : ''}
      <div class="cols">
        <div class="main">
          ${mode === 'review' ? '' : `<section><h3>${esc(T('wiDescription'))}</h3>${field('description', 'wiNoDescription', it.description, true)}</section>`}
          <section><h3>${esc(T('wiCriteria'))}</h3>${criteria(it, mode)}</section>
          <section><h3>${esc(T('wiResult'))}</h3>${field('result', 'wiNoResult', it.result, true)}</section>
          ${mode === 'review' || state.git ? `<section>${gitBlock(mode)}</section>` : ''}
          ${findings() ? `<section>${findings()}</section>` : ''}
          ${kids ? `<section><h3>${esc(T('wiChildren'))}</h3>${kids}</section>` : ''}
          <section>${logBlock()}</section>
        </div>
        <aside>
          <dl>
            <dt>${esc(T('wiOwner'))}</dt><dd>${esc(it.owner || '—')}</dd>
            ${it.runtime && it.runtime.account ? `<dt>${esc(T('wiAccount'))}</dt><dd>${esc(state.accountNames[it.runtime.account] || it.runtime.account)}</dd>` : ''}
            <dt>${esc(T('wiBranch'))}</dt><dd>${it.branch ? `<code>${esc(it.branch)}</code>` : '—'}</dd>
            ${it.runtime && it.runtime.worktree ? `<dt>${esc(T('wiWorktree'))}</dt><dd><a data-act="openWorktree"><code>${esc(it.runtime.worktree)}</code></a></dd>` : ''}
            ${it.pr ? `<dt>PR</dt><dd><a data-pr>${esc(it.pr)}</a></dd>` : ''}
            <dt>${esc(T('wiCreatedBy'))}</dt><dd>${esc(it.createdBy)} · ${esc(when(it.created))}</dd>
            <dt>${esc(T('wiUpdated'))}</dt><dd>${esc(when(it.updated))} · rev ${esc(it.rev)}</dd>
            <dt>Id</dt><dd><code>${esc(it.id)}</code> <a data-act="copyId">${esc(T('wiCopy'))}</a> · <a data-mdfile>${esc(T('wiFile'))}</a></dd>
          </dl>
          <h3>${esc(T('wiChats'))}</h3>${chats(it)}
          ${deps ? `<h3>${esc(T('wiDependsOn'))}</h3>${deps}` : ''}
        </aside>
      </div>`;
    const focus = root.querySelector('[data-field]');
    if (focus) { focus.focus(); if (focus.setSelectionRange) { focus.setSelectionRange(focus.value.length, focus.value.length); } }
  }

  root.addEventListener('click', (e) => {
    const el = e.target.closest('[data-act],[data-item],[data-chat],[data-diff],[data-branchdiff],[data-file],[data-save],[data-cancel],[data-editfield],[data-answer],[data-pr],[data-mdfile]');
    if (!el || !state) { return; }
    const it = state.item;
    if (el.matches('input[type=checkbox]')) { return; }
    if (el.dataset.act === 'open-project') { post({ type: 'openItem', id: state.ancestors.length ? state.ancestors[0].id : it.id }); return; }
    if (el.dataset.act) { post({ type: 'act', name: el.dataset.act }); return; }
    if (el.dataset.item) { post({ type: 'openItem', id: el.dataset.item }); return; }
    if (el.dataset.chat) { post({ type: 'openChat', sessionId: el.dataset.chat }); return; }
    if (el.dataset.diff) { post({ type: 'diff', path: el.dataset.diff, status: el.dataset.status, from: el.dataset.from || undefined }); return; }
    if (el.hasAttribute('data-branchdiff')) { post({ type: 'branchDiff' }); return; }
    if (el.dataset.file) { post({ type: 'openFile', file: el.dataset.file, line: el.dataset.line }); return; }
    if (el.hasAttribute('data-pr')) { post({ type: 'openPr' }); return; }
    if (el.hasAttribute('data-mdfile')) { post({ type: 'openFileMd' }); return; }
    if (el.hasAttribute('data-answer')) { const v = document.getElementById('answer').value.trim(); if (v) { post({ type: 'act', name: 'answer', text: v }); } return; }
    if (el.hasAttribute('data-cancel')) { editing = null; render(); return; }
    if (el.dataset.save) { save(el.dataset.save); return; }
    if (el.dataset.editfield && !editing) {
      const f = el.dataset.editfield;
      editing = { field: f, value: f === 'criteria' ? it.criteria.map((c) => c.text).join('\n') : it[f] || '' };
      render();
    }
  });

  root.addEventListener('change', (e) => {
    const box = e.target.closest('[data-crit]');
    if (!box || !state) { return; }
    const it = state.item;
    const list = it.criteria.map((c, i) => ({ text: c.text, done: i === Number(box.dataset.crit) ? box.checked : c.done }));
    post({ type: 'edit', fields: { criteria: list }, rev: it.rev });
  });

  root.addEventListener('keydown', (e) => {
    const f = e.target.closest('[data-field]');
    if (!f) { return; }
    if (e.key === 'Escape') { editing = null; render(); }
    if (e.key === 'Enter' && (f.tagName === 'INPUT' || e.metaKey || e.ctrlKey)) { e.preventDefault(); save(f.dataset.field); }
  });

  function save(name) {
    const el = root.querySelector(`[data-field="${name}"]`);
    if (!el || !state) { return; }
    const it = state.item;
    let value = el.value;
    if (name === 'criteria') {
      const old = new Map(it.criteria.map((c) => [c.text, c.done]));
      value = value.split('\n').map((s) => s.replace(/^\s*[-*]\s*(\[[ xX]\]\s*)?/, '').trim()).filter(Boolean).map((text) => ({ text, done: !!old.get(text) }));
    }
    editing = null;
    post({ type: 'edit', fields: { [name]: value }, rev: it.rev });
    render();
  }

  window.addEventListener('message', (e) => {
    const m = e.data;
    if (m.type === 'state') { state = m; render(); }
    if (m.type === 'gone') { root.innerHTML = `<div class="none">${esc(T('wiGone'))}</div>`; }
    if (m.type === 'stale' && state) {
      // Someone changed the item meanwhile: show what is there now; the user retries from it.
      state.item = { ...state.item, ...m.current };
      editing = null;
      render();
    }
  });
  post({ type: 'ready' });
})();
