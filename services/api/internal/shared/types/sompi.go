package types

import (
	"encoding/json"
	"errors"
	"fmt"
	"strconv"
)

// Sompi is an atomic monetary amount (1 KAS = 100_000_000 sompi).
//
// MAX_SOMPI (2.9e18) exceeds JavaScript's 2^53, so on the wire a Sompi is
// always a quoted canonical base-10 string (for example "2900000000000000000"),
// never a JSON number.
type Sompi uint64

// ErrNegativeSompi is returned when a negative integer would be converted to Sompi.
var ErrNegativeSompi = errors.New("negative sompi amount")

// SompiFromInt64 converts a database bigint to Sompi without wrapping negatives.
func SompiFromInt64(v int64) (Sompi, error) {
	if v < 0 {
		return 0, fmt.Errorf("%w: %d", ErrNegativeSompi, v)
	}
	return Sompi(v), nil
}

// MarshalJSON writes the amount as a quoted base-10 string.
func (s Sompi) MarshalJSON() ([]byte, error) {
	b := make([]byte, 0, 22)
	b = append(b, '"')
	b = strconv.AppendUint(b, uint64(s), 10)
	b = append(b, '"')
	return b, nil
}

// UnmarshalJSON accepts only a quoted canonical base-10 unsigned integer that
// fits in uint64: no sign, no leading zeros (except "0"), no whitespace,
// exponent or fraction.
func (s *Sompi) UnmarshalJSON(data []byte) error {
	if len(data) < 2 || data[0] != '"' || data[len(data)-1] != '"' {
		return errors.New("sompi must be a quoted decimal string")
	}
	str := string(data[1 : len(data)-1])
	if str == "" {
		return errors.New("sompi must not be empty")
	}
	for i := 0; i < len(str); i++ {
		if str[i] < '0' || str[i] > '9' {
			return fmt.Errorf("sompi %q is not a canonical decimal integer", str)
		}
	}
	if len(str) > 1 && str[0] == '0' {
		return fmt.Errorf("sompi %q has leading zeros", str)
	}
	v, err := strconv.ParseUint(str, 10, 64)
	if err != nil {
		return fmt.Errorf("sompi %q does not fit in u64: %w", str, err)
	}
	*s = Sompi(v)
	return nil
}

var (
	_ json.Marshaler   = Sompi(0)
	_ json.Unmarshaler = (*Sompi)(nil)
)
