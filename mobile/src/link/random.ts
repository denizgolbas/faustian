// Random bytes: the platform's secure generator. Node and browsers have `crypto.getRandomValues`;
// React Native gets expo-crypto's through setRandom() at start (native.ts).
let source: ((n: number) => Uint8Array) | null = null;

export function setRandom(fn: (n: number) => Uint8Array): void { source = fn; }

export function randomBytes(n: number): Uint8Array {
  if (source) { return source(n); }
  const c = (globalThis as any).crypto;
  if (c && typeof c.getRandomValues === 'function') { return c.getRandomValues(new Uint8Array(n)); }
  throw new Error('no secure random source');
}
