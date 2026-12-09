# encoding: utf-8

import asyncio
import os
from server import sio

# Accumulated stealth stats for periodic emission
STEALTH_STATS = {
    'period_start_daa': 0,
    'total_outputs': 0,
    'total_amount': 0,
    'block_count': 0,
}

# Lock for thread-safe access to STEALTH_STATS
STEALTH_LOCK = asyncio.Lock()

# Feature flag
EMIT_STEALTH_STATS = os.getenv('EMIT_STEALTH_STATS', 'true').lower() == 'true'


async def update_stealth_stats(stealth_count: int, stealth_amount: int, daa_score: int):
    """Update accumulated stealth stats from a new block"""
    global STEALTH_STATS

    async with STEALTH_LOCK:
        if STEALTH_STATS['period_start_daa'] == 0:
            STEALTH_STATS['period_start_daa'] = daa_score

        STEALTH_STATS['total_outputs'] += stealth_count
        STEALTH_STATS['total_amount'] += stealth_amount
        STEALTH_STATS['block_count'] += 1


async def emit_stealth_stats():
    """Emit current stealth stats and reset"""
    global STEALTH_STATS

    if not EMIT_STEALTH_STATS:
        return

    async with STEALTH_LOCK:
        if STEALTH_STATS['total_outputs'] > 0:
            emit_info = {
                'periodStartDaa': STEALTH_STATS['period_start_daa'],
                'totalStealthOutputs': STEALTH_STATS['total_outputs'],
                'totalStealthAmount': str(STEALTH_STATS['total_amount']),
                'blockCount': STEALTH_STATS['block_count'],
            }

            await sio.emit("stealth-stats", emit_info, room="stealth")

        # Reset stats (clear and repopulate to avoid reference issues)
        STEALTH_STATS['period_start_daa'] = 0
        STEALTH_STATS['total_outputs'] = 0
        STEALTH_STATS['total_amount'] = 0
        STEALTH_STATS['block_count'] = 0


async def get_current_stats():
    """Get current accumulated stats"""
    async with STEALTH_LOCK:
        return STEALTH_STATS.copy()
