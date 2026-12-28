// Markdown → HTML: small, and tolerant of text that is still streaming in. Shared by the chat and
// the preview panel as `window.FaustianMarkdown`.
(function () {
  const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

  /** Web addresses in already-escaped text become links; stray punctuation after them stays text. */
  function linkify(html, given) {
    // A link made here is set aside until the end (as inline() sets its own aside), so the bare
    // address in an <…> link's href is not made a link again.
    const kept = [];
    const hold = given || ((x) => `\u0000${kept.push(x) - 1}\u0000`);
    const out = html
      .replace(/&lt;(https?:\/\/(?:[^\s&<]|&amp;)+)&gt;/g, (all, url) => hold(`<a href="${url}">${url}</a>`))
      .replace(/\bhttps?:\/\/(?:[^\s&<\u0000]|&amp;)+/g, (url) => {
        let tail = '';
        for (;;) {
          const m = url.match(/[.,;:!?'*\]]+$/) || (url.endsWith(')') && (url.match(/\(/g) || []).length < (url.match(/\)/g) || []).length ? [')'] : null);
          if (!m) { break; }
          tail = m[0] + tail;
          url = url.slice(0, -m[0].length);
        }
        return hold(`<a href="${url}">${url}</a>`) + tail;
      });
    return given ? out : out.replace(/\u0000(\d+)\u0000/g, (all, n) => kept[n]);
  }

  /** Inline formats: code, bold, italic, link, bare web address. */
  function inline(s) {
    // Code and links are set aside first, so formatting never reaches into them.
    const kept = [];
    const hold = (html) => `\u0000${kept.push(html) - 1}\u0000`;
    let out = esc(s)
      .replace(/`([^`]+)`/g, (all, code) => hold(`<code>${code}</code>`))
      .replace(/\[([^\]]+)\]\((https?:[^)\s]+)\)/g, (all, text, url) => hold(`<a href="${url}">${text}</a>`))
      // Links to local files open in the editor instead of leaving it.
      .replace(/\[([^\]]+)\]\(file:\/\/(\/[^)\s]+)\)/g, (all, text, file) => hold(`<a class="path" data-act="file" data-path="${decodeURIComponent(file)}">${text}</a>`));
    out = linkify(out, hold)
      .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>')
      .replace(/(^|[^*\w])\*([^*\s][^*]*)\*(?![*\w])/g, '$1<i>$2</i>');
    // Restored twice: a link's text may itself hold set-aside code.
    for (let i = 0; i < 2; i++) { out = out.replace(/\u0000(\d+)\u0000/g, (all, n) => kept[n]); }
    return out;
  }

  /** Converts blocks: heading, list, code block, table, quote, paragraph. */
  function parts(src) {
    const out = [];
    let para = [], list = null, code = null, codeLang = '', table = [];
    // A line break inside a paragraph stays one (an agent writes "1\n2\n3" to mean three lines);
    // Markdown's own hard breaks say the same: two spaces at the line's end (gone with its trim)
    // and a backslash, which is dropped (one at the paragraph's end stays, as in CommonMark).
    const flushPara = () => { if (para.length) { out.push(`<p>${inline(para.map((l, i) => (i < para.length - 1 ? l.replace(/\\$/, '') : l)).join('\n')).replace(/\n/g, '<br>')}</p>`); para = []; } };
    const closeList = () => { if (list) { out.push(`</${list}>`); list = null; } };
    const flushTable = () => {
      if (!table.length) { return; }
      const rows = table.filter((r) => !r.every((c) => /^[-: ]*$/.test(c)));
      out.push('<table>' + rows.map((r, i) => '<tr>' + r.map((c) => `<${i ? 'td' : 'th'}>${inline(c)}</${i ? 'td' : 'th'}>`).join('') + '</tr>').join('') + '</table>');
      table = [];
    };
    const closeAll = () => { flushPara(); closeList(); flushTable(); };
    for (const raw of src.split('\n')) {
      const line = raw.trim();
      if (line.startsWith('```')) {
        if (code) { out.push(`<pre><code data-lang="${esc(codeLang)}">${esc(code.join('\n'))}</code></pre>`); code = null; } else { closeAll(); code = []; codeLang = line.slice(3).trim().split(/\s/)[0] || ''; }
        continue;
      }
      if (code) { code.push(raw); continue; }
      let m;
      if (!line) { closeAll(); }
      else if ((m = line.match(/^(#{1,4})\s+(.*)$/))) { closeAll(); out.push(`<h${m[1].length}>${inline(m[2])}</h${m[1].length}>`); }
      else if (line.startsWith('|')) { flushPara(); closeList(); table.push(line.replace(/^\||\|$/g, '').split('|').map((c) => c.trim())); }
      else if ((m = line.match(/^[-*]\s+(.*)$/))) { flushPara(); flushTable(); if (list !== 'ul') { closeList(); out.push('<ul>'); list = 'ul'; } out.push(`<li>${inline(m[1])}</li>`); }
      else if ((m = line.match(/^\d+\.\s+(.*)$/))) { flushPara(); flushTable(); if (list !== 'ol') { closeList(); out.push('<ol>'); list = 'ol'; } out.push(`<li>${inline(m[1])}</li>`); }
      else if (line.startsWith('>')) { closeAll(); out.push(`<blockquote>${inline(line.replace(/^>\s?/, ''))}</blockquote>`); }
      else { closeList(); flushTable(); para.push(line); }
    }
    closeAll();
    if (code) { out.push(`<pre><code data-lang="${esc(codeLang)}">${esc(code.join('\n'))}</code></pre>`); }
    return out;
  }

  /** The blocks of `src`, each one element's HTML, in order (a list's items with it): a streaming
   * answer's blocks before its last stay the same strings, so the chat draws again only those that
   * changed (chat.js `paintMd`). */
  function blocks(src) {
    const out = [];
    let list = null;
    for (const part of parts(src)) {
      if (list !== null) {
        list += part;
        if (part === '</ul>' || part === '</ol>') { out.push(list); list = null; }
      } else if (part === '<ul>' || part === '<ol>') { list = part; } else { out.push(part); }
    }
    return out;
  }

  const markdown = (src) => parts(src).join('');

  window.FaustianMarkdown = { esc, inline, linkify, markdown, blocks };
})();
