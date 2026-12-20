/** @jest-environment node */
import { mergeAddresses, parsePairLink, wsUrl } from '../pairlink';

const fp = 'AbCdEfGhIjKlMnOpQrStUv';
const code = 'c0de-c0de_c0de-c0de12';

test('the hub\'s link with several addresses', () => {
  const link = `http://192.168.1.5:47321/remote/#a=${encodeURIComponent('http://192.168.1.5:47321')},${encodeURIComponent('https://x-y.trycloudflare.com')}&c=${code}&h=${fp}`;
  expect(parsePairLink(link)).toEqual({ addresses: ['http://192.168.1.5:47321', 'https://x-y.trycloudflare.com'], code, fingerprint: fp });
});

test('the fixed web page\'s link', () => {
  const link = `https://denizgolbas.github.io/faustian/remote/#a=${encodeURIComponent('https://x.trycloudflare.com')}&c=${code}&h=${fp}`;
  expect(parsePairLink(link)?.addresses).toEqual(['https://x.trycloudflare.com']);
});

test('no address yet: the page\'s own computer', () => {
  expect(parsePairLink(`http://127.0.0.1:5000/remote/#a=&c=${code}&h=${fp}`)?.addresses).toEqual(['http://127.0.0.1:5000']);
});

test('not a pairing link', () => {
  expect(parsePairLink('https://example.com/')).toBeNull();
  expect(parsePairLink('hello')).toBeNull();
  expect(parsePairLink(`https://example.com/#a=&c=${code}&h=${fp}`)).toBeNull();
  expect(parsePairLink(`http://h:1/remote/#a=${encodeURIComponent('javascript:alert(1)')}&c=${code}&h=${fp}`)?.addresses).toEqual(['http://h:1']);
  expect(parsePairLink(`http://h:1/remote/#a=&c=${code}&h=short`)).toBeNull();
  expect(parsePairLink(`http://h:1/remote/#a=%E0%A4%A&c=${code}&h=${fp}`)).toBeNull();
});

test('addresses only, without a code (an already paired computer)', () => {
  expect(parsePairLink(`http://h:1/remote/#a=&h=${fp}`)?.code).toBe('');
});

test('merging and the socket address', () => {
  expect(mergeAddresses(['http://a:1', 'http://b:1'], ['http://b:1', 'http://c:1'])).toEqual(['http://a:1', 'http://b:1', 'http://c:1']);
  expect(mergeAddresses(Array.from({ length: 12 }, (_, i) => `http://h${i}:1`), []).length).toBe(8);
  expect(wsUrl('https://x.trycloudflare.com/')).toBe('wss://x.trycloudflare.com/ws');
  expect(wsUrl('http://10.0.0.2:47321')).toBe('ws://10.0.0.2:47321/ws');
});
