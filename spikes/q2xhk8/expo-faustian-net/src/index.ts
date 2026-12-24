import { requireNativeModule } from 'expo-modules-core';

export type ProbeReport = {
  label: string;
  relay_only: boolean;
  connect_ms: number | null;
  error: string | null;
  summary: {
    first_path: string | null;
    time_to_direct_ms: number | null;
    direct_share: number;
    max_gap_ms: number;
  } | null;
};

const Native = requireNativeModule('FaustianNet');

/** Dial a faustian-net probe listener by EndpointId and stream for `secs`. */
export async function probeDial(endpointId: string, secs = 10, relayOnly = false): Promise<ProbeReport> {
  return JSON.parse(await Native.probeDial(endpointId, secs, relayOnly));
}
