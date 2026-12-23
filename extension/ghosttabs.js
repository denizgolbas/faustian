// Chat tabs the editor brought back but never filled.
//
// The editor keeps a window's tabs and brings them back when it starts, but it fills a web view
// tab only when the tab is first shown: the tab in front is given to Faustian at once
// (restoreChats in extension.js), the ones behind it stay empty shells with their old titles.
// Faustian brings its chats back itself from its own list (restoreOpenChats), each in a new tab,
// so every shell is a second tab of a chat that is open already: clicking it handed it to
// Faustian, which found the chat open and closed the tab. These are found here, to be closed
// before the user sees them.

/**
 * The shells among the editor's tabs. `groups`: the editor's tab groups ({ viewColumn, tabs }).
 * `isChat(tab)`: the tab is a chat's. `filled`: the tabs Faustian has a chat in, as
 * { column, title }. A tab in front of its group is filled or about to be; a tab behind that
 * matches no filled tab's place and title is a shell.
 */
function ghosts(groups, isChat, filled) {
  const left = (filled || []).map((f) => `${f.column}\n${f.title}`);
  const out = [];
  for (const g of groups || []) {
    for (const tab of g.tabs || []) {
      if (!isChat(tab) || tab.isActive) { continue; }
      // One filled tab accounts for one tab of its title: two chats can share a title.
      const at = left.indexOf(`${g.viewColumn}\n${tab.label}`);
      if (at >= 0) { left.splice(at, 1); continue; }
      out.push(tab);
    }
  }
  return out;
}

module.exports = { ghosts };
