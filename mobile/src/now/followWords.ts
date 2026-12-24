// The words of the owner's marks on the phone (now/follow.ts), in Turkish and English.
import { LOCALE } from '../i18n';

const en = {
  group: 'Following',
  follow: 'Follow',
  unfollow: 'Unfollow',
  important: 'Important',
  markImportant: 'Mark important',
  starred: 'Followed',
  notSet: 'The mark was not set',
};

const tr: typeof en = {
  group: 'Takipte',
  follow: 'Takip et',
  unfollow: 'Takibi bırak',
  important: 'Önemli',
  markImportant: 'Önemli olarak işaretle',
  starred: 'Takipte',
  notSet: 'İşaret konamadı',
};

export const F = /^tr\b/i.test(LOCALE) ? tr : en;
export const FOLLOW_WORDS = { en, tr };
