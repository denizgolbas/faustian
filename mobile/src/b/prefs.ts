// The phone's own settings (Ayarlar): the theme, Face ID, which notifications to get, and whether
// the notification question was asked. Kept in the Keychain / Keystore with the computers, read
// once at start; screens read them with usePrefs.
import { useSyncExternalStore } from 'react';
import { Appearance } from 'react-native';
import * as SecureStore from 'expo-secure-store';

export type Theme = 'system' | 'dark' | 'light';

export interface Prefs {
  theme: Theme;
  /** Face ID (or the passcode) to open the app. */
  lockOpen: boolean;
  /** Face ID for every Allow, not only for Always. */
  lockEach: boolean;
  notify: { perm: boolean; done: boolean; error: boolean; now: boolean };
  /** The notification question was shown once (after the first pairing). */
  notifyAsked: boolean;
}

const KEY = 'faustian.prefs.v1';
const DEFAULT: Prefs = { theme: 'system', lockOpen: false, lockEach: false, notify: { perm: true, done: true, error: true, now: true }, notifyAsked: false };

let prefs: Prefs = DEFAULT;
let loaded = false;
const listeners = new Set<() => void>();
const changed = () => { for (const fn of listeners) { fn(); } };

function applyTheme(t: Theme) {
  Appearance.setColorScheme(t === 'system' ? 'unspecified' : t);
}

/** Reads the settings at start, and sets the theme they ask for. */
export async function loadPrefs(): Promise<Prefs> {
  try {
    const text = await SecureStore.getItemAsync(KEY);
    const data = text ? JSON.parse(text) : null;
    if (data && typeof data === 'object') {
      prefs = { ...DEFAULT, ...data, notify: { ...DEFAULT.notify, ...(data.notify || {}) } };
    }
  } catch {
    // Unreadable settings: the defaults.
  }
  loaded = true;
  applyTheme(prefs.theme);
  changed();
  return prefs;
}

export function setPrefs(change: Partial<Prefs>) {
  prefs = { ...prefs, ...change };
  if (change.theme) { applyTheme(change.theme); }
  changed();
  SecureStore.setItemAsync(KEY, JSON.stringify(prefs)).catch(() => {});
}

const subscribe = (fn: () => void) => { listeners.add(fn); return () => { listeners.delete(fn); }; };
const get = () => prefs;

export function usePrefs(): Prefs {
  return useSyncExternalStore(subscribe, get, get);
}

export const prefsLoaded = () => loaded;
export const currentPrefs = () => prefs;
