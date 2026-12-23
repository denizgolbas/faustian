// Face ID (or the phone's passcode where there is no Face ID): before an "Always" answer, before
// every Allow when the settings ask for it, and to open the app.
import * as LocalAuthentication from 'expo-local-authentication';
import { W } from '../i18n';

/** Whether this phone can check its owner (Face ID, Touch ID or a passcode is set up). */
export async function canCheck(): Promise<boolean> {
  try {
    return (await LocalAuthentication.getEnrolledLevelAsync()) !== LocalAuthentication.SecurityLevel.NONE;
  } catch {
    return false;
  }
}

/**
 * Asks for Face ID with `reason` on the prompt. True when it is the owner; also true when the
 * phone has nothing set up to check with (there is nothing to ask for then).
 */
export async function confirmOwner(reason: string): Promise<boolean> {
  if (!(await canCheck())) { return true; }
  try {
    const r = await LocalAuthentication.authenticateAsync({ promptMessage: reason, cancelLabel: W.cancel });
    return r.success;
  } catch {
    return false;
  }
}
