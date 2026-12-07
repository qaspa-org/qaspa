import { isPQAddressCandidate, parsePQAddress } from "../crypto/pqAddress";
// Lightweight validation (no bech32 decode): accept both kaspa* and qaspa* families + stealth.
// A pq-devnet-1 address is checked with the strict Core codec; other profiles keep the legacy syntax check.
export const isValidKaspaAddressSyntax = (address: string) =>
  isPQAddressCandidate(address)
    ? parsePQAddress(address) !== null
    : /^(kaspa|kaspatest|kaspasim|kaspadev|qaspa|qaspatest|qaspasim|qaspadev|qs|qstest):[qpzry9x8gf2tvdw0s3jn54khce6mua7l]{20,200}$/.test(
        address,
      );

export const isValidHashSyntax = (hash: string) => /^[0-9a-fA-F]{64}$/.test(hash);
