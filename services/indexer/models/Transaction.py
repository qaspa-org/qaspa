from sqlalchemy import Column, String, Integer, BigInteger, Boolean, SmallInteger, Index, LargeBinary

from sqlalchemy.dialects.postgresql import ENUM

from dbsession import Base

# the script_type enum of the API migrations (services/api/db/migrations/001_init_schema.sql)
ScriptType = ENUM('pubkey', 'pubkey_ecdsa', 'pubkey_mldsa', 'script_hash', 'stealth', 'non_standard',
                  'pubkey_mldsa_hash', name='script_type')


class Transaction(Base):
    __tablename__ = 'transactions'

    transaction_id = Column(String(64), primary_key=True)
    hash = Column(String(64))
    version = Column(SmallInteger, default=0)
    lock_time = Column(BigInteger, default=0)
    subnetwork_id = Column(String(40))
    gas = Column(BigInteger, default=0)
    payload = Column(LargeBinary, nullable=True)
    mass = Column(BigInteger)
    block_time = Column(BigInteger)
    is_accepted = Column(Boolean, default=False)
    accepting_block_hash = Column(String(64), nullable=True)
    accepting_block_blue_score = Column(BigInteger, nullable=True)
    accepting_block_time = Column(BigInteger, nullable=True)


Index("idx_transactions_block_time", Transaction.block_time)
Index("idx_transactions_accepting_block", Transaction.accepting_block_hash)
Index("idx_transactions_hash", Transaction.hash)


class TxOutput(Base):
    """Transaction output (renamed from TransactionOutput for REST API compatibility)."""
    __tablename__ = 'tx_outputs'

    id = Column(BigInteger, primary_key=True, autoincrement=True)
    transaction_id = Column(String(64))
    output_index = Column(Integer)
    amount = Column(BigInteger)
    script_public_key = Column(LargeBinary)
    script_version = Column(SmallInteger, default=0)
    script_type = Column(ScriptType)
    script_public_key_address = Column(String(128), nullable=True)
    is_spent = Column(Boolean, default=False)
    spending_tx_id = Column(String(64), nullable=True)
    spending_input_index = Column(Integer, nullable=True)


Index("idx_tx_outputs_tx", TxOutput.transaction_id)
Index("idx_tx_outputs_address", TxOutput.script_public_key_address)
Index("idx_tx_outputs_outpoint", TxOutput.transaction_id, TxOutput.output_index, unique=True)
Index("idx_tx_outputs_unspent", TxOutput.script_public_key_address, postgresql_where=(TxOutput.is_spent == False))


class TxInput(Base):
    """Transaction input (renamed from TransactionInput for REST API compatibility)."""
    __tablename__ = 'tx_inputs'

    id = Column(BigInteger, primary_key=True, autoincrement=True)
    transaction_id = Column(String(64))
    input_index = Column(Integer)
    previous_outpoint_hash = Column(String(64))
    previous_outpoint_index = Column(Integer)
    signature_script = Column(LargeBinary)
    sig_op_count = Column(Integer, default=0)
    sequence = Column(BigInteger, default=0)


Index("idx_tx_inputs_tx", TxInput.transaction_id)
Index("idx_tx_inputs_prevout", TxInput.previous_outpoint_hash, TxInput.previous_outpoint_index)
Index("idx_tx_inputs_outpoint", TxInput.transaction_id, TxInput.input_index, unique=True)


# Aliases for backward compatibility
TransactionOutput = TxOutput
TransactionInput = TxInput
