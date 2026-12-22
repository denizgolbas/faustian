// The paired computers, with this phone's key for each, in the Keychain (iOS) or the Keystore
// (Android): readable only while the phone is unlocked, never in a backup or on another device.
import * as SecureStore from 'expo-secure-store';
import { sane, type Computer } from '../link/connection';

const KEY = 'faustian.computers.v1';
const OPTIONS: SecureStore.SecureStoreOptions = { keychainAccessible: SecureStore.WHEN_UNLOCKED_THIS_DEVICE_ONLY };

export interface Saved { computers: Computer[]; current: string | null }

export async function load(): Promise<Saved> {
  try {
    const text = await SecureStore.getItemAsync(KEY, OPTIONS);
    const data = text ? JSON.parse(text) : null;
    const computers: Computer[] = Array.isArray(data?.computers) ? data.computers.filter(sane) : [];
    const current = computers.some((c) => c.fp === data?.current) ? data.current : computers[0]?.fp ?? null;
    return { computers, current };
  } catch {
    return { computers: [], current: null };
  }
}

export async function save(saved: Saved): Promise<void> {
  await SecureStore.setItemAsync(KEY, JSON.stringify(saved), OPTIONS);
}
