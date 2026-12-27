---
title: Post-quantum payments and wallet ownership
description: Learn what post-quantum signatures protect in Qaspa payments, why a fresh genesis matters, and what still needs qualification.
---

# Post-quantum payments and wallet ownership

Qaspa is building an independent digital cash network where a wallet uses post-quantum signatures to authorize payments from the first block. The purpose is to let people hold and verify their own money without inheriting a classical-wallet migration deadline.

## What does a signature protect?

A wallet holds private keys. When you spend, it signs the transaction; nodes verify the signature and the transaction rules before accepting it. A payment can have several inputs, and any unspent remainder can return to the wallet as **change**. Qaspa's Stage B design requires post-quantum authorization for payments, change and mining rewards. Backing up the keys remains the owner's responsibility.

Post-quantum means designed to resist attacks by both conventional computers and a future large-scale quantum computer. It does not mean that a quantum computer has already broken a live cryptocurrency, or that every part of a network is automatically safe. [NIST's ML-DSA standard](https://csrc.nist.gov/pubs/fips/204/final) defines a post-quantum digital-signature algorithm; using it does not certify Qaspa as a whole.

## Why a fresh genesis?

An independent genesis starts a separate ledger and monetary history. Qaspa does not copy balances or the classical monetary distribution of another chain. A holder is not asked to move an inherited classical balance into a new address under a threat of permanent loss of spendability. An inactive owner has not abandoned ownership.

This is the intended architecture and launch direction, not proof that every future upgrade will be risk-free. [Read the ownership vision](https://github.com/qaspa-org/qaspa#ownership-first-why-start-with-a-pq-genesis) and the [five-network evidence dossier](https://github.com/qaspa-org/qaspa/blob/master/docs/product/research/LEGACY_L1_PQ_TRANSITION_ECONOMICS_2026-12-11.md) for the comparative evidence and its limits.

## What is available to try?

The first operational test profile uses ML-DSA-44 per input; the Mainnet target is ML-DSA-87 per input. These are distinct profiles, not a claim that Mainnet is live or fully qualified. Public peers, independent network identity, wallet recovery and other release evidence must be checked against the [network status](/guide/network) and [launch checklist](/reference/generated/docs/product/launch_readiness_checklist).

Test coins have no monetary value and do not carry over to Mainnet. Start with [creating and backing up a test wallet](/pq-testnet-2/create-a-wallet), or read the [payment format](/reference/generated/docs/protocol/pq_payment_v1) for implementation details.
