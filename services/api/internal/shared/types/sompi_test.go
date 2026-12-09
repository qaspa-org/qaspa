package types

import (
	"encoding/json"
	"math"
	"testing"
)

const maxSompi uint64 = 29_000_000_000 * 100_000_000

func TestSompiRoundTrip(t *testing.T) {
	cases := []struct {
		v    uint64
		wire string
	}{
		{0, `"0"`},
		{1, `"1"`},
		{1<<53 + 1, `"9007199254740993"`},
		{maxSompi, `"2900000000000000000"`},
		{math.MaxUint64, `"18446744073709551615"`},
	}
	for _, c := range cases {
		b, err := json.Marshal(Sompi(c.v))
		if err != nil {
			t.Fatalf("marshal %d: %v", c.v, err)
		}
		if string(b) != c.wire {
			t.Fatalf("marshal %d = %s, want %s", c.v, b, c.wire)
		}
		var got Sompi
		if err := json.Unmarshal([]byte(c.wire), &got); err != nil {
			t.Fatalf("unmarshal %s: %v", c.wire, err)
		}
		if uint64(got) != c.v {
			t.Fatalf("unmarshal %s = %d, want %d", c.wire, got, c.v)
		}
	}
}

func TestSompiMarshalInStruct(t *testing.T) {
	b, err := json.Marshal(struct {
		A Sompi  `json:"a"`
		B *Sompi `json:"b,omitempty"`
	}{A: Sompi(1<<53 + 1)})
	if err != nil {
		t.Fatal(err)
	}
	if string(b) != `{"a":"9007199254740993"}` {
		t.Fatalf("got %s", b)
	}
}

func TestSompiUnmarshalRejects(t *testing.T) {
	bad := []string{
		`"-1"`, `"+1"`, `"1.5"`, `"1e3"`, `"01"`, `"00"`, `" 1"`, `"1 "`, `""`, `"0x10"`,
		`5`, `1.5`, `null`, `true`, `{}`, `[]`,
		`"18446744073709551616"`,
		`"99999999999999999999999"`,
	}
	for _, in := range bad {
		var s Sompi
		if err := json.Unmarshal([]byte(in), &s); err == nil {
			t.Errorf("unmarshal %s accepted (%d), want error", in, s)
		}
	}
}

func TestSompiFromInt64(t *testing.T) {
	if v, err := SompiFromInt64(0); err != nil || v != 0 {
		t.Fatalf("0: %d %v", v, err)
	}
	if v, err := SompiFromInt64(math.MaxInt64); err != nil || uint64(v) != math.MaxInt64 {
		t.Fatalf("max: %d %v", v, err)
	}
	for _, n := range []int64{-1, math.MinInt64} {
		if _, err := SompiFromInt64(n); err == nil {
			t.Fatalf("%d accepted", n)
		}
	}
}
