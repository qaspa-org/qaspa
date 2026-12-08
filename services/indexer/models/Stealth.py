from sqlalchemy import Column, String, Integer, BigInteger, Boolean, SmallInteger, Index, LargeBinary

from dbsession import Base
from models.Transaction import ScriptType


# Stealth script version constant
SCRIPT_VERSION_STEALTH = 16


class StealthOutput(Base):
    """
    Stealth outputs table for fast wallet scanning.
    Denormalized data for efficient view_tag based queries.
    """
    __tablename__ = 'stealth_outputs'

    id = Column(BigInteger, primary_key=True, autoincrement=True)

    # Reference to tx_outputs
    transaction_id = Column(String, nullable=False)
    output_index = Column(Integer, nullable=False)

    # Stealth-specific data
    view_tag = Column(SmallInteger, nullable=False)  # 0-255
    ephemeral_pubkey = Column(String(66), nullable=False)  # 33 bytes hex (compressed)
    destination_pubkey = Column(String(66), nullable=False)  # 33 bytes hex

    # Value (denormalized for fast access)
    amount = Column(BigInteger, nullable=False)

    # Block info (denormalized for scanning)
    block_hash = Column(String(64), nullable=False)
    block_daa_score = Column(BigInteger, nullable=False)
    block_time = Column(BigInteger, nullable=False)

    # MLDSA anchor hint (optional)
    anchor_hint = Column(String(64), nullable=True)

    # Is coinbase?
    is_coinbase = Column(Boolean, nullable=False, default=False)

    # Selected-chain membership. Observed-only and orphaned outputs are not wallet-visible.
    is_accepted = Column(Boolean, nullable=False, default=False)

    # Spending info
    is_spent = Column(Boolean, nullable=False, default=False)


# Indexes for stealth scanning
Index('idx_stealth_outputs_scan', StealthOutput.view_tag, StealthOutput.block_daa_score)
Index('idx_stealth_outputs_daa', StealthOutput.block_daa_score)
Index('idx_stealth_outputs_unspent', StealthOutput.is_spent, postgresql_where=(StealthOutput.is_spent == False))
Index('idx_stealth_outputs_tx', StealthOutput.transaction_id, StealthOutput.output_index, unique=True)


class Utxo(Base):
    """
    UTXO table for fast balance queries.
    Only for non-stealth (addressable) outputs.
    """
    __tablename__ = 'utxos'

    id = Column(BigInteger, primary_key=True, autoincrement=True)

    # Outpoint
    transaction_id = Column(String(64), nullable=False)
    output_index = Column(Integer, nullable=False)

    # Address (NOT NULL - only for addressable outputs)
    address = Column(String(128), nullable=False)

    # Value
    amount = Column(BigInteger, nullable=False)

    # Script info
    script_public_key = Column(LargeBinary, nullable=False)
    script_type = Column(ScriptType, nullable=False)

    # Is coinbase (for maturity check)?
    is_coinbase = Column(Boolean, nullable=False, default=False)

    # Block info
    block_daa_score = Column(BigInteger, nullable=False)


Index('idx_utxos_address', Utxo.address)
Index('idx_utxos_address_amount', Utxo.address, Utxo.amount.desc())
Index('idx_utxos_outpoint', Utxo.transaction_id, Utxo.output_index, unique=True)


class AddressTx(Base):
    """
    Denormalized transaction feed by address.
    For fast address transaction history lookups.
    """
    __tablename__ = 'address_tx'

    id = Column(BigInteger, primary_key=True, autoincrement=True)

    address = Column(String(128), nullable=False)
    transaction_id = Column(String(64), nullable=False)

    # Direction
    is_input = Column(Boolean, nullable=False)  # true = spent from, false = received to

    # Value (sum for this address in this tx)
    amount = Column(BigInteger, nullable=False)

    # Block info
    block_daa_score = Column(BigInteger, nullable=False)
    block_time = Column(BigInteger, nullable=False)


Index('idx_address_tx_lookup', AddressTx.address, AddressTx.block_daa_score.desc())
Index('idx_address_tx_tx', AddressTx.transaction_id)
Index('idx_address_tx_unique', AddressTx.address, AddressTx.transaction_id, AddressTx.is_input, unique=True)
