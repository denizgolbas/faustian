// The timeline drawn from a chat with every item kind (fixtures/all-kinds.json, the shapes
// session.js makes), in English: what shows, what opens, and what the buttons send.
import { fireEvent, render, screen } from '@testing-library/react-native';
import fixture from '../fixtures/all-kinds.json';
import { apply, diffBox, EMPTY, itemsOf, waitingPermission, wordsFor } from '../model';
import { ItemView, PermissionCard, Tail } from '../Timeline';

const w = wordsFor('en');
const chat = apply(EMPTY, fixture);
const item = (id: string) => chat.items.get(id)!;
const draw = (id: string, onDecide?: (i: string, o: string) => void) => render(<ItemView item={item(id)} w={w} locale="en-GB" onDecide={onDecide} />);

test('every kind of the fixture draws without failing', async () => {
  for (const it of itemsOf(chat)) { await render(<ItemView item={it} w={w} locale="en-GB" />); }
});

test('messages: the user\'s text, the agent\'s Markdown', async () => {
  await draw('i1');
  expect(screen.getByText('Add a dark mode toggle to the settings page, and keep the choice.')).toBeTruthy();
  await draw('i11');
  // In the text and in the table.
  expect(screen.getAllByText('Settings.tsx')).toHaveLength(2);
  expect(screen.getByText('checkbox')).toBeTruthy();
  expect(screen.getByText('const [dark, setDark] = useState(false);')).toBeTruthy();
  expect(screen.getByText('toggle')).toBeTruthy();
});

test('tool calls: verb and target; a command opens to its input and output; an edit to its diff', async () => {
  await draw('i4');
  expect(screen.getByText('Read')).toBeTruthy();
  expect(screen.getByText('…/src/Settings.tsx')).toBeTruthy();
  await draw('i6');
  expect(screen.getByText(w.failed)).toBeTruthy();
  expect(screen.queryByText(/Tests: 1 failed/)).toBeNull();
  await fireEvent.press(screen.getByText('Run the settings tests'));
  expect(screen.getByText(/Tests: 1 failed/)).toBeTruthy();
  await draw('i5');
  await fireEvent.press(screen.getByText(w.vEdit));
  expect(screen.getByText('Settings.tsx')).toBeTruthy();
  const box = diffBox(item('i5').diffs[0]);
  expect(box.added).toBeGreaterThan(0);
  expect(screen.getByText(`+${box.added}`)).toBeTruthy();
  expect(screen.getByText(`−${box.removed}`)).toBeTruthy();
  expect(screen.getByText('+ import { useState } from \'react\';')).toBeTruthy();
});

test('a thought, the plan, a subagent, MCP, sign-in and compaction', async () => {
  await draw('i2');
  expect(screen.queryByText(/localStorage/)).toBeNull();
  await fireEvent.press(screen.getByText('Thought'));
  expect(screen.getByText(/localStorage/)).toBeTruthy();
  await draw('i3');
  expect(screen.getByText('✓ Add the toggle')).toBeTruthy();
  expect(screen.getByText('○ Run the tests')).toBeTruthy();
  await draw('i7');
  await fireEvent.press(screen.getByText('Find where the theme is read'));
  expect(screen.getByText('Find every place that reads the colour theme.')).toBeTruthy();
  expect(screen.getByText('two')).toBeTruthy();
  await draw('i8');
  expect(screen.getByText(/2 MCP servers/)).toBeTruthy();
  // The app never signs in: it says where to.
  await draw('i9');
  expect(screen.getByText(/Sign in on your computer/)).toBeTruthy();
  await draw('i10');
  expect(screen.getByText('Conversation compacted')).toBeTruthy();
});

test('the waiting permission: the question, the command, its buttons send the option chosen; a decided one shows its decision', async () => {
  expect(waitingPermission(chat)!.id).toBe('i13');
  const decided: [string, string][] = [];
  await render(<PermissionCard big item={item('i13')} w={w} onDecide={(i, o) => decided.push([i, o])} />);
  // The device's language here is English: the known kinds of options take the app's words.
  expect(screen.getByText('Run this command?')).toBeTruthy();
  expect(screen.getByText('npm install --save zustand')).toBeTruthy();
  await fireEvent.press(screen.getByText('Always'));
  await fireEvent.press(screen.getByText('Deny'));
  expect(decided).toEqual([['i13', 'always'], ['i13', 'deny']]);
  await render(<PermissionCard item={{ ...item('i13'), decision: 'Allow' }} w={w} />);
  expect(screen.getByText('· Decision: Allow')).toBeTruthy();
  expect(screen.queryByText('Deny')).toBeNull();
});

test('under the last item: waiting for you, or a new chat\'s first words', async () => {
  await render(<Tail meta={chat.meta} items={itemsOf(chat)} w={w} />);
  expect(screen.getByText(/Deli Recep is waiting for you/)).toBeTruthy();
  await render(<Tail meta={{ ...chat.meta!, state: 'idle' }} items={[]} w={w} />);
  expect(screen.getByText(/Claude Code · Work is ready/)).toBeTruthy();
});

test('a step\'s file opens in the viewer when the chat shows files', async () => {
  const opened: string[] = [];
  await render(<ItemView item={item('i4')} w={w} locale="en-GB" onOpenFile={(p) => opened.push(p)} />);
  await fireEvent.press(screen.getByText('…/src/Settings.tsx'));
  expect(opened).toHaveLength(1);
  expect(opened[0]).toMatch(/src\/Settings\.tsx$/);
});
