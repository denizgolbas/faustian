// The browser operations of Faustian Link: an agent inside Faustian opens web pages in its own chat's
// preview (a browser card, see previewbrowser.js) and reads, photographs and uses them. They reuse
// the editor's own agent browser (VS Code's integrated browser and its Playwright service): the
// pages live in an agent session of their own for each chat, in memory only, never the user's
// browser session, so the user's sign-ins and cookies are never there. The card shows that the agent
// is using it, and the user can stop the agent's control at any time.
//
// Only agents inside Faustian have them (the `browser` grant is an agent's only; outside clients and
// the terminal have no chat to show pages in), and only while faustian.browser.agents is on
// (`mayBrowse`); the window checks the setting again at every call (agentbrowser.js).

const page = { type: 'string', required: true, maxLength: 64, description: 'The page: its id from open_browser_page or list_browser_pages.' };
const ref = { type: 'string', maxLength: 200, description: 'The element\'s ref, from the page\'s outline (read_page).' };
const selector = { type: 'string', maxLength: 2000, description: 'A Playwright selector for the element, when it has no ref.' };
const element = { type: 'string', maxLength: 300, description: 'What the element is, in a few words ("search box", "Sign in button").' };

function linkRows() {
  const op = (name, tool, description, args, extra = {}) => ({ name, tool, grant: 'browser', agentsIf: 'mayBrowse', description, args, ...extra });
  return [
    op('browser.open', 'open_browser_page',
      'Opens a web page in your chat\'s preview, in a browser card of its own that the user sees. Only http and https addresses (localhost and this computer\'s dev servers work). Your pages use a browser session of their own, for your chat only and kept in memory: the user\'s sign-ins and cookies are never there. Returns the page id for the other browser tools, and the page\'s outline (its accessibility snapshot, with refs for click_element and type_in_page). A page of yours already showing the address is used again, unless newPage. The user may take a page back from you at any time.',
      {
        url: { type: 'string', required: true, maxLength: 4096, description: 'The address: http or https.' },
        newPage: { type: 'boolean', description: 'Open a new card even when one of yours shows this address (false by default).' },
      }),
    op('browser.list', 'list_browser_pages', 'Your pages in your chat\'s preview: id, address, title, and whether you still control each.', {}, { readOnly: true }),
    op('browser.navigate', 'navigate_page', 'Goes to an address in one of your pages, or back, forward, or reloads it; returns the page\'s outline after.',
      {
        page,
        type: { type: 'string', description: 'url (by default; needs url), back, forward or reload.' },
        url: { type: 'string', maxLength: 4096, description: 'The address (http or https), for type url.' },
      }),
    op('browser.read', 'read_page', 'Reads one of your pages: its outline (the accessibility snapshot, with refs for click_element and type_in_page; better than a screenshot), or its visible text.',
      {
        page,
        mode: { type: 'string', description: 'outline (by default) or text.' },
      }, { readOnly: true }),
    op('browser.screenshot', 'screenshot_page', 'A picture of one of your pages (JPEG), as the page shows now. To act on the page, use read_page for refs.',
      {
        page,
        fullPage: { type: 'boolean', description: 'The whole page instead of what fits in its area (false by default).' },
      }, { readOnly: true }),
    op('browser.click', 'click_element', 'Clicks an element of one of your pages; returns the page\'s outline after.',
      {
        page, ref, selector, element,
        dblClick: { type: 'boolean', description: 'A double click (false by default).' },
        button: { type: 'string', description: 'left (by default), right or middle.' },
      }),
    op('browser.type', 'type_in_page', 'Types text into one of your pages (into an element by ref or selector, or where the focus is), or presses a key ("Enter", "Tab", "Control+a"); returns the page\'s outline after.',
      {
        page, ref, selector, element,
        text: { type: 'string', maxLength: 100000, description: 'The text to type; one of text or key is needed.' },
        key: { type: 'string', maxLength: 100, description: 'A key or key combination to press instead.' },
        submit: { type: 'boolean', description: 'Press Enter after the text (false by default).' },
      }),
    op('browser.close', 'close_browser_page', 'Closes one of your pages and its card.', { page }),
  ];
}

module.exports = { linkRows };
