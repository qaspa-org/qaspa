//! Metadata for compact PQ payments. The trusted profile selects a suite.
//! Witness bytes, an address and a backend security level cannot select it.

/// Closed payment contracts. The wire identifier is explicit and is never a
/// cast from the implementation's enum discriminant.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum PaymentSuite {
    Mldsa44,
    Mldsa87,
}

impl PaymentSuite {
    /// Binds the suite in the signing message, key record and commitment.
    pub const fn suite_byte(self) -> u8 {
        match self {
            Self::Mldsa44 => 1,
            Self::Mldsa87 => 2,
        }
    }

    pub const fn public_key_len(self) -> usize {
        match self {
            Self::Mldsa44 => 1312,
            Self::Mldsa87 => 2592,
        }
    }

    pub const fn signature_len(self) -> usize {
        match self {
            Self::Mldsa44 => 2420,
            Self::Mldsa87 => 4627,
        }
    }

    /// Two PUSHDATA2 headers and one signing mode byte surround the values.
    pub const fn witness_len(self) -> usize {
        self.signature_len() + self.public_key_len() + 7
    }

    /// The signing format is versioned separately from admission policy.
    pub const fn signing_version(self) -> u8 {
        match self {
            Self::Mldsa44 | Self::Mldsa87 => 1,
        }
    }

    /// ALL binds the entire populated transaction.
    pub const fn signing_mode(self) -> u8 {
        match self {
            Self::Mldsa44 | Self::Mldsa87 => 1,
        }
    }

    pub const fn signing_context(self) -> &'static [u8] {
        match self {
            Self::Mldsa44 | Self::Mldsa87 => b"Qaspa/PQPayment/v1",
        }
    }

    pub const fn script_version(self) -> u16 {
        match self {
            Self::Mldsa44 | Self::Mldsa87 => 1,
        }
    }

    pub const fn commitment_len(self) -> usize {
        match self {
            Self::Mldsa44 | Self::Mldsa87 => 32,
        }
    }

    /// Version of the ml-dsa-seed record. Its suite must also match.
    pub const fn material_version(self) -> u8 {
        match self {
            Self::Mldsa44 | Self::Mldsa87 => 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PaymentSuite;

    #[test]
    fn payment_contract_wire_values() {
        for (suite, byte, pk_len, sig_len, witness_len) in
            [(PaymentSuite::Mldsa44, 1, 1312, 2420, 3739), (PaymentSuite::Mldsa87, 2, 2592, 4627, 7226)]
        {
            assert_eq!(suite.suite_byte(), byte);
            assert_eq!(suite.public_key_len(), pk_len);
            assert_eq!(suite.signature_len(), sig_len);
            assert_eq!(suite.witness_len(), witness_len);
            assert_eq!(suite.signing_version(), 1);
            assert_eq!(suite.signing_mode(), 1);
            assert_eq!(suite.signing_context(), b"Qaspa/PQPayment/v1");
            assert_eq!(suite.script_version(), 1);
            assert_eq!(suite.commitment_len(), 32);
            assert_eq!(suite.material_version(), 1);
        }
    }
}
