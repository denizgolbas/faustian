// Markdown → HTML: small, and tolerant of text that is still streaming in. Shared by the chat and
// the preview panel as `window.FaustianMarkdown`.
(function () {
  const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

  /** Inline formats: code, bold, italic, link. */
  function inline(s) {
    return esc(s)
      .replace(/`([^`]+)`/g, '<code>$1</code>')
      .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>')
      .replace(/(^|[^*\w])\*([^*\s][^*]*)\*(?![*\w])/g, '$1<i>$2</i>')
      .replace(/\[([^\]]+)\]\((https?:[^)\s]+)\)/g, '<a href="$2">$1</a>')
      // Links to local files open in the editor instead of leaving it.
      .replace(/\[([^\]]+)\]\(file:\/\/(\/[^)\s]+)\)/g, (all, text, file) => `<a class="path" data-act="file" data-path="${decodeURIComponent(file)}">${text}</a>`);
  }

  /** Converts blocks: heading, list, code block, table, quote, paragraph. */
  function markdown(src) {
    const out = [];
    let para = [], list = null, code = null, codeLang = '', table = [];
    const flushPara = () => { if (para.length) { out.push(`<p>${inline(para.join(' '))}</p>`); para = []; } };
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
    return out.join('');
  }

  window.FaustianMarkdown = { esc, inline, markdown };
})();
