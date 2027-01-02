//! Deterministic synthetic TypeScript for the probe and the tests (no third-party sources in the
//! repo). One unit is ~60 lines mixing imports, an interface, an enum, a generic class with async
//! methods and template strings, a function with loops and a switch, and an arrow function.

use std::fmt::Write;

/// ~60 lines of valid TypeScript; `i` makes names unique.
pub fn unit(out: &mut String, i: usize) {
    let n = 10 + i % 90;
    let k = 3 + i % 7;
    let m = i % 50;
    let _ = write!(
        out,
        r#"import {{ Thing{i} }} from "./mod{m}";

export interface Record{i} {{
  id: number;
  name: string;
  tags?: string[];
  meta: Map<string, number>;
}}

export enum Kind{i} {{ Alpha = 1, Beta, Gamma = "g{i}" }}

/** Doc comment for Service{i}. */
export class Service{i}<T extends Record{i}> {{
  private readonly items: T[] = [];
  constructor(private base: string, public limit = {n}) {{}}

  add(item: T): this {{
    if (this.items.length >= this.limit) {{
      throw new Error(`limit ${{this.limit}} reached in ${{this.base}}`);
    }}
    this.items.push(item);
    return this;
  }}

  async load(url: string): Promise<T[]> {{
    const res = await fetch(`${{this.base}}/${{url}}?n={n}`);
    const data = (await res.json()) as T[];
    return data.filter((x) => x.id % {k} === 0).map((x) => ({{ ...x, name: x.name.trim() }}));
  }}

  find(id: number): T | undefined {{
    for (const it of this.items) {{
      if (it.id === id) return it;
    }}
    return undefined;
  }}
}}

export function compute{i}(a: number, b: number = {n}): number {{
  let total = 0;
  for (let j = 0; j < a; j++) {{
    total += j * b + ({k} ^ j);
  }}
  switch (total % 3) {{
    case 0: return total;
    case 1: return -total;
    default: return total >> 1;
  }}
}}

export const handler{i} = (input: Record{i}[]): string[] =>
  input.map((r) => `${{r.id}}:${{r.name}}`).sort();

"#
    );
}

/// At least `lines` lines.
pub fn by_lines(lines: usize) -> String {
    let mut one = String::new();
    unit(&mut one, 0);
    let per = one.bytes().filter(|&b| b == b'\n').count();
    let mut s = String::with_capacity(one.len() * (lines / per + 2));
    for i in 0..lines.div_ceil(per) {
        unit(&mut s, i);
    }
    s
}

/// At least `bytes` bytes.
pub fn by_bytes(bytes: usize) -> String {
    let mut s = String::with_capacity(bytes + 4096);
    let mut i = 0;
    while s.len() < bytes {
        unit(&mut s, i);
        i += 1;
    }
    s
}
