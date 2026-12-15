import { isPQAddressCandidate, parsePQAddress } from "../crypto/pqAddress";
// Lightweight validation (no bech32 decode): accept both kaspa* and qaspa* families + stealth.
// Known compact PQ profiles use the strict Core codec; legacy colon addresses keep their syntax check.
export const isValidKaspaAddressSyntax = (address: string) =>
  isPQAddressCandidate(address)
    ? parsePQAddress(address) !== null
    : /^(kaspa|kaspatest|kaspasim|kaspadev|qaspa|qaspatest|qaspasim|qaspadev|qs|qstest):[qpzry9x8gf2tvdw0s3jn54khce6mua7l]{20,200}$/.test(
        address,
      );

export const isValidHashSyntax = (hash: string) => /^[0-9a-fA-F]{64}$/.test(hash);
