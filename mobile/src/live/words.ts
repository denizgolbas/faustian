// The words of the parts that live outside the app (direction B's lock screen and island): the Live
// Activity, the Home and Lock Screen widgets, and the local notifications, in Turkish and English.
// `{0}` marks are filled by i18n's `fill`. The widgets cannot read the app's words themselves, so
// the app sends them, filled, with each update.
import { LOCALE } from '../i18n';

const en = {
  live: {
    one: '1 agent working',
    many: '{0} agents working',
    agents: 'agents',
    asks: '{0} asks for permission',
    question: '{0} asks',
    waitingMore: '+{0} more waiting',
    together: '{0} agents together',
    oneAgent: '1 agent',
    step: 'Step {0}',
    review1: '1 to review',
    reviews: '{0} to review',
    stale: 'Not up to date',
  },
  widget: {
    waiting: 'Waiting for you',
    nothing: 'Nothing is waiting',
    inline: '{0} waiting for you',
    inline0: 'Nothing waiting',
    kinds: { perm: 'permission', ask: 'question', review: 'review', crashed: 'stopped' } as Record<string, string>,
    accounts: 'Accounts',
    noAccounts: 'Open Faustian to read the accounts',
    windows: { win5h: '5 hours', winWeek: 'weekly', winWeekOpus: 'weekly · Opus', winWeekSonnet: 'weekly · Sonnet' } as Record<string, string>,
    full: 'full',
  },
  notify: {
    asks: '{0} asks for permission',
    question: '{0} asks',
    done: '{0} is done',
    failed: '{0} stopped',
    failedText: 'Its changes are kept. It can go on from where it stopped.',
    allow: 'Allow',
    deny: 'Deny',
    open: 'Open the chat',
    answered: 'Answered from the notification',
  },
  ago: { justNow: 'now', min: '{0} min', hour: '{0} h', day: '{0} d', yesterday: 'yesterday' },
};

const tr: typeof en = {
  live: {
    one: '1 ajan çalışıyor',
    many: '{0} ajan çalışıyor',
    agents: 'ajan',
    asks: '{0} izin istiyor',
    question: '{0} soruyor',
    waitingMore: '+{0} bekleyen daha',
    together: '{0} ajan birlikte',
    oneAgent: '1 ajan',
    step: '{0}. adım',
    review1: '1 inceleme',
    reviews: '{0} inceleme',
    stale: 'Güncel değil',
  },
  widget: {
    waiting: 'Seni bekliyor',
    nothing: 'Bekleyen bir şey yok',
    inline: '{0} şey seni bekliyor',
    inline0: 'Bekleyen yok',
    kinds: { perm: 'izin', ask: 'soru', review: 'inceleme', crashed: 'durdu' },
    accounts: 'Hesaplar',
    noAccounts: 'Hesapları okumak için Faustian’ı aç',
    windows: { win5h: '5 saatlik', winWeek: 'haftalık', winWeekOpus: 'haftalık · Opus', winWeekSonnet: 'haftalık · Sonnet' },
    full: 'dolu',
  },
  notify: {
    asks: '{0} izin istiyor',
    question: '{0} soruyor',
    done: '{0} bitirdi',
    failed: '{0} durdu',
    failedText: 'Yaptığı değişiklikler duruyor. Kaldığı yerden devam edebilir.',
    allow: 'İzin ver',
    deny: 'Reddet',
    open: 'Sohbeti aç',
    answered: 'Bildirimden cevaplandı',
  },
  ago: { justNow: 'şimdi', min: '{0} dk', hour: '{0} sa', day: '{0} gün', yesterday: 'dün' },
};

export const L = /^tr\b/i.test(LOCALE) ? tr : en;
export type LWords = typeof en;
export const LIVE_WORDS = { en, tr };
