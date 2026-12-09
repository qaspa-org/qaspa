package types

import (
	"errors"
	"strings"
)

// Compact PQ payment address of pq-devnet-1 (docs/protocol/PQ_PAYMENT_V1.md, corpus pq-payment-v1-r1):
// Bech32m, HRP "qaspa-dev1", data = 0x03 || commitment[32], 70 characters. The codec rejects wrong HRP/version/
// length, mixed case, a Bech32 (non-m) checksum, nonzero padding and text over 90 characters; uniform uppercase
// normalizes to lowercase. No legacy kaspa:/qaspa: alias denotes this profile.
const (
	PQDevnetHRP           = "qaspa-dev1"
	pqAddressVersion      = 0x03
	pqAddressLength       = 70
	pqCommitmentLength    = 32
	bech32mConst          = 0x2bc830a3
	bech32MaxTextLength   = 90
	bech32ChecksumSymbols = 6
	bech32Alphabet        = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
)

var ErrInvalidPQAddress = errors.New("invalid pq-devnet-1 address")

// IsPQAddressCandidate tells whether text claims the PQ profile (its HRP), so it must be decoded strictly
// instead of falling back to legacy prefixes.
func IsPQAddressCandidate(s string) bool {
	return strings.HasPrefix(strings.ToLower(s), PQDevnetHRP+"1")
}

// ParsePQAddress decodes a pq-devnet-1 address and returns its canonical (lowercase) text and commitment.
func ParsePQAddress(s string) (string, [pqCommitmentLength]byte, error) {
	var commitment [pqCommitmentLength]byte
	if len(s) > bech32MaxTextLength {
		return "", commitment, ErrInvalidPQAddress
	}
	lower, upper := strings.ToLower(s), strings.ToUpper(s)
	if s != lower && s != upper {
		return "", commitment, ErrInvalidPQAddress // mixed case
	}
	s = lower
	sep := strings.LastIndexByte(s, '1')
	if sep < 1 || s[:sep] != PQDevnetHRP || len(s) != pqAddressLength {
		return "", commitment, ErrInvalidPQAddress
	}
	symbols := make([]byte, 0, len(s)-sep-1)
	for i := sep + 1; i < len(s); i++ {
		v := strings.IndexByte(bech32Alphabet, s[i])
		if v < 0 {
			return "", commitment, ErrInvalidPQAddress
		}
		symbols = append(symbols, byte(v))
	}
	if bech32Polymod(append(hrpExpand(PQDevnetHRP), symbols...)) != bech32mConst {
		return "", commitment, ErrInvalidPQAddress
	}
	data, ok := fiveToEight(symbols[:len(symbols)-bech32ChecksumSymbols])
	if !ok || len(data) != 1+pqCommitmentLength || data[0] != pqAddressVersion {
		return "", commitment, ErrInvalidPQAddress
	}
	copy(commitment[:], data[1:])
	return s, commitment, nil
}

func bech32Polymod(values []byte) uint32 {
	gen := [5]uint32{0x3b6a57b2, 0x26508e6d, 0x1ea119fa, 0x3d4233dd, 0x2a1462b3}
	chk := uint32(1)
	for _, v := range values {
		top := chk >> 25
		chk = (chk&0x1ffffff)<<5 ^ uint32(v)
		for i := 0; i < 5; i++ {
			if (top>>uint(i))&1 == 1 {
				chk ^= gen[i]
			}
		}
	}
	return chk
}

func hrpExpand(hrp string) []byte {
	out := make([]byte, 0, len(hrp)*2+1)
	for i := 0; i < len(hrp); i++ {
		out = append(out, hrp[i]>>5)
	}
	out = append(out, 0)
	for i := 0; i < len(hrp); i++ {
		out = append(out, hrp[i]&31)
	}
	return out
}

// fiveToEight regroups 5-bit symbols into bytes; leftover padding must be shorter than 5 bits and all zero.
func fiveToEight(symbols []byte) ([]byte, bool) {
	var acc uint32
	var bits uint
	out := make([]byte, 0, len(symbols)*5/8)
	for _, v := range symbols {
		acc = acc<<5 | uint32(v)
		bits += 5
		for bits >= 8 {
			bits -= 8
			out = append(out, byte(acc>>bits))
		}
	}
	if bits >= 5 || acc&(1<<bits-1) != 0 {
		return nil, false
	}
	return out, true
}
