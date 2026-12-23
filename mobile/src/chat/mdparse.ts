// An agent's Markdown as a small tree of blocks and inline runs, drawn with native text
// (Markdown.tsx). `marked` only reads it; nothing is turned into HTML, and raw HTML stays text.
import { Lexer, type Token, type Tokens } from 'marked';

export type Inline =
  | { t: 'text'; text: string }
  | { t: 'strong' | 'em' | 'del'; children: Inline[] }
  | { t: 'code'; text: string }
  | { t: 'link'; href: string; children: Inline[] }
  | { t: 'br' };

export type Block =
  | { t: 'heading'; depth: number; children: Inline[] }
  | { t: 'paragraph'; children: Inline[] }
  | { t: 'code'; lang: string; text: string }
  | { t: 'list'; ordered: boolean; start: number; items: { task: boolean | null; blocks: Block[] }[] }
  | { t: 'quote'; blocks: Block[] }
  | { t: 'table'; header: Inline[][]; rows: Inline[][][] }
  | { t: 'hr' };

/** Longest text read; the rest is cut, as the chat screen cuts long boxes. */
const MAX = 60000;

export function parse(text: string): Block[] {
  let tokens: Token[];
  try { tokens = new Lexer({ gfm: true, breaks: false }).lex(String(text || '').slice(0, MAX)); } catch { return [{ t: 'paragraph', children: [{ t: 'text', text: String(text || '') }] }]; }
  return blocks(tokens);
}

function blocks(tokens: Token[]): Block[] {
  const out: Block[] = [];
  for (const tok of tokens) {
    switch (tok.type) {
      case 'space': break;
      case 'heading': out.push({ t: 'heading', depth: (tok as Tokens.Heading).depth, children: inline((tok as Tokens.Heading).tokens) }); break;
      case 'paragraph': out.push({ t: 'paragraph', children: inline((tok as Tokens.Paragraph).tokens) }); break;
      case 'text': {
        // A tight list item's text: inline runs, which may hold more than one line.
        const tt = tok as Tokens.Text;
        out.push({ t: 'paragraph', children: tt.tokens ? inline(tt.tokens) : [{ t: 'text', text: tt.text }] });
        break;
      }
      case 'code': out.push({ t: 'code', lang: String((tok as Tokens.Code).lang || '').split(/\s/)[0], text: (tok as Tokens.Code).text }); break;
      case 'blockquote': out.push({ t: 'quote', blocks: blocks((tok as Tokens.Blockquote).tokens) }); break;
      case 'hr': out.push({ t: 'hr' }); break;
      case 'list': {
        const l = tok as Tokens.List;
        out.push({
          t: 'list', ordered: l.ordered, start: typeof l.start === 'number' ? l.start : 1,
          items: l.items.map((it) => ({ task: it.task ? !!it.checked : null, blocks: blocks(it.tokens.filter((x) => x.type !== 'checkbox')) })),
        });
        break;
      }
      case 'table': {
        const tb = tok as Tokens.Table;
        out.push({ t: 'table', header: tb.header.map((c) => inline(c.tokens)), rows: tb.rows.map((r) => r.map((c) => inline(c.tokens))) });
        break;
      }
      case 'html': out.push({ t: 'paragraph', children: [{ t: 'text', text: (tok as Tokens.HTML).text.trim() }] }); break;
      default:
        if ('text' in tok && typeof tok.text === 'string') { out.push({ t: 'paragraph', children: [{ t: 'text', text: tok.text }] }); }
    }
  }
  return out;
}

function inline(tokens: Token[] | undefined): Inline[] {
  const out: Inline[] = [];
  for (const tok of tokens || []) {
    switch (tok.type) {
      case 'text': {
        const tt = tok as Tokens.Text;
        if (tt.tokens && tt.tokens.length) { out.push(...inline(tt.tokens)); } else { out.push({ t: 'text', text: unescape(tt.text) }); }
        break;
      }
      case 'escape': out.push({ t: 'text', text: (tok as Tokens.Escape).text }); break;
      case 'strong': out.push({ t: 'strong', children: inline((tok as Tokens.Strong).tokens) }); break;
      case 'em': out.push({ t: 'em', children: inline((tok as Tokens.Em).tokens) }); break;
      case 'del': out.push({ t: 'del', children: inline((tok as Tokens.Del).tokens) }); break;
      case 'codespan': out.push({ t: 'code', text: unescape((tok as Tokens.Codespan).text) }); break;
      case 'br': out.push({ t: 'br' }); break;
      case 'link': {
        const l = tok as Tokens.Link;
        out.push({ t: 'link', href: l.href, children: inline(l.tokens) });
        break;
      }
      case 'image': out.push({ t: 'text', text: (tok as Tokens.Image).text || '' }); break;
      default: out.push({ t: 'text', text: 'raw' in tok ? String(tok.raw) : '' });
    }
  }
  return out;
}

/** marked keeps the HTML entities it made of `&<>"'` in text; native text wants the characters. */
function unescape(s: string): string {
  return String(s).replace(/&(amp|lt|gt|quot|#39);/g, (_, e) => ({ amp: '&', lt: '<', gt: '>', quot: '"', '#39': "'" }[e as string] as string));
}

/** A link the app opens: web pages only. */
export const openable = (href: string) => /^https?:\/\//i.test(href);
