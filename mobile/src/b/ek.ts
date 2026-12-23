// Turkish case endings after a name, with the apostrophe ("Ofis’e", "Mac mini’nin"), by vowel
// harmony. In English the name is given back as it is, so a sentence's words can always pass
// `ek(name, …)` and put the ending only where Turkish needs one.
import { LOCALE } from '../i18n';

const TR = /^tr\b/i.test(LOCALE);
const VOWELS = 'aıoueiöü';
const BACK = 'aıou';
const HARD = 'fsthçşkp';

export type Case = 'dat' | 'gen' | 'loc';

/** The name with its ending: `dat` "-e/-a" (to), `gen` "-in" (of), `loc` "-de/-te" (at). */
export function ek(name: string, c: Case, tr = TR): string {
  if (!tr || !name) { return name; }
  const low = name.toLocaleLowerCase('tr');
  const vowels = [...low].filter((ch) => VOWELS.includes(ch));
  const last = vowels[vowels.length - 1] || 'e';
  const end = [...low].reverse().find((ch) => /\p{L}|\d/u.test(ch)) || '';
  const endsVowel = VOWELS.includes(end);
  const back = BACK.includes(last);
  if (c === 'dat') { return `${name}’${endsVowel ? 'y' : ''}${back ? 'a' : 'e'}`; }
  if (c === 'loc') { return `${name}’${HARD.includes(end) ? 't' : 'd'}${back ? 'a' : 'e'}`; }
  const four = last === 'a' || last === 'ı' ? 'ı' : last === 'o' || last === 'u' ? 'u' : last === 'ö' || last === 'ü' ? 'ü' : 'i';
  return `${name}’${endsVowel ? 'n' : ''}${four}n`;
}
