package types

import (
	"errors"
	"strings"
)

// Compact PQ payment addresses for fixed implemented profiles:
// Bech32m, HRP "qaspa-dev1" (70 chars), "qaspa-test2" or "qaspa-qual3" (71 chars), data = 0x03 || commitment[32]. Rejects wrong HRP/version/
// length, mixed case, a Bech32 (non-m) checksum, nonzero padding and text over 90 characters; uniform uppercase
// normalizes to lowercase. No legacy kaspa:/qaspa: alias denotes this profile.
const (
	PQDevnetHRP           = "qaspa-dev1"
	PQTestnetHRP          = "qaspa-test2"
	PQQualificationHRP    = "qaspa-qual3"
	pqAddressVersion      = 0x03
	pqCommitmentLength    = 32
	bech32mConst          = 0x2bc830a3
	bech32MaxTextLength   = 90
	bech32ChecksumSymbols = 6
	bech32Alphabet        = "qpzry9x8gf2tvdw0s3jn54khce6mua7l"
)

var ErrInvalidPQAddress = errors.New("invalid compact PQ address")

// PQIdentity binds the compact address namespace and both gRPC identity responses.
// The authority is the configured genesis, never a name or hash supplied by a node.
type PQIdentity struct {
	Name, HRP, NetworkID, ChainID, Genesis string
	Admission                              uint32
}

var pqProfiles = [...]PQIdentity{
	{"pq-devnet-1", PQDevnetHRP, "devnet", "3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d", "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8", 2},
	{"pq-testnet-2", PQTestnetHRP, "testnet-2", "d6c302407cab7919b99e4607e5c624d80362815ae7debfadb2a5cd41126923d7", "b6ef956032fadb5190a0a02d2f22efaf5e6310f9743313656a1b940d409b4db4", 2},
	{"pq-testnet-3", PQQualificationHRP, "testnet-3", "cd2d91a713fa299331623da3b2c29eacc9437796339e91306ea30b189d2bebce", "af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5", 3},
}

func KnownPQProfile(name string) (hrp, genesis string, ok bool) {
	for _, profile := range pqProfiles {
		if profile.Name == name {
			return profile.HRP, profile.Genesis, true
		}
	}
	return "", "", false
}

func PQProfileForGenesis(genesis string) (PQIdentity, bool) {
	for _, profile := range pqProfiles {
		if strings.EqualFold(profile.Genesis, genesis) {
			return profile, true
		}
	}
	return PQIdentity{}, false
}

// ParsePQAddressForProfile applies the configured identity after strict decoding.
// An empty profile retains the existing generic Services codec behavior; a named
// deployment must match that exact profile, not merely any supported PQ address.
func ParsePQAddressForProfile(s, expectedProfile string) (string, [pqCommitmentLength]byte, error) {
	canonical, commitment, err := ParsePQAddress(s)
	if err != nil {
		return "", commitment, err
	}
	if expectedProfile != "" {
		hrp, _, known := KnownPQProfile(expectedProfile)
		if !known || !strings.HasPrefix(canonical, hrp+"1") {
			return "", [pqCommitmentLength]byte{}, ErrInvalidPQAddress
		}
	}
	return canonical, commitment, nil
}

// IsPQAddressCandidate tells whether text claims the PQ profile (its HRP), so it must be decoded strictly
// instead of falling back to legacy prefixes.
func IsPQAddressCandidate(s string) bool {
	lower := strings.ToLower(s)
	for _, profile := range pqProfiles {
		if strings.HasPrefix(lower, profile.HRP+"1") {
			return true
		}
	}
	return false
}

func knownPQHRP(hrp string) bool {
	for _, profile := range pqProfiles {
		if profile.HRP == hrp {
			return true
		}
	}
	return false
}

// ParsePQAddress decodes a known compact profile and returns canonical text and commitment.
// Syntactic validity is not proof that the address belongs to the configured node's expected identity.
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
	if sep < 1 {
		return "", commitment, ErrInvalidPQAddress
	}
	hrp := s[:sep]
	if !knownPQHRP(hrp) || len(s) != len(hrp)+60 {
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
	if bech32Polymod(append(hrpExpand(hrp), symbols...)) != bech32mConst {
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
