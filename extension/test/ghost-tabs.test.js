// Chat tabs the editor brought back but never filled (ghosttabs.js): which tabs are closed at
// start, and which are left alone.
// Run: node test/ghost-tabs.test.js
const { ghosts } = require('../ghosttabs');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : JSON.stringify(extra)); };

const chat = (label, isActive = false) => ({ label, isActive, chat: true });
const file = (label, isActive = false) => ({ label, isActive, chat: false });
const isChat = (tab) => tab.chat;
const names = (tabs) => tabs.map((x) => x.label);

// The window as the editor brings it back: the chat in front is filled, the ones behind are shells.
const front = chat('Fix the tests', true);
const groups = [{ viewColumn: 1, tabs: [chat('Old chat'), front, chat('Another old chat'), file('notes.md')] }];
check('the chat tabs behind the one in front are shells', names(ghosts(groups, isChat, [{ column: 1, title: 'Fix the tests' }])).join() === 'Old chat,Another old chat', names(ghosts(groups, isChat, [])));
check('the tab in front is left, also before Faustian has filled it', !ghosts(groups, isChat, []).includes(front));
check('a tab that is not a chat is never one', !names(ghosts(groups, isChat, [])).includes('notes.md'));

// A chat Faustian filled and that is no longer in front (the user moved on within the first seconds).
const moved = [{ viewColumn: 1, tabs: [chat('Filled chat'), chat('Shell'), chat('Now in front', true)] }];
check('a filled tab behind is left, by its place and title', names(ghosts(moved, isChat, [{ column: 1, title: 'Filled chat' }, { column: 1, title: 'Now in front' }])).join() === 'Shell', names(ghosts(moved, isChat, [{ column: 1, title: 'Filled chat' }])));

// Two tabs with one title: one filled chat accounts for one of them only.
const twins = [{ viewColumn: 1, tabs: [chat('Same'), chat('Same'), chat('Front', true)] }];
check('of two tabs with one title, one filled chat keeps one', ghosts(twins, isChat, [{ column: 1, title: 'Same' }]).length === 1);
check('...and two keep both', ghosts(twins, isChat, [{ column: 1, title: 'Same' }, { column: 1, title: 'Same' }]).length === 0);

// Groups side by side: a title filled in one group says nothing about the other.
const split = [{ viewColumn: 1, tabs: [chat('A', true), chat('B')] }, { viewColumn: 2, tabs: [chat('B'), chat('C', true)] }];
const found = ghosts(split, isChat, [{ column: 2, title: 'B' }]);
check('a filled tab counts in its own group only', found.length === 1 && found[0] === split[0].tabs[1], names(found));

check('nothing to look at gives nothing', ghosts([], isChat, []).length === 0 && ghosts(undefined, isChat, undefined).length === 0 && ghosts([{ viewColumn: 1 }], isChat, []).length === 0);

console.log(`\nghost tabs: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
