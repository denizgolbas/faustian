// A chat's files and the folders of a new agent: what the computer's answers become, and how a
// file is drawn (text in lines, Markdown, a picture, a table, or the reason it is not shown).
import { render, screen } from '@testing-library/react-native';
import { FileBody } from '../FileBody';
import { cardsOf, fileView, foldersOf } from '../model';

test('the list keeps files with a path, and where each came from', () => {
  const cards = cardsOf({ chat: {}, files: [{ path: '/p/README.md', name: 'README.md', where: '~/p', kind: 'markdown', source: 'chat' }, { name: 'no path' }, null, { path: '/p/a.png', kind: 'image', source: 'recent' }] });
  expect(cards).toEqual([
    { path: '/p/README.md', name: 'README.md', where: '~/p', kind: 'markdown', source: 'chat' },
    { path: '/p/a.png', name: 'a.png', where: '', kind: 'image', source: 'recent' },
  ]);
  expect(cardsOf(null)).toEqual([]);
});

test('a file\'s content by kind', () => {
  expect(fileView({ ok: true, data: { kind: 'text', name: 'a.ts', text: 'one\ntwo', cut: { shown: 2048, total: 4096 } } })).toEqual({ kind: 'text', name: 'a.ts', lines: ['one', 'two'], cut: { shown: 2048, total: 4096 } });
  expect(fileView({ ok: true, data: { kind: 'markdown', name: 'a.md', text: '# Hi' } })).toMatchObject({ kind: 'markdown', text: '# Hi' });
  expect(fileView({ ok: true, data: { kind: 'html', name: 'a.html', text: '<script>alert(1)</script>' } })).toMatchObject({ kind: 'text', lines: ['<script>alert(1)</script>'] });
  expect(fileView({ ok: true, data: { kind: 'image', name: 'a.png', mime: 'image/png', data: 'AAAA' } })).toEqual({ kind: 'image', name: 'a.png', uri: 'data:image/png;base64,AAAA' });
  // An SVG is a program for a web view: it is not drawn.
  expect(fileView({ ok: true, data: { kind: 'image', name: 'a.svg', mime: 'image/svg+xml', data: 'AAAA' } })).toMatchObject({ kind: 'message', why: 'binary' });
  expect(fileView({ ok: true, data: { kind: 'table', name: 'a.csv', table: { sheets: [{ name: 'Data', total: 9, rows: [['a', 1], [null, 'b']] }] } } })).toEqual({ kind: 'table', name: 'a.csv', sheets: [{ name: 'Data', total: 9, rows: [['a', '1'], ['', 'b']] }] });
  expect(fileView({ ok: true, data: { kind: 'pdf', name: 'a.pdf', data: 'AAAA' } })).toMatchObject({ kind: 'message', why: 'pdf' });
  expect(fileView({ ok: true, data: { kind: 'tooBig', name: 'big.png', limit: 8 * 1048576 } })).toEqual({ kind: 'message', name: 'big.png', why: 'tooBig', limit: 8 * 1048576 });
  expect(fileView({ ok: true, data: { kind: 'binary', name: 'a.bin' } })).toMatchObject({ kind: 'message', why: 'binary' });
});

test('a refusal says why; anything else is "could not be opened"', () => {
  expect(fileView({ ok: false, error: 'denied', code: 'denied' }, '.env')).toEqual({ kind: 'message', name: '.env', why: 'denied' });
  expect(fileView({ ok: false, error: 'outside', code: 'outside' })).toMatchObject({ why: 'outside' });
  expect(fileView({ ok: false, error: 'offline' })).toMatchObject({ why: 'offline' });
  expect(fileView({ ok: false, error: 'ENOENT: something' })).toMatchObject({ why: 'other' });
});

test('the folders of a new agent', () => {
  expect(foldersOf({ path: '/Users/me', display: '~', parent: '/Users', folders: [{ name: 'shop', path: '/Users/me/shop' }, { name: 'bad' }], projects: [{ name: 'shop', path: '/Users/me/shop', display: '~/shop' }] })).toEqual({
    path: '/Users/me', display: '~', parent: '/Users', folders: [{ name: 'shop', path: '/Users/me/shop' }], projects: [{ name: 'shop', path: '/Users/me/shop', display: '~/shop' }],
  });
  expect(foldersOf({ path: '/', folders: [] })).toMatchObject({ parent: null, display: '/', projects: [] });
  expect(foldersOf('no')).toBeNull();
});

test('drawn: text with line numbers, Markdown, a table, a picture, a reason', async () => {
  await render(<FileBody view={{ kind: 'text', name: 'a.ts', lines: ['const a = 1;', '', 'export default a;'], cut: { shown: 2048, total: 4096 } }} />);
  expect(screen.getByText('const a = 1;')).toBeTruthy();
  expect(screen.getByText('3')).toBeTruthy();
  expect(screen.getByText('Showing the first 2 KB of 4 KB.')).toBeTruthy();

  await render(<FileBody view={{ kind: 'markdown', name: 'a.md', text: '# Shop\n\nA **dark** mode.' }} />);
  expect(screen.getByText('Shop')).toBeTruthy();
  expect(screen.getByText('dark')).toBeTruthy();

  await render(<FileBody view={{ kind: 'table', name: 'a.csv', sheets: [{ name: 'Data', total: 40, rows: [['Item', 'Price'], ['Lamp', '240']] }] }} />);
  expect(screen.getByText('Lamp')).toBeTruthy();
  expect(screen.getByText('Showing 2 of 40 rows.')).toBeTruthy();

  await render(<FileBody view={{ kind: 'image', name: 'logo.png', uri: 'data:image/png;base64,AAAA' }} />);
  expect(screen.getByLabelText('logo.png')).toBeTruthy();

  await render(<FileBody view={{ kind: 'message', name: 'big.png', why: 'tooBig', limit: 8 * 1048576 }} />);
  expect(screen.getByText('This file is too large for the phone (8 MB at most).')).toBeTruthy();
  await render(<FileBody view={{ kind: 'message', name: '.env', why: 'denied' }} />);
  expect(screen.getByText(/never shown on the phone/)).toBeTruthy();
});
