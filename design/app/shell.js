/* Pencere kabuğu: üst çubuk, ray, tuval, alt çekmece. Her ekran F.win({...}) ile çizilir. */
(function () {
  const { t, ic, k, btn, ib, st, av, esc, D, P, pct } = F;

  /** Sayfalar: ray gezinmesi. Kısayollar KLAVYE.md ile aynı. */
  const NAV = [
    { id: 'pano', icon: 'home', tr: 'Pano', en: 'Home', kbd: '⌃⌘1' },
    { id: 'bekleyenler', icon: 'inbox', tr: 'Bekleyenler', en: 'Waiting on you', kbd: '⌘I', attn: true },
    { id: 'ajanlar', icon: 'grid', tr: 'Ajanlar', en: 'Agents', kbd: '⌃⌘2' },
    { id: 'kod', icon: 'code', tr: 'Kod', en: 'Code', kbd: '⌃⌘3' },
    { id: 'inceleme', icon: 'diff', tr: 'İnceleme', en: 'Review', kbd: '⌃⌘4' },
    { id: 'projeler', icon: 'board', tr: 'Projeler', en: 'Projects', kbd: '⌃⌘5' },
    { id: 'isler', icon: 'clock', tr: 'İşler', en: 'Jobs', kbd: '⌃⌘6' },
    { id: 'onizleme', icon: 'globe', tr: 'Önizleme', en: 'Preview', kbd: '⌃⌘7' },
  ];

  function titlebar(o = {}) {
    const p = D.proj(o.project || 'kumbara');
    const phone = o.phone === false ? '' : o.phone || `<button type="button" class="btn ghost sm">${ic('phone', 'sm')}<span>${t('Telefon', 'Phone')}</span><span class="sr-only">${t('bağlı, yol', 'connected, route')}</span><span class="tag ok">Wi-Fi</span></button>`;
    return `<header class="titlebar" role="banner" aria-label="${t('Üst çubuk', 'Title bar')}" data-region="1">
      <div class="lights" aria-hidden="true"><i></i><i></i><i></i></div>
      ${o.bare ? '' : `<button type="button" class="proj ${p.c}" aria-haspopup="menu"><span class="mark" aria-hidden="true">${p.mark}</span><span class="sr-only">${t('Proje', 'Project')}:</span>${p.name}${ic('chev-d', 'sm tx-3')}</button>
      <span class="crumb">${ic('branch', 'sm')}<b>${o.branch || p.branch}</b>${o.crumb ? ` · ${o.crumb}` : ''}</span>`}
      ${o.bare ? '' : `<button type="button" class="cmdfield" aria-keyshortcuts="Meta+K">${ic('search', 'sm')}<span class="grow">${t('Ara, komut, ajana iş ver…', 'Search, command, give a task…')}</span>${k('⌘K')}</button>`}
      <div class="tb-right">
        ${o.bare ? (o.right || '') : `${o.right || ''}${phone}
        ${ib('bell', t('Bildirimler', 'Notifications') + (o.bell ? `, ${o.bell} ${t('yeni', 'new')}` : ''), { badge: o.bell, sm: false, kbd: '⌥⌘U', popup: 'dialog', expanded: F.bellOpen ? 'true' : 'false', on: !!F.bellOpen })}
        ${ib('gear', t('Ayarlar', 'Settings'), { kbd: '⌘,' })}`}
      </div>
    </header>`;
  }

  function chatRow(c, o = {}) {
    const lnCls = { wait: 'wait', q: 'wait', err: 'err', done: 'done', halt: 'halt', sub: 'sub', limit: 'limit' }[c.state] || '';
    const stateTxt = D.STATE_TEXT[c.state]();
    const end = [];
    if (c.flag) end.push(`<span class="flag" title="${t('Önemli', 'Important')}">${ic('flag', 'xs')}</span>`);
    if (c.state === 'wait' || c.state === 'q') end.push(`<span class="dot wait" aria-hidden="true"></span>`);
    else if (o.keys !== false && c.key) end.push(k(c.key));
    const extra = [c.line.indexOf(stateTxt) === 0 ? null : stateTxt, c.flag ? t('önemli', 'important') : null].filter(Boolean).join(', ');
    let s = `<li><button type="button" class="chatrow ${c.c}" ${o.current ? 'aria-current="true"' : ''} ${c.key ? `aria-keyshortcuts="${F.ks(c.key)}"` : ''}>
      ${av(c, 'sm')}<span class="nm">${c.name}</span><span class="end">${end.join('')}</span>
      <span class="ln ${lnCls}"><span class="sr-only">, </span>${c.line}${extra ? `<span class="sr-only">, ${extra}</span>` : ''}</span></button></li>`;
    if (c.subs && o.subs !== false) {
      const waiting = c.subs.filter(x => x.state === 'wait');
      s += `<li><button type="button" class="subs" aria-expanded="false">${ic('chev-r', 'xs')}${t(`${c.subs.length} alt ajan`, `${c.subs.length} sub-agents`)}${waiting.length ? ` · <span class="ink-ember">${t(`${waiting.length} seni bekliyor`, `${waiting.length} waiting`)}</span>` : ''}</button></li>`;
      // Seni bekleyen alt sohbet gizlenmez (plan/16).
      for (const w of waiting) s += `<li><button type="button" class="chatrow child ${w.c}"><span class="av xs ${w.c}" aria-hidden="true">${w.ini}</span><span class="nm">${w.name}<span class="sr-only">, ${D.STATE_TEXT.wait()}, ${t('alt ajan', 'sub-agent')}</span></span><span class="end"><span class="dot wait" aria-hidden="true"></span></span></button></li>`;
    }
    return s;
  }

  function rail(o = {}) {
    const active = o.active;
    const counts = Object.assign({ bekleyenler: 3, inceleme: 7 }, o.counts || {});
    if (o.mini) {
      return `<nav class="rail mini" aria-label="${t('Ray', 'Rail')}" data-region="2">
        ${ib('plus', t('Yeni ajan', 'New agent'), { kbd: '⌘N' })}
        ${NAV.map(n => `<button type="button" class="nav" ${n.id === active ? 'aria-current="page"' : ''} aria-label="${t(n.tr, n.en)}" title="${t(n.tr, n.en)}">${ic(n.icon)}</button>`).join('')}
        <div class="hr" style="width:32px;margin:6px 0"></div>
        <ul class="col" style="gap:2px">${D.CHATS.slice(0, 6).map(c => `<li><button type="button" class="chatrow" aria-label="${esc(c.ini + ', ' + F.stripTags(c.name) + ', ' + D.STATE_TEXT[c.state]())}">${av(c, 'sm')}</button></li>`).join('')}</ul>
      </nav>`;
    }
    const navs = NAV.map(n => {
      const cnt = counts[n.id];
      const badge = cnt ? `<span class="sr-only">, </span><span class="badge ${n.attn ? '' : 'quiet'}">${cnt}</span>` : '';
      return `<button type="button" class="nav ${n.attn && cnt ? 'attn' : ''}" ${n.id === active ? 'aria-current="page"' : ''} aria-keyshortcuts="${F.ks(n.kbd)}">${ic(n.icon)}<span>${t(n.tr, n.en)}</span><span class="end">${badge}</span></button>`;
    }).join('');
    let list = '';
    const chats = o.chats !== undefined ? o.chats : D.CHATS;
    if (o.listLoading) {
      list = `<div class="col gap-3" style="padding:12px 8px" role="status"><span class="sr-only">${t('Sohbetler yükleniyor', 'Loading chats')}</span>${[70, 55, 80, 60].map(w => `<div class="row" aria-hidden="true"><div class="skel" style="width:22px;height:22px;border-radius:6px"></div><div class="col gap-1 grow">${F.skel(w + '%')}${F.skel(w - 20 + '%')}</div></div>`).join('')}</div>`;
    } else if (!chats.length) {
      list = `<div class="rail-h">${t('Sohbetler', 'Chats')}</div><p class="t-meta tx-2" style="padding:4px 8px 0">${o.emptyText || t('Henüz sohbet yok. ⌘N ile ilk ajanı başlat.', 'No chats yet. Press ⌘N to start your first agent.')}</p>`;
    } else {
      const starred = chats.filter(c => c.star);
      const groups = {};
      for (const c of chats) if (!c.star) (groups[c.proj] = groups[c.proj] || []).push(c);
      const sortFlag = arr => arr.slice().sort((a, b) => (b.flag ? 1 : 0) - (a.flag ? 1 : 0));
      if (starred.length) list += `<div class="rail-h">${ic('star', 'xs star')}${t('Takipte', 'Following')}</div><ul class="col" style="gap:1px">${starred.map(c => chatRow(c, { current: c.id === o.current })).join('')}</ul>`;
      for (const [pid, arr] of Object.entries(groups)) {
        const p = D.proj(pid);
        list += `<div class="rail-h"><span>${p.name}</span><span class="tx-3">· ${arr.length}</span><span class="end">${ib('plus', t(`${p.name} projesinde yeni ajan`, `New agent in ${p.name}`), { sm: true })}</span></div><ul class="col" style="gap:1px">${sortFlag(arr).map(c => chatRow(c, { current: c.id === o.current, keys: o.keys })).join('')}</ul>`;
      }
    }
    const foot = o.foot !== undefined ? o.foot : `<div class="rail-foot">
      <button type="button" class="usage"><span class="sr-only">${t('Hesaplar, 5 saatlik kullanım:', 'Accounts, 5-hour usage:')}</span>${ic('user', 'sm')}<span class="ell">${D.ACCOUNTS[0].name}</span><span class="num">${pct(62)}</span><span class="meter ok"><i style="width:62%"></i></span>${ic('user', 'sm')}<span class="ell">${D.ACCOUNTS[2].name}</span><span class="num ink-ember">${pct(91)}</span><span class="meter hi"><i style="width:91%"></i></span></button>
      <div class="row t-meta tx-2">${ic('wifi', 'sm')}<span>${t('2 bilgisayar · hub hazır', '2 computers · hub ready')}</span><span class="ml-auto num">212 MB</span></div>
    </div>`;
    return `<nav class="rail" aria-label="${t('Ray', 'Rail')}" data-region="2">
      <div class="rail-top">${btn(t('Yeni ajan', 'New agent'), { icon: 'plus', kbd: '⌘N' })}${ib('search', t('Sohbetlerde ara', 'Search chats'), { kbd: '⌥⌘J' })}</div>
      ${navs}
      <div class="rail-list">${list}</div>
      ${foot}
    </nav>`;
  }

  /** Pencere. o: {title(bar), rail:{...}|false, body, overlay, drawer, railSide} */
  function win(o) {
    const side = o.railSide || P.rail;
    const railHtml = o.rail === false ? '' : rail(Object.assign({ mini: side === 'mini' }, o.rail));
    const bodyCls = o.rail === false ? 'no-rail' : side === 'right' ? 'rail-right' : side === 'hidden' ? 'rail-hidden' : side === 'mini' ? 'rail-mini' : '';
    // Kip (aria-modal) açıksa arkadaki her şey etkisiz: inert (odak almaz, ekran okuyucuya görünmez). Adalar donuk görüntüdür.
    const modal = /aria-modal="true"/.test(o.overlay || '');
    const tb = titlebar(o.titlebar || {});
    return `<div class="win">
      ${modal ? tb.replace(/^(\s*<header )/, '$1inert ') : tb}
      <div class="win-body ${bodyCls}"${modal ? ' inert' : ''}>
        ${side === 'hidden' || side === 'right' ? '' : railHtml}
        <main class="canvas" aria-label="${o.mainLabel || t('Tuval', 'Canvas')}" data-region="3">
          ${o.bar ? canvasBar(o.bar) : ''}
          <div class="canvas-body">${o.body || ''}</div>
          ${o.drawer || ''}
        </main>
        ${side === 'right' ? railHtml : ''}
      </div>
      ${o.overlay || ''}
    </div>`;
  }

  function canvasBar(b) {
    return `<div class="canvas-bar"><h1 class="title t-ui">${b.title}</h1>${b.meta ? `<span class="meta">${b.meta}</span>` : ''}<span class="grow"></span>${b.right || ''}</div>`;
  }

  /** Başlık çipleri (s928ih): bağlamın doluluğu, kimlerle konuşabildiği, kimin başlattığı. Başlık satırında, durumdan sonra,
   *  eylemlerden önce durur; başlık tek satır kalır, çip gelince sohbet aşağı kaymaz. Yer azalınca önce hesap · model yazısı,
   *  sonra çipler kısalır (…); en kısa hâlleri de sığmazsa "+N" düğmesine katlanırlar (fitHeadChips). Ad ve eylemler kırpılmaz.
   *  Söyledikleri her durumda adın açıklamasıdır (aria-describedby); katlıyken "+N" düğmesi klavyeyle ulaşılır, adı ve ipucu
   *  hepsini sayar. chips: [{ text, title?, button?, popup?, expanded?, cls? }] (cls 'whole': hiç kısalmaz, sığmazsa katlanır). Döner: [çipler, adın açıklaması, açıklamanın kimliği]. */
  function headChips(a, chips) {
    if (!chips || !chips.length) return ['', '', ''];
    const id = `hc-${a.id}`;
    const words = chips.map(c => F.stripTags(c.text));
    const one = c => {
      const tip = c.title || F.stripTags(c.text);
      const cls = c.cls ? ` ${c.cls}` : '';
      return c.button
        ? `<button type="button" class="chip link${cls}" title="${esc(tip)}"${c.popup ? ` aria-haspopup="${c.popup}"` : ''}${c.expanded !== undefined ? ` aria-expanded="${c.expanded}"` : ''}><span class="ell">${c.text}</span></button>`
        : `<span class="chip${cls}" title="${esc(tip)}"><span class="ell">${c.text}</span></span>`;
    };
    const more = `<button type="button" class="chip link hc-more" aria-haspopup="menu" title="${esc(words.join('\n'))}" hidden>+${chips.length}<span class="sr-only"> ${esc(`${t('sohbet bilgisi', 'chat details')}: ${words.join(', ')}`)}</span></button>`;
    return [`<span class="hchips">${chips.map(one).join('')}${more}</span>`, `<span class="sr-only" id="${id}">${esc(words.join(', '))}</span>`, id];
  }

  /** Başlıktaki çipler sığmıyorsa "+N"e katlanır: önce açık hâliyle ölçülür, başlık taşıyorsa katlanır; "+N" de sığmıyorsa
   *  (başlık çipsiz de taşıyor) o da gizlenir. Çizimden sonra,
   *  yazı tipi gelince ve başlığın boyu değişince (olaylarla; zamanlayıcı yok). Uygulamadaki karşılığı assets/shell/team.js. */
  function fitHeadChips(root) {
    const heads = [...root.querySelectorAll('.pane-head')].filter(h => h.querySelector(':scope > .hchips'));
    const fit = () => {
      for (const h of heads) {
        const box = h.querySelector(':scope > .hchips');
        const more = box.querySelector('.hc-more');
        const over = () => box.scrollWidth > box.clientWidth + 1 || h.scrollWidth > h.clientWidth + 1;
        // 0: açık; 1: "+N"; 2: hiçbiri (başlık çipsiz de taşıyorsa; söyledikleri adın açıklamasında kalır).
        const set = n => { for (const c of box.children) c.hidden = n === 2 || (c === more) !== (n === 1); };
        set(0);
        if (over()) { set(1); if (over()) set(2); }
      }
    };
    fit();
    if (!heads.length) return;
    const ro = new ResizeObserver(fit);
    for (const h of heads) ro.observe(h);
    if (document.fonts) document.fonts.addEventListener('loadingdone', fit);
  }

  /** Bölme başlığı + gövde. a: sohbet; o: {focused, attn, body, compact, actions, chips} */
  function chatPane(a, o = {}) {
    const meta = [a.accName, o.showModel === false ? null : a.model].filter(Boolean).join(' · ');
    const stTxt = o.stText || D.STATE_TEXT[a.state]();
    const [chips, said, saidId] = headChips(a, o.chips);
    return `<section class="pane ${a.c} ${o.focused ? 'focused' : ''} ${o.attn ? 'attn' : ''}" aria-label="${t('Sohbet', 'Chat')}: ${esc(F.stripTags(a.name))}" ${o.style ? `style="${o.style}"` : ''}>
      <div class="pane-head">${av(a, 'sm')}<h2 class="nm t-ui"${saidId ? ` aria-describedby="${saidId}"` : ''}>${a.name}</h2>${said}<span class="meta"><span class="ell">${meta}</span>${a.wt && o.wt !== false ? `<span class="wt" title="worktree">${ic('branch', 'xs')}<span class="ell">${a.wt}</span></span>` : ''}</span>
        ${st(a.state, stTxt)}${chips}
        <span class="acts">${o.actions !== undefined ? o.actions : `${ib('expand', t('Odakta aç', 'Open in focus'), { sm: true, kbd: '⌘⇧↵' })}${ib('more', t('Sohbet menüsü', 'Chat menu'), { sm: true, popup: 'menu' })}`}</span></div>
      <div class="pane-body">${o.body || ''}</div>
    </section>`;
  }

  /** Yazma kutusu: model ve kip seçicileri görünür (seçici ilkesi). */
  function composer(a, o = {}) {
    const ph = o.ph || (a && a.state === 'run' ? t('Ajana yaz… (çalışırken yazdığın sıraya girer)', 'Message the agent… (queued while it works)') : t('Ajana yaz…', 'Message the agent…'));
    const label = t('Mesaj', 'Message') + (a ? ` · ${F.stripTags(a.name)}` : '');
    return `<div class="composer ${o.sm ? 'sm' : ''} ${o.focus ? 'focus' : ''} ${o.ro ? 'ro' : ''}">
      <div role="textbox" aria-multiline="true" tabindex="0" aria-label="${esc(label)}" ${o.ro ? 'aria-readonly="true"' : ''} class="ph">${o.ro ? `${ic('wifi', 'sm')} ${o.roText || t('Bağlantı yok · yeniden bağlanınca yazabilirsin', 'Offline · you can type once reconnected')}` : ph}</div>
      ${o.sm ? '' : `<div class="bar">${ib('clip', t('Dosya ekle', 'Attach file'), { sm: true })}${ib('at', t('Dosya ya da sembol an', 'Mention a file or symbol'), { sm: true })}
        ${a ? `<button type="button" class="pick" aria-haspopup="listbox">${ic('brain', 'xs')}<span class="sr-only">${t('Model', 'Model')}:</span><b>${a.model}</b></button>
        <button type="button" class="pick" aria-haspopup="listbox">${t('efor', 'effort')} <b>${a.effort}</b></button>
        <button type="button" class="pick" aria-haspopup="listbox">${ic('shield', 'xs')}<span class="sr-only">${t('Kip', 'Mode')}:</span><b>${o.mode || t('düzenlemeleri onayla', 'ask before edits')}</b></button>` : ''}
        <button type="button" class="send" aria-label="${t('Gönder', 'Send')}" aria-keyshortcuts="Enter" ${o.ro || !o.text ? 'aria-disabled="true"' : ''}>${ic('send', 'sm')}</button></div>`}
    </div>`;
  }

  /** Sağ altta tost yığını. */
  function toast(o) {
    return `<div class="toast" role="status" aria-live="polite">${o.icon}<div class="col gap-1"><b>${o.title}</b><span class="t-meta tx-2">${o.text}</span>${o.acts ? `<div class="row" style="margin-top:6px">${o.acts}</div>` : ''}</div></div>`;
  }

  Object.assign(F, { NAV, titlebar, rail, chatRow, win, canvasBar, chatPane, fitHeadChips, composer, toast });
})();
