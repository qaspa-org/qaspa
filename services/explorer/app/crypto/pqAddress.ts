/**
 * Fixed independent compact PQ address profiles (docs/protocol/PQ_PAYMENT_V1.md):
 * Bech32m, "qaspa-dev1" (70 chars), "qaspa-test2" or "qaspa-qual3" (71 chars), data 0x03 || commitment[32]. Rejects wrong HRP/version/length, mixed case,
 * a Bech32 (non-m) checksum, nonzero padding and text over 90 characters; uniform uppercase normalizes.
 * Same rules as the API (services/api/internal/shared/types/pqaddress.go).
 */
export const PQ_DEVNET_HRP = "qaspa-dev1";
export const PQ_TESTNET_HRP = "qaspa-test2";

const profileByHrp = new Map([
  [PQ_DEVNET_HRP, "pq-devnet-1"],
  [PQ_TESTNET_HRP, "pq-testnet-2"],
  ["qaspa-qual3", "pq-testnet-3"],
]);
const pqHrps = Array.from(profileByHrp.keys());

const ALPHABET = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const BECH32M_CONST = 0x2bc830a3;
const GEN = [0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3];

function polymod(values: number[]): number {
  let chk = 1;
  for (const v of values) {
    const top = chk >>> 25;
    chk = (((chk & 0x1ffffff) << 5) ^ v) >>> 0;
    for (let i = 0; i < 5; i++) if ((top >>> i) & 1) chk = (chk ^ GEN[i]) >>> 0;
  }
  return chk;
}

const hrpExpand = (hrp: string) => [
  ...[...hrp].map((c) => c.charCodeAt(0) >> 5),
  0,
  ...[...hrp].map((c) => c.charCodeAt(0) & 31),
];

/** Address text claims the PQ profile, so it must decode strictly (never fall back to legacy prefixes). */
export const isPQAddressCandidate = (s: string) => {
  const lower = s.toLowerCase();
  return pqHrps.some((hrp) => lower.startsWith(hrp + "1"));
};

/** Decodes a known profile's address. If supplied, the expected profile must match the decoded HRP. */
export function parsePQAddress(s: string, expectedProfile?: string): { address: string; commitmentHex: string } | null {
  if (s.length > 90) return null;
  const lower = s.toLowerCase();
  if (s !== lower && s !== s.toUpperCase()) return null;
  const sep = lower.lastIndexOf("1");
  const hrp = lower.slice(0, sep);
  if (!pqHrps.includes(hrp) || s.length !== hrp.length + 60) return null;
  if (expectedProfile !== undefined && profileByHrp.get(hrp) !== expectedProfile) return null;
  const symbols: number[] = [];
  for (const c of lower.slice(sep + 1)) {
    const v = ALPHABET.indexOf(c);
    if (v < 0) return null;
    symbols.push(v);
  }
  if (polymod([...hrpExpand(hrp), ...symbols]) !== BECH32M_CONST) return null;
  let acc = 0;
  let bits = 0;
  const bytes: number[] = [];
  for (const v of symbols.slice(0, -6)) {
    acc = ((acc << 5) | v) & 0xfff;
    bits += 5;
    if (bits >= 8) {
      bits -= 8;
      bytes.push((acc >> bits) & 0xff);
    }
  }
  if (bits >= 5 || (acc & ((1 << bits) - 1)) !== 0) return null;
  if (bytes.length !== 33 || bytes[0] !== 0x03) return null;
  const commitmentHex = bytes
    .slice(1)
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
  return { address: lower, commitmentHex };
}
