from sqlalchemy import Column, String, Boolean, Integer, BigInteger, Index, Numeric, Float

from dbsession import Base


class Block(Base):
    __tablename__ = 'blocks'

    hash = Column(String(64), primary_key=True)
    accepted_id_merkle_root = Column(String(64))
    difficulty = Column(Float)
    is_chain_block = Column(Boolean, default=False)
    selected_parent_hash = Column(String(64))
    bits = Column(BigInteger)
    blue_score = Column(BigInteger)
    blue_work = Column(String(64))
    daa_score = Column(BigInteger)
    hash_merkle_root = Column(String(64))
    nonce = Column(Numeric(20, 0))
    pruning_point = Column(String(64))
    timestamp = Column(BigInteger)
    utxo_commitment = Column(String(64))
    version = Column(Integer)
    miner_address = Column(String)
    miner_info = Column(String)
    color = Column(String(16))


Index("block_chainblock", Block.is_chain_block)
Index("idx_blue_score", Block.blue_score)
Index("idx_daa_score", Block.daa_score)
Index("idx_blocks_timestamp", Block.timestamp)
