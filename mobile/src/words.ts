// The redesign's words (docs/plans/redesign/10*-telefon*.html): the tabs, Şimdi, the chat's new
// parts, welcome and pairing, and the computers. In plain simple words, Turkish and English; the
// rest of the app's words are in i18n.ts.
import { LOCALE } from './i18n';

const en = {
  tabs: { now: 'Now', projects: 'Projects', jobs: 'Jobs', accounts: 'Accounts', more: 'More' },
  soon: 'Comes with the next update.',
};

const tr: typeof en = {
  tabs: { now: 'Şimdi', projects: 'Projeler', jobs: 'İşler', accounts: 'Hesaplar', more: 'Daha' },
  soon: 'Bir sonraki güncellemeyle gelir.',
};

export const U = /^tr\b/i.test(LOCALE) ? tr : en;
