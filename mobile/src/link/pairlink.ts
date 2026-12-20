// The pairing link a computer shows as a QR code (extension/remote/hub.js, pairingLink):
//   <page>#a=<address,address…>&c=<one-time code>&h=<fingerprint of the computer's key>
// <page> is the hub's own page (`http://<lan>:<port>/remote/`) or the fixed web page when a tunnel
// is up. Each address is URI-encoded, then the list is joined with commas.

export interface PairLink {
  /** Where the computer may be reached, fastest first. */
  addresses: string[];
  /** The one-time pairing code; empty when the link only brings new addresses. */
  code: string;
  /** The fingerprint of the computer's public key (base64url). */
  fingerprint: string;
}

const isAddress = (u: string) => /^https?:\/\/[^\s/#?]+(\/[^\s#?]*)?$/i.test(u);

/** Reads a scanned or pasted link; null when it is not a Faustian pairing link. */
export function parsePairLink(text: string): PairLink | null {
  const raw = String(text || '').trim();
  const at = raw.indexOf('#');
  if (at < 0) { return null; }
  const params = new Map<string, string>();
  for (const part of raw.slice(at + 1).split('&')) {
    const eq = part.indexOf('=');
    if (eq > 0) { params.set(part.slice(0, eq), part.slice(eq + 1)); }
  }
  const fingerprint = params.get('h') || '';
  if (!/^[\w-]{16,64}$/.test(fingerprint)) { return null; }
  const code = params.get('c') || '';
  if (code && !/^[\w-]{8,128}$/.test(code)) { return null; }
  let addresses: string[];
  try { addresses = (params.get('a') || '').split(',').filter(Boolean).map((a) => decodeURIComponent(a)); } catch { return null; }
  addresses = addresses.filter(isAddress).map((a) => a.replace(/\/+$/, ''));
  // A hub that had no address yet puts its own page in the link: that page's computer is the address.
  if (!addresses.length) {
    const m = /^(https?:\/\/[^/#?]+)\/remote\/?$/i.exec(raw.slice(0, at));
    if (m) { addresses = [m[1]]; }
  }
  if (!addresses.length) { return null; }
  return { addresses: [...new Set(addresses)].slice(0, 8), code, fingerprint };
}

/** The WebSocket address of a computer's address. */
export const wsUrl = (u: string) => u.replace(/^http/i, 'ws').replace(/\/+$/, '') + '/ws';

/** Whether an address goes through a tunnel (HTTPS) rather than the local network. */
export const isTunnel = (u: string) => /^https:/i.test(u);

/** New addresses first; old ones stay as fallbacks, at most eight (as the page keeps them). */
export function mergeAddresses(fresh: string[] | undefined, old: string[] | undefined): string[] {
  return [...new Set([...(fresh || []), ...(old || [])])].filter(isAddress).slice(0, 8);
}
