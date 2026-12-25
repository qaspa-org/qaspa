# Node and miner hosting: price and policy snapshot

**Observed:** 20 December 2026. **Status:** non-normative vendor source collection for existing RQ-18/19. Prices, stock, policies and marketplace listings change; verify the actual checkout and obtain provider confirmation for Qaspa before ordering. No provider, deployment, budget, network topology or launch mechanism is approved by this note. Vendor claims are not independent reliability tests.

## Node hosting candidates

Prices below are provider-advertised monthly rates; taxes, region, IPv4, setup and backup charges may differ. CPU and disk figures are plan specifications, not measured Qaspa capacity.

| Provider / plan | Snapshot price and resources | Policy evidence and limitations |
|---|---|---|
| [Contabo VPS 4](https://contabo.com/en-us/crypto/) | €6.40/month before VAT, monthly contract; 4 vCPU, 8 GB RAM, 100 GB SSD | [Provider supports crypto nodes](https://contabo.com/blog/can-i-use-contabo-servers-for-crypto/) and offers node images. [Mining is prohibited on VPS](https://docs.contabo.com/docs/servers-hosting/vps/). Confirm Qaspa node, public seed and external-miner bridge separately. |
| [Contabo VPS 6](https://contabo.com/en-us/crypto/) | €8.30/month before VAT, monthly contract; 6 vCPU, 12 GB RAM, 200 GB SSD | Same boundaries. [Pricing terms](https://help.contabo.com/en/support/solutions/articles/103000428079-contabo-cloud-server-pricing-overview): longer-term advertised discounts are conditional; tax varies. |
| [DataPasa VPS-4](https://datapasa.com/en/crypto-node-vps) | $12.16/month or $0.0167/hour advertised; 4 vCPU, 8 GB RAM, 128 GB NVMe | Markets blockchain nodes; verify actual pricing, public seed and bridge use. |
| [PartVPS BD-8](https://partvps.com/vps/blockchain-node) | From $12.90/month; 4 shared vCPU, 8 GB RAM, 100 GB SSD | Lists full nodes as welcome, but also prohibits “mining, proof-of-work”; clarify a non-mining PoW node and bridge in writing. |
| [Nymhost Offshore 8](https://nymhost.com/blockchain-node-vps/) | $13.49/month; 4 vCPU, 8 GB RAM, 160 GB NVMe | Markets crypto nodes; crypto payment. Confirm Qaspa, seed and bridge use. |
| [Silentum Pro](https://silentum.io/bitcoin-node-vps/) | $28.71/month; 6 vCPU, 8 GB RAM, 120 GB NVMe | Advertises Bitcoin node hosting and crypto payment; Qaspa use not confirmed. |
| [OBHost](https://www.obhost.net/acceptable-use) | No matched current plan price captured | AUP generally allows full nodes for personal wallet use and non-mining services within plan limits; standard VPS mining prohibited. Confirm public node/seed and mining bridge. |
| [Hetzner](https://www.hetzner.com/legal/terms-and-conditions/) | Not a confirmed node candidate | Section 8.3 prohibits mining applications; ordinary nodes are not explicitly named there. A [2022 representative statement](https://www.reddit.com/r/hetzner/comments/wucxs4/is_it_allowed_to_run_a_crypto_block_chain_node/) interpreted the policy to include nodes. No newer authoritative Qaspa-specific permission was found. Obtain written confirmation for node, seed and bridge separately; do not assume Testnet is exempt. |

## Mining candidates

| Candidate | Price / capacity snapshot | Policy and evidence limits |
|---|---|---|
| Existing PCs | No rental fee; electricity extra | CPU mining may be sufficient for a controlled low-difficulty functional test. Qaspa kHeavyHash hashrate and sustained block rate are not measured here. |
| ~~ServerDedi Ryzen 5 7600~~ | From $55/month advertised | **Do not use (checked 25 December 2026).** The domain was registered on 8 December 2026, the pages read name no company or address, payment is crypto-only, a delivered server is not refunded, and the site itself puts the market median at $213/month. Its AUP permits CPU mining, but that promise is worth nothing if the provider disappears. |
| [Contabo VDS S](https://contabo.com/en-us/vds-sc/) | €43.20/month advertised for first 24 months; 6 vCPU, 24 GB RAM; check full commitment, tax and renewal | [Provider states PoW mining allowed on VDS and Dedicated, prohibited on VPS](https://contabo.com/blog/can-i-use-contabo-servers-for-crypto/). VDS is virtual, not a whole physical server. Qaspa hashrate not measured. |
| [Contabo Ryzen 9 7900 dedicated](https://contabo.com/en-us/pricing/) | €109.65/month shown, 12 cores; out of stock when observed | Dedicated CPU mining permitted in provider guidance; price, tax and availability need rechecking. No Qaspa benchmark. |
| [NovoServe dedicated](https://portal.us.novoserve.com/store/promo) | US Xeon 4214, 12 cores, from $169/month excluding VAT | [Provider offers custom dedicated mining solutions](https://novoserve.com/knowledge-base/may-i-use-a-server-for-crypto-purposes); promotional plan compatibility and mining terms not confirmed. |
| [Mining Rig Rentals](https://www.miningrigrentals.com/rigs/kheavyhash) | Snapshot listing: 0.4 TH/s at 0.00000570 BTC/TH/day, approximately 0.00000228 BTC/day before fees and minimum duration | Marketplace offer, not guaranteed capacity. Check minimum rental, custom endpoint, share/job compatibility, region, seller and live quote. Rental does not establish hardware ownership or control of the provider. |
| [IceRiver KS0 Ultra](https://www.iceriver.io/product/iceriver-ks0-ultra/) | $129 purchase; advertised 0.4 TH/s, 100 W | PSU, shipping, tax and electricity extra. Manufacturer rating, not a Qaspa result. |
| [IceRiver KS7 Lite](https://www.iceriver.io/product/iceriver-kas-ks7-lite/) | $799 purchase; advertised 4.2 TH/s, 500 W | Power cable, shipping, tax and electricity extra. Manufacturer rating, not a Qaspa result. |
| [IceRiver KS5L](https://www.iceriver.io/product/iceriver-kas-ks5l/) | $1,299 purchase; advertised 12 TH/s, 3,400 W | Power, cooling and electrical capacity are significant; cable, shipping and tax extra. Manufacturer rating, not a Qaspa result. |

ASIC rates are kHeavyHash manufacturer ratings, not demonstrated Qaspa compatibility. At $0.10/kWh, 30 days of continuous operation at nominal power costs approximately $7.20, $36 and $244.80 respectively, excluding hosting and cooling. Before buying or renting, verify exact device/firmware and bridge compatibility, accepted Qaspa block, mature PQ reward and ordinary wallet spend. Rates from unrelated algorithms cannot be used as CPU kHeavyHash benchmarks.

## Illustrative test budget, not a launch specification

Two Contabo VPS 4 nodes at €6.40 each cost **€12.80/month before VAT**, plus electricity for an existing PC hosting a third node and two existing CPU miners. This assumes access to two PCs, suitable internet and a controlled low-difficulty test; it excludes domain, backups, extra addresses and hardware. Both VPS are one provider and are not independent failure domains. Adding a KS0 Ultra adds $129 upfront plus PSU/shipping/tax and roughly $7.20/month electricity at the example tariff. Do not add EUR and USD without a dated exchange rate.

These counts are exploratory, not minimums or proof of stability. No Qaspa public node hardware minimum, public-network CPU capacity, ASIC acceptance, provider permission for Qaspa bridge/seed, or production operating cost has been established. Slow-start, whitelists, identity caps and any new PoW mitigation are not approved; low initial hashrate does not prevent external mining on an open network. Mainnet counts cannot establish decentralization or security: assess independent operators, hardware owners, hashpower and actual network paths separately.

The public Testnet/Mainnet identity and bootstrap boundary remains P0-03/G1: approved fresh genesis and Chain-ID contract, Qaspa-specific seeds and cross-network rejection evidence must be qualified. This research does not select or implement that contract, infrastructure, a pool or a launch rule. Accepted Stage B remains solo-first, with pool accounting later after the PQ reward E2E.
