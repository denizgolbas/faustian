// An agent's Markdown read into blocks and runs.
import { openable, parse } from '../mdparse';

test('headings, paragraphs with emphasis, code and links', () => {
  const md = '# Plan\n\nWe **add** a *toggle* in `Settings.tsx`, see [docs](https://example.com).\n\n```ts\nconst a = 1 < 2;\n```';
  expect(parse(md)).toEqual([
    { t: 'heading', depth: 1, children: [{ t: 'text', text: 'Plan' }] },
    { t: 'paragraph', children: [
      { t: 'text', text: 'We ' }, { t: 'strong', children: [{ t: 'text', text: 'add' }] }, { t: 'text', text: ' a ' },
      { t: 'em', children: [{ t: 'text', text: 'toggle' }] }, { t: 'text', text: ' in ' }, { t: 'code', text: 'Settings.tsx' },
      { t: 'text', text: ', see ' }, { t: 'link', href: 'https://example.com', children: [{ t: 'text', text: 'docs' }] }, { t: 'text', text: '.' },
    ] },
    { t: 'code', lang: 'ts', text: 'const a = 1 < 2;' },
  ]);
});

test('lists, tasks, quotes, tables and rules', () => {
  const blocks = parse('1. one\n2. **two**\n\n- [x] done\n- [ ] not\n\n> said\n\n| a | b |\n|---|---|\n| 1 | `2` |\n\n---');
  expect(blocks.map((b) => b.t)).toEqual(['list', 'list', 'quote', 'table', 'hr']);
  const [ol, tasks, , table] = blocks as any[];
  expect(ol).toMatchObject({ ordered: true, start: 1 });
  expect(ol.items[1].blocks[0].children[0]).toEqual({ t: 'strong', children: [{ t: 'text', text: 'two' }] });
  expect(tasks.items.map((i: any) => i.task)).toEqual([true, false]);
  expect(table.header).toHaveLength(2);
  expect(table.rows[0][1]).toEqual([{ t: 'code', text: '2' }]);
});

test('characters come through as they are; HTML stays text', () => {
  expect(parse('a & b < c "d" \'e\'')).toEqual([{ t: 'paragraph', children: [{ t: 'text', text: 'a & b < c "d" \'e\'' }] }]);
  expect(parse('<script>alert(1)</script>')[0]).toEqual({ t: 'paragraph', children: [{ t: 'text', text: '<script>alert(1)</script>' }] });
  expect(openable('https://x.org')).toBe(true);
  expect(openable('javascript:alert(1)')).toBe(false);
  expect(openable('file:///etc/passwd')).toBe(false);
});
