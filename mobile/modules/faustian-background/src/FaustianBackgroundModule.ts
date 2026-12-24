import { requireOptionalNativeModule } from 'expo';

export interface FaustianBackgroundNative {
  /** True: the module is there and will ask for the time. */
  ready(): boolean;
}

/**
 * Asks iOS for the short extra time an app may have after it leaves the screen, so the link to
 * the computer stays up and the app can post its notifications. Null on Android and in tests.
 */
export default requireOptionalNativeModule<FaustianBackgroundNative>('FaustianBackground');
