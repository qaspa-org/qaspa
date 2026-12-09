# Qaspa — полный план синхронизации с актуальным Rusty Kaspa

> **Начать реализацию:** [единая точка входа для разработчика и агентов](./sync-inventory/START_HERE.md) — конкретная первая очередь, правила PR, проверки и Claude Code configuration.

> **Актуальная инструкция исполнителю:** [IMPLEMENTATION](./sync-inventory/IMPLEMENTATION.md), [DECISIONS](./sync-inventory/DECISIONS.md), [TEST_COMMANDS](./sync-inventory/TEST_COMMANDS.md) и [маршрут всех 172 upstream SHA](./sync-inventory/implementation-map.tsv). Они уточняют исторические §70–73/112–113/122: entry contracts, format freeze и runtime acceptance разделены.

> **Принятое направление продукта:** [канонический product plan](../product/README.md) из PR #24 и [D01–D19](../product/DECISION_REGISTER.md) имеют приоритет над ранними предложениями scope в этом документе. Полный B → совместимый invoice A, strict-PQ fresh genesis, 32-byte Chain ID и условный ML-DSA-44 уже приняты как направление; конкретные bytes, assurance и параметры закрываются по product gates. Toccata/SMT/ZK — отдельный выбор применимости, а не общий prerequisite B или скрытый prerequisite первого A.

> **Текущий source baseline:** `625fba6976268fe26ec49806ab3f97ab8fdecd85`; ledger **397 = 172 upstream + 225 Qaspa**. [CURRENT_BASELINE](./sync-inventory/CURRENT_BASELINE.md) объясняет 25 новых Qaspa commits, PR #22/#24 и частично уже присутствующий notification fix. Исторические 369/372 и прежние refs ниже остаются датированными snapshots.

> **Текущий результат аудита и пробного переноса:** [migration ledger и E2E evidence](./sync-inventory/VALIDATION.md). Этот отчёт и текущий TSV имеют приоритет над историческими счётчиками и CI snapshots ниже. Полный план описывает последующие пакеты миграции; их acceptance gates сохраняются.

> **Статус:** план реализации, не утверждение о выполненной синхронизации или production readiness.
> **Цель:** полностью обновить техническую основу Qaspa относительно актуального `kaspanet/rusty-kaspa`, сохранив необходимые изменения обеих сторон и не изменив случайно Qaspa consensus, economics, PQ policy, privacy или network identity.
> **Scope:** один репозиторий `qaspa-org/qaspa`; отдельная интеграционная ветка; один основной implementation PR после принятия плана.
> **Правило:** синхронизировать полезную техническую основу полностью; новые правила и функции сети Kaspa включать только после отдельного обоснования и проверки совместимости с Qaspa.

## 1. Executive decision

Рекомендуется **полная техническая синхронизация**, а не ограниченный cherry-pick нескольких очевидных исправлений и не переписывание Qaspa с нуля.

Полная синхронизация означает:

- обновить общую Rust/Kaspa основу, зависимости, инструменты и исправления;
- перенести актуальные security и correctness fixes;
- согласовать P2P, consensus, UTXO, mempool, transaction mass, serialization, storage, IBD, RPC, wallet и mining;
- сохранить и адаптировать уникальные изменения Qaspa;
- сохранить исходную историю и авторство обеих сторон;
- подтвердить результат тестами, сравнением старой и новой реализаций и независимым ревью.

Она **не означает**:
- автоматически принять Kaspa genesis, network defaults, emission, reward rules или activation heights;
- автоматически включить все новые covenant/opcode/consensus features;
- заменить PQ-путь обычным Schnorr;
- объявить существующий stealth spend PQ-safe без доказательств;
- переписать несвязанные компоненты или внедрять экспериментальные подсистемы без измеримой пользы.

Qaspa остаётся самостоятельной сетью и продуктом.

### Связанные документы — читать вместе с этим планом

- [Сверка миграционного плана с актуальным PQ invoice proposal и MVP audit](./RUSTY_KASPA_SYNC_RECONCILIATION.md) — текущие source-level уточнения, расхождения, review ledger progress и явные owner gates.
- [Current-master MVP/security/launch audit and API security fix — PR #20](https://github.com/qaspa-org/qaspa/pull/20) — актуальный аудит restored services и исправление IP spoofing в API; все остальные readiness gates остаются отдельными.
- [Historical MVP/security audit — PR #16](https://github.com/qaspa-org/qaspa/pull/16) — закрыт без merge на старой базе; использовать как историческое evidence, а не как актуальную реализацию.
- [Genesis v1 PQ one-time receive proposal — PR #19](https://github.com/qaspa-org/qaspa/pull/19) — отдельный кандидат дизайна, не утверждённая или production-qualified реализация.
- [Machine-readable source inventory](./sync-inventory/README.md) — pinned refs, полные tree manifests, commit ledger и overlap review ledger.

**Правило чтения:** этот документ сохраняет общую миграционную последовательность и историю; текущие START_HERE/IMPLEMENTATION/DECISIONS связывают её с принятым product plan. Reconciliation addendum фиксирует source findings и исторические конфликты. Если старый раздел этого плана расходится с source-verified addendum, сначала проверить обе версии на свежем baseline и устранить расхождение до начала зависимого work package. Ни один из документов не заменяет owner decision или independent cryptographic/protocol review.

## 2. Baseline, история и исходное состояние

### 2.1. Ранее проверенная точка сравнения

Предыдущий аудит зафиксировал:

| Объект | SHA |
|---|---|
| Qaspa master до восстановления сервисов | `e671e73775ea1a82fd066b29a162589edf77770a` |
| Rusty Kaspa upstream на момент аудита | `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` |
| Общий предок | `3be6630fea6eccc87c906b632f3cd1ec2152907a` |
| Последний upstream merge в старом Qaspa baseline | `3306e991e83f1d175dbe660cc962546648321569` |

В этой точке upstream имел 172 коммита после общего предка. Доступный GitHub Compare показывал до 300 файлов; оценка около 11,205 добавленных и 1,181 удалённой строки Rust/Proto относится только к возвращённой выборке. Она не является полной LOC-оценкой репозитория или трудозатрат.

### 2.2. Текущая точка Qaspa

Во время подготовки этого плана Qaspa master уже продвинулся до:

- `d32b0316c63b20b87f9bd3341f498c777317cc72`

В частности, ранее открытый PR #17 по восстановлению сервисов был интегрирован в master. Это изменение обязательно учитывать: services, explorer/API/indexer/socket/pool/faucet и связанные файлы не должны потеряться в sync.

PR #16 был закрыт без merge на старой базе; его audit findings сохранены как исторические evidence. Актуальная current-master редакция аудита и исправление API rate-limit spoofing продолжаются в PR #20. Не считать закрытие PR #16 исправлением его findings.

### 2.3. Обязательное обновление baseline перед реализацией

В начале реализации повторно получить:
- текущий Qaspa master SHA;
- текущий upstream master SHA;
- актуальные tags/release branches;
- открытые PR и их HEAD/base;
- все ветки Qaspa и последние sync branches;
- полный commit graph и merge bases;
- полный локальный diff обеих сторон.

Не использовать указанные выше SHA как неизменные цели. Это исторические anchors для воспроизводимости предыдущего аудита.

### 2.4. Recovery и сохранность

До любых интеграционных изменений:

1. Получить полный clone Qaspa и upstream.
2. Получить все remote refs/tags, включая не-default branches, относящиеся к Qaspa.
3. Зафиксировать baseline SHAs.
4. Сохранить независимый recovery bundle или зеркальный clone.
5. Проверить восстановление bundle в отдельный каталог.
6. Сохранить незакоммиченные изменения, stash и worktree, если они существуют.
7. Сверить список tracked/untracked/ignored файлов, которые относятся к проекту.
8. Сохранить локальные сервисные репозитории и recovery artifacts, относящиеся к PR #17.
9. Не включать секреты, локальные credentials, caches, build outputs и private environment files.
10. Не переписывать авторство upstream-коммитов и не обходить hooks.

**Gate 0:** обе исходные линии можно восстановить независимо; ни один существующий PR/branch не потерян; зафиксированы baseline build/test results.

## 3. Неизменяемые инварианты Qaspa

Эти инварианты определяют, как разрешать конфликты и оценивать upstream изменения.

### 3.1. Network identity и genesis

Сохранить и отдельно квалифицировать:
- уникальный Qaspa genesis block и hash;
- уникальный NetworkId / NetworkType;
- Qaspa address prefix;
- DNS seeders и peer defaults;
- network-specific RPC defaults;
- activation schedule;
- genesis timestamp/parameters;
- chain identity в wallet, CLI, explorer, bridge и SDK.

PR #16 отметил риск наследования Kaspa genesis/DNS seeders/network type/address prefix в текущих параметрах. Проверить эти места по свежему коду и устранить до mainnet freeze. Нельзя считать, что fork автоматически получил независимую сетевую идентичность.

### 3.2. Economics и consensus policy

Сохранить Qaspa-specific:
- emission schedule;
- subsidy/reward calculation;
- coinbase construction;
- reward maturity;
- fee policy, если она является consensus-sensitive;
- DAA/blockrate/GHOSTDAG parameters;
- PoW choice and parameters;
- activation points;
- block/transaction limits;
- consensus-visible script policy.

Любое изменение этих параметров должно иметь отдельное обоснование и тестовые vectors. Upstream default не является автоматически корректным значением Qaspa.

### 3.3. PQ spending

Для каждого UTXO, который Qaspa называет PQ-protected:
- consensus spend validation обязана требовать согласованную ML-DSA-проверку;
- отсутствующая/невалидная подпись отклоняется;
- неверный parameter set отклоняется;
- fallback на Schnorr/ECDSA запрещён;
- кошелёк не является единственной точкой enforcement;
- одинаковые данные дают одинаковый результат на всех узлах.

Нужно различать ML-DSA primitive, wallet integration, output construction и consensus enforcement. Наличие crate или master account само по себе не доказывает PQ-защиту всех средств.

### 3.4. Privacy

Сохранить и проверить:
- stealth key derivation;
- ECDH;
- one-time outputs;
- view tags;
- wallet scanning;
- spending;
- recovery/import;
- защиту секретов и приватных метаданных.

Текущий аудит PR #16 выявил, что stealth spend path использует secp256k1/Schnorr. Такой spend нельзя представлять как PQ-safe. До появления независимо проверенной PQ-safe схемы он должен быть отключён/ограничен для средств, подпадающих под обязательную PQ policy. Сохранить исходные разработки и историю, не теряя возможность дальнейшего развития.

Stealth receiver unlinkability не равна полной анонимности: sender, amount, transaction graph, timing и network metadata могут оставаться видимыми. Не завышать privacy claims.

### 3.5. Mining

Сохранить утверждённый PoW (в текущем плане предполагается kHeavyHash), Qaspa coinbase/payout semantics и цель совместимости с существующими ASIC/Stratum clients. Но:
- проверить bridge и node integration;
- проверить реальные shares/jobs/blocks;
- проверить размер miner payout script с PQ форматом;
- не считать dev miner agent production miner;
- не считать Stratum Bridge полноценным pool payout accounting;
- явно учитывать ранний low-hashrate / 51% attack risk.

Смена PoW или переход к merge-mining — отдельное архитектурное решение, не часть автоматического upstream sync.

### 3.6. Serialization, state и compatibility

Не допустить незаметного изменения:
- transaction IDs;
- block/header hashes;
- wire message interpretation;
- script version semantics;
- UTXO state;
- database encoding/schema;
- wallet backup formats;
- RPC/gRPC/wRPC contracts;
- fee/mass calculation.

Любой breaking change требует явной Qaspa migration/activation policy.

## 4. Полный аудит обеих линий

### 4.1. Upstream inventory

Получить полный список всех upstream commits после общего предка, включая:
- merge commits и их ancestry;
- file additions/deletions/renames;
- новые crates и зависимости;
- изменения публичных API;
- consensus changes;
- security/correctness fixes;
- tests/fixtures/benchmarks;
- workflows/build scripts;
- docs и release notes.

Не полагаться на GitHub Compare response, если он ограничивает число файлов. Использовать локальный Git graph/diff, а GitHub API — для cross-check и ссылок.

### 4.2. Qaspa inventory

Получить полный список всех Qaspa-side commits и изменений после общего предка, включая:
- ML-DSA;
- FFI;
- stealth;
- transaction/script extensions;
- wallet and CLI;
- consensus/network params;
- transaction mass;
- mining/bridge;
- testnet/miner/controller;
- restored services из PR #17;
- explorer/API/indexer/socket/pool/faucet;
- workflows/build;
- docs and tests.

Не ограничивать аудит известными crypto crates. Любое уникальное изменение Qaspa может находиться в обычном upstream файле.

### 4.3. File overlap

Предыдущая выборка выявила 36 общих изменённых путей. Это не означает 36 текстовых merge conflicts, но все пересечения требуют семантического review.

Особенно чувствительны:
- `consensus/core/src/mass/mod.rs`;
- `consensus/core/src/config/params.rs`;
- `consensus/core/src/sign.rs`;
- `consensus/client/src/transaction.rs`;
- `consensus/client/src/utxo.rs`;
- `crypto/addresses/src/*`;
- `crypto/txscript/src/*`;
- Cargo workspace/lockfile;
- bridge/mining/network configuration.

Проверить и изменения, не пересекающиеся по путям: upstream может добавлять новую обязательную защиту в новом файле или crate.

### 4.4. Классификация каждого изменения

Каждый upstream commit/file и каждый Qaspa-side change получает одну метку:

- **PORT** — переносить без существенной адаптации;
- **ADAPT** — переносить с изменениями для Qaspa;
- **KEEP-QASPA** — оставить Qaspa реализацию;
- **REPLACE-WITH-UPSTREAM** — upstream уже имеет эквивалентную/лучшую реализацию, но требуется доказать сохранность поведения;
- **SKIP-MVP** — отложить, с объяснением причины;
- **REVIEW-REQUIRED** — пока недостаточно evidence.

Запись должна содержать: SHA/path, назначение, затронутые подсистемы, consensus impact, PQ/privacy impact, data/API impact, решение, evidence/tests и статус.

Security/correctness fix нельзя пометить SKIP только потому, что его сложно переносить. Нужна конкретная причина и оценка риска.

## 5. Стратегия интеграции

### 5.1. Интеграционная ветка

Создать отдельную ветку от свежего Qaspa master. Master не менять до завершения gates.

Рекомендуемый подход — сохранить upstream ancestry и объединить линии контролируемо, а не делать 172 независимых cherry-pick без необходимости. Но сам merge не является завершением синхронизации.

Если чистый merge слишком широко смешивает несовместимые consensus изменения, разрешается staged integration по логическим подсистемам с сохранением исходных refs и документированным ancestry. Нельзя переписывать upstream authorship.

### 5.2. Порядок интеграции

1. Baseline, recovery, branch/PR inventory.
2. Full upstream/Qaspa diff classification.
3. Cargo workspace, dependencies, toolchain.
4. Common utilities/build/logging.
5. P2P and connection lifecycle.
6. Consensus core / DAG / DAA / pruning.
7. Transaction core / scripts / signatures.
8. UTXO / mempool / coinbase / mining manager.
9. Transaction mass / fee / serialization.
10. IBD / storage / database.
11. RPC / protocol / SDK.
12. Wallet / ML-DSA / stealth integration.
13. Stratum bridge / ASIC qualification.
14. Restored Qaspa services and end-to-end integration.
15. Final differential tests, independent review, merge readiness.

Независимые направления можно вести параллельно, но файлы с общим владельцем и consensus-sensitive решениями должны интегрироваться последовательно.

### 5.3. Конфликты

Для каждого конфликтного участка:
1. Сохранить upstream и Qaspa варианты.
2. Установить intent обеих сторон.
3. Определить consensus/data/security impact.
4. Выбрать минимальное решение, сохраняющее необходимые свойства.
5. Добавить/обновить тест, который отличает корректное поведение от регрессии.
6. Зафиксировать краткое решение с ссылками на исходные commits.

Отсутствие текстового конфликта не доказывает отсутствие semantic conflict. И наоборот, текстовый конфликт не означает необходимость большого рефакторинга.

## 6. Подробный scope по подсистемам

### 6.1. Cargo workspace, dependencies, toolchain — P0/P1

Проверить:
- workspace members и features;
- Rust edition/MSRV;
- Cargo.lock;
- build scripts;
- native/WASM/FFI targets;
- RocksDB and native dependencies;
- crypto crates;
- RNG;
- unsafe dependencies;
- transitive advisories;
- reproducible build inputs.

Переносить необходимые security fixes и совместимые версии. Не обновлять unrelated dependencies без причины. Не удалять Qaspa crates из workspace. Проверить, что ML-DSA и stealth dependencies не заменены несовместимыми upstream версиями.

**Gate:** все заявленные MVP targets собираются; lockfile разрешён; Qaspa crates присутствуют; dependency changes объяснены.

### 6.2. P2P, connection manager, address manager — P0

Согласовать:
- message framing;
- maximum message size;
- decompression limits;
- parent/count limits;
- connection quotas;
- peer lifecycle;
- timeouts/backpressure;
- malformed messages;
- peer reject/ban;
- reconnect;
- duplicate/replay behavior;
- memory/CPU bounds;
- shutdown/resource cleanup;
- metrics cardinality.

Проверить upstream ограничения, включая изменения максимального размера P2P messages. Не копировать лимиты механически: они должны быть согласованы с максимальными Qaspa blocks, transactions, scripts и PQ signatures. Но не оставлять старые чрезмерные лимиты без доказательства необходимости.

Tests: oversized frame, decompression bomb, malformed payload, invalid parent count, connection churn, peer ban/reconnect, resource exhaustion, shutdown and leak tests.

**Gate:** внешние входы ограничены, malformed inputs отклоняются, допустимый Qaspa traffic проходит.

### 6.3. BlockDAG, GHOSTDAG, DAA, consensus pipeline — P0

Проверить:
- header/block validation;
- GHOSTDAG ordering;
- merge set;
- reachability;
- virtual state;
- DAA score and difficulty;
- timestamp rules;
- block acceptance/rejection;
- coinbase/subsidy;
- pruning point and proof;
- consensus state transitions;
- historical compatibility.

Для каждого изменения определить, меняет ли оно consensus result или только внутреннюю производительность/API. Любое влияние на block validity, ordering, DAA, reward, UTXO или activation — direct consensus change и требует Qaspa-specific decision.

Не включать Kaspa activation heights, genesis, network params и covenant rules автоматически.

Tests:
- deterministic vectors;
- same input DAG -> same ordering/state;
- invalid block rejection;
- fork/reorg cases;
- DAA boundary cases;
- historical activation boundaries;
- independent node state equality;
- restart/recovery consistency.

**Gate:** нет необъяснённого расхождения consensus между старой reference версией (для неизменённых правил) и интегрированной Qaspa.

### 6.4. Transaction core, scripts, signatures — P0

Согласовать:
- transaction/input/output model;
- script public key versions;
- script engine;
- sighash and signature hash;
- transaction IDs;
- serialization/field ordering;
- signature verification;
- coinbase rules;
- max counts and lengths;
- script resource limits.

ML-DSA должен оставаться отдельным явно определённым PQ path с consensus enforcement. Не менять стандартный Schnorr path так, чтобы PQ checks обходились или применялись к неверным script types.

Проверить текущие ограничения на coinbase miner script и размер ML-DSA key/script. Не решать это простым увеличением лимита без анализа wire format, transaction/block mass, block propagation и DoS bounds. Выбрать и протестировать конкретный payout design до genesis freeze.

Tests: FIPS vectors, wrong-level key/signature, invalid signature, missing signature, malformed scripts, oversized payload, sighash vectors, transaction ID stability, coinbase admission and script version compatibility.

### 6.5. Transaction mass, storage mass, fees — P0

Сравнить upstream и Qaspa формулы:
- tx bytes;
- script public key bytes;
- sigops;
- storage mass;
- PQ public key/signature overhead;
- stealth output overhead;
- maximum transaction/block mass;
- wallet fee estimation.

Не допустить double counting или undercounting PQ payload. Wallet estimate и consensus acceptance должны использовать согласованные правила.

Создать небольшой golden corpus: обычная tx, PQ tx, multi-input, maximum-size, invalid and boundary transactions; для каждой зафиксировать mass, fee и expected acceptance.

**Gate:** нельзя обойти limits через PQ/script payload; wallet не занижает необходимую комиссию; одинаковая tx даёт одинаковый mass.

### 6.6. UTXO, mempool, coinbase, mining manager — P0

Перенести актуальные correctness/security fixes:
- coinbase rejected from mempool;
- duplicate inputs;
- double-spend checks;
- UTXO lookup/spend/create;
- mempool admission/eviction;
- dependency/conflict handling;
- reorg behavior;
- transaction relay;
- template selection;
- fee/mass ordering.

Сохранить Qaspa reward logic и PQ payout. Проверить, что upstream mempool policy не отклоняет легальные Qaspa transactions и не пропускает invalid PQ spends.

Tests: coinbase rejection, double spend, conflicting tx, reorg, mempool restart, invalid PQ signature, reward maturity, block template and payout validation.

### 6.7. Pruning, IBD, sync, storage — P0/P1

Проверить:
- chunked IBD and protocol compatibility;
- download/validation limits;
- pruning proof invariants;
- pruning point handling;
- UTXO reconstruction;
- database schema/version;
- interrupted sync/resume;
- disk exhaustion;
- low-I/O tradeoffs;
- storage migration/recovery.

Переносить необходимые correctness/security improvements. Experimental stores и `lowio` включать только если benchmark подтверждает пользу и memory limits приемлемы. Не создавать новую storage architecture без доказанной необходимости.

Tests: fresh sync from genesis, interrupted sync, restart/resume, pruning proof, UTXO equality, corrupted/incomplete DB recovery and disk pressure.

### 6.8. Protocol versions, RPC, gRPC, wRPC — P1

Проверить:
- P2P protocol versions;
- chunked IBD negotiation;
- RPC/gRPC/wRPC methods and messages;
- subscription behavior;
- serialization;
- error handling;
- network identity in defaults;
- CLI/wallet API consumers.

Protocol v11 и chunked IBD оценить как полезные кандидаты, но включать после проверки, что все Qaspa nodes согласованно поддерживают выбранный набор versions. Не заявлять compatibility без interoperability tests.

### 6.9. Wallet, address, SDK — P0/P1

Сохранить Qaspa wallet crates, key handling, ML-DSA account work, stealth scanning code и CLI integrations.

Переносить полезные upstream improvements:
- UTXO pagination;
- `get_utxos_by_addresses_v2`;
- incremental wallet sync;
- fee calculation;
- address parsing;
- transaction construction;
- recovery and RPC error handling.

Проверить полный flow:
1. Create wallet and backup.
2. Restore wallet.
3. Derive Qaspa PQ address.
4. Receive actual Qaspa mining reward.
5. Wait for maturity.
6. Build PQ transaction.
7. Calculate correct mass/fee.
8. Sign with ML-DSA.
9. Broadcast and confirm.
10. Restart wallet and verify state.

PR #16 указывает, что наличие ML-DSA account не доказывает generic signer, fee/mass estimator и coinbase-to-spend flow. Это должно быть проверено на свежем коде, а не принято как уже исправленное.

### 6.10. Mining / Stratum Bridge — P0

Синхронизировать bridge security and correctness fixes. Проверить:
- Path Traversal;
- CLOSE_WAIT and resource leaks;
- Prometheus cardinality;
- connection limits;
- share validation;
- job lifecycle;
- stale jobs;
- extranonce;
- reconnect;
- difficulty/target;
- payout address parsing;
- coinbase payload/script limits;
- block submission and acceptance.

Не считать testnet miner agent production ASIC client или pool. Для реального qualification проверить hardware/ASIC client -> bridge -> Qaspa node -> accepted block -> coinbase reward -> maturity -> PQ spend. Pool accounting/payout distribution — отдельный компонент, если он входит в launch model.

### 6.11. ML-DSA, stealth, privacy — P0 preservation

ML-DSA:
- parameter set decision;
- key generation/storage/backup;
- signing and verification;
- serialization;
- FFI/WASM/native;
- zeroization;
- error handling;
- consensus script integration;
- no downgrade;
- cross-node deterministic verification.

Stealth:
- ECDH/key derivation;
- one-time output;
- view tags;
- scanning;
- spend;
- restore;
- metadata leakage;
- PQ compatibility.

Не заменять Qaspa crypto implementation механически. Проверить primitive provenance/version, known-answer vectors, malformed inputs and side-channel-sensitive operations. AI code review не заменяет независимую криптографическую экспертизу.

### 6.12. Restored services and auxiliary repositories — P1

Сохранить изменения PR #17:
- explorer;
- API;
- indexer;
- socket;
- pool/faucet components;
- Compose and E2E;
- documentation and source history.

Проверить, что новые RPC/protocol/network types не ломают эти сервисы. Не переписывать сервисы в рамках Rust core sync. Интегрировать только необходимые контрактные изменения и тестировать сервисы по их фактическому scope. Учитывать отдельные лицензии и upstream происхождение восстановленных компонентов.

## 7. Новые upstream функции: политика MVP

| Возможность | Решение |
|---|---|
| P2P hardening and message bounds | Перенести и адаптировать |
| Protocol v11 / chunked IBD | Перенести после compatibility review |
| Pruning invariants | Перенести обязательные correctness changes |
| UTXO pagination / v2 lookup | Перенести, если совместимо с wallet/services |
| `lowio` | Benchmark; включить только при доказанной пользе |
| Toccata/covenants | Разобрать consensus dependencies; не активировать автоматически |
| New covenant opcodes/lookup | SKIP-MVP без прямой необходимости |
| no_std consensus components | SKIP-MVP, если не требуется target |
| Experimental SMT stores | REVIEW; не внедрять только из-за новизны |
| Wallet/fee improvements | Перенести после PQ-aware tests |
| New APIs/CLI helpers | Перенести только полезные и совместимые |

Полная техническая синхронизация означает, что новые upstream commits не остаются без оценки. SKIP-MVP — это осознанное решение, а не пропущенное изменение.

## 8. Dependency и API compatibility policy

Для каждого dependency/API change:
- определить минимальную необходимую версию;
- проверить MSRV и target compatibility;
- проверить license/advisory/unsafe surface;
- проверить downstream crates;
- обновить lockfile;
- зафиксировать breaking changes;
- добавить tests для affected consumers.

Не проводить unrelated dependency refresh или массовый rename ради чистоты diff. Сохранять public API там, где нет веской причины менять его. Если upstream API существенно изменился, адаптировать Qaspa consumers в рамках одного согласованного изменения.

## 9. Сравнительная и adversarial тестовая программа

### 9.1. Baseline

До изменений запустить:
- cargo check/build на поддерживаемых targets;
- тесты затрагиваемых crates;
- PQ/stealth tests;
- consensus/UTXO/mempool tests;
- wallet tests;
- bridge tests;
- devnet/network tests;
- service tests для PR #17.

Сохранить команды, toolchain, logs, test counts и failures. Baseline failure не приписывать синхронизации.

### 9.2. Targeted tests

После каждого логического блока запускать его тесты. Это локализует ошибки и позволяет параллельно работать над независимыми подсистемами. Не ждать полного CI для несвязанных задач, но не объявлять подсистему готовой без targeted evidence.

### 9.3. Differential tests

Использовать старый Qaspa как reference для сценариев, где поведение должно остаться прежним:
- genesis identity;
- DAG ordering;
- DAA/difficulty;
- block acceptance;
- transaction IDs;
- script validation;
- UTXO state;
- coinbase/rewards;
- transaction mass/fees;
- wallet receive/spend;
- stealth scanning/spending (только если сценарий поддержан и безопасен).

Если upstream fix намеренно меняет результат, зафиксировать ожидаемое отличие и причину. Не принимать unexplained divergence.

### 9.4. Multi-node E2E

Несколько независимых узлов и независимые datadirs:
1. Start fresh Qaspa network.
2. Verify unique Qaspa genesis/network identity.
3. Connect peers.
4. Mine and propagate blocks.
5. Submit normal and PQ transactions.
6. Verify consensus and UTXO state on every node.
7. Test disconnect/reconnect.
8. Restart a node and resume sync.
9. Test malformed/oversized peer messages.
10. Mine Qaspa reward.
11. Wait for maturity.
12. Spend with ML-DSA.
13. Restore wallet and verify the same funds/state.
14. Compare final consensus/UTXO snapshots.

Process-alive/RPC-smoke scripts не являются monetary E2E. Исторические sample outputs и docs не являются evidence текущего PASS.

### 9.5. Fuzz/resource/security tests

Проверить входные границы:
- P2P frames and decompression;
- transaction/script/signature parsing;
- oversized PQ payloads;
- integer overflow/underflow;
- mempool conflicts/floods;
- peer churn;
- storage interruption/recovery;
- serialization round-trip and malformed fields.

Использовать существующие harnesses; добавлять только недостающие fuzz targets. Не создавать новую test framework без необходимости.

### 9.6. Performance benchmarks

Измерить до/после:
- P2P propagation p50/p95;
- IBD throughput and peak memory;
- block validation CPU;
- ML-DSA verify throughput;
- transaction mass/fees;
- mempool memory;
- storage write/read and recovery;
- bridge share/job throughput.

Включить PQ transaction workloads и realistic block sizes. Не обещать TPS/latency без измерений.

## 10. Десять кругов ревизии

Каждый круг — отдельная проверка плана и текущего diff. Найденные замечания исправляются или получают чёткое обоснование; формальное перечитывание не засчитывается.

1. **Scope/architecture:** нет ли ненужного переписывания, смешения независимых продуктов и over-engineering.
2. **History/completeness:** учтены ли все upstream/Qaspa commits, deletions, renames, branches, restored services.
3. **Consensus:** не изменились ли genesis, DAA, GHOSTDAG, reward, block validity, activation или UTXO semantics.
4. **Security:** не потеряны ли upstream security fixes; нет ли новых DoS/resource issues.
5. **PQ:** каждый protected spend требует ML-DSA; нет downgrade/fallback; проверены coinbase and script size.
6. **Privacy:** stealth and wallet scanning сохранены; ограничения и metadata leakage честно обозначены.
7. **Mining/economics:** PoW, ASIC, Stratum, rewards, difficulty и 51% risk согласованы.
8. **Data/API:** serialization, IDs, database, RPC, protocol versions, wallet backups совместимы.
9. **Testing/evidence:** каждый критический claim подтверждён реальным тестом/log/benchmark; smoke не выдаётся за E2E.
10. **Adversarial simplicity review:** попытаться найти путь потери средств, consensus split, PQ bypass, потерю Qaspa-side изменений или ненужную сложность; удалить лишнее.

Для каждого круга сохранить короткий checklist: findings, fixes, unresolved decisions, reviewer. Consensus/PQ conclusions должны быть независимо перепроверены агентом, который не выполнял соответствующий перенос. ИИ-ревью не заменяет независимую криптографическую экспертизу.

## 11. Порядок параллельной работы ИИ-агентов

Параллелить анализ и независимые подсистемы, а не совместное редактирование одних файлов.

Роли:
- **Coordinator/integrator:** baseline, integration branch, conflict ownership, final decisions.
- **Upstream auditor:** complete commit/file inventory and classification.
- **Consensus auditor:** DAG, DAA, UTXO, pruning, coinbase.
- **Security auditor:** P2P, arithmetic, serialization, resource limits.
- **PQ auditor:** ML-DSA, signature enforcement, downgrade paths.
- **Privacy auditor:** stealth, scanning, wallet and metadata.
- **Mining auditor:** PoW, bridge, Stratum, ASIC.
- **Integration/E2E auditor:** builds, multi-node, services, regression evidence.
- **Independent reviewer:** adversarial final review.

Правила:
- Один владелец integration branch.
- Для каждого критического файла определить одного implementer.
- Другие агенты дают review/findings, не пушат параллельно в тот же участок.
- Consensus-sensitive решения согласовываются до интеграции.
- Не назначать reviewers автоматически.
- Не считать queued/skipped CI PASS.
- Не повторять уже успешные тесты без причины.
- Ожидание CI не блокирует независимые задачи.

## 12. Этапы и acceptance gates

| Этап | Deliverable | Acceptance gate |
|---|---|---|
| 0. Baseline/recovery | refs, bundle, build/test baseline | восстановление проверено |
| 1. Full inventory | complete commits/files matrix | нет необъяснённых изменений |
| 2. Workspace/deps | обновлённая база | supported targets build |
| 3. P2P/security | network hardening | malformed/resource tests PASS |
| 4. DAG/consensus | согласованный consensus | differential vectors PASS |
| 5. Tx/scripts/UTXO/mempool | денежный путь | PQ/coinbase/double-spend PASS |
| 6. Mass/fees/serialization | единые правила | golden vectors PASS |
| 7. IBD/pruning/storage | sync/recovery | fresh sync/restart/state equality PASS |
| 8. Mining/bridge | mining integration | accepted block/reward E2E PASS |
| 9. Wallet/RPC/services | рабочие consumers | PQ receive/send/restore E2E PASS |
| 10. Final qualification | полный evidence report | CI + independent APPROVED |

Независимые этапы можно выполнять параллельно. Нельзя обходить acceptance gate для включения спорной consensus policy.

## 13. Definition of Done

Синхронизация готова к merge только когда:

- [ ] Исходные refs и recovery проверены.
- [ ] Все upstream commits/files классифицированы.
- [ ] Все Qaspa-side changes учтены.
- [ ] PR #17 services сохранены и проверены.
- [ ] Нет необъяснённых deletions/renames.
- [ ] Dependency graph и supported builds проходят.
- [ ] P2P/security/resource tests PASS.
- [ ] Consensus differential tests не имеют необъяснённых расхождений.
- [ ] Genesis/network identity Qaspa подтверждены.
- [ ] Coinbase, rewards, UTXO, mempool и maturity корректны.
- [ ] PQ-protected spends не имеют Schnorr fallback.
- [ ] ML-DSA parameter set и payout/script-size design решены.
- [ ] Stealth ограничения честно обозначены; unsafe path не включён в PQ spend.
- [ ] Transaction mass/fees корректны для PQ.
- [ ] Serialization, IDs, storage, RPC и wallet formats проверены.
- [ ] Fresh IBD, interruption, restart, pruning/recovery PASS.
- [ ] Mining bridge -> accepted block -> reward -> maturity -> PQ spend E2E PASS.
- [ ] Wallet create/backup/restore/receive/send E2E PASS.
- [ ] Service integration tests PASS.
- [ ] Обязательные CI checks PASS; queued/skipped не считаются PASS.
- [ ] Десять ревизий выполнены; критические findings закрыты.
- [ ] Независимое ревью APPROVED.
- [ ] Документация соответствует реальному состоянию.
- [ ] После merge проверены main HEAD и post-merge checks.

Этот DoD не равен автоматическому разрешению mainnet. Перед запуском отдельно квалифицировать hashpower/51% risk, genesis/network freeze, независимую криптографическую проверку и воспроизводимый release.

## 14. Границы scope и явные non-goals

Входит:
- полная техническая синхронизация upstream;
- security/correctness fixes;
- сохранение Qaspa-side changes;
- Qaspa consensus/network/economics;
- ML-DSA enforcement;
- сохранение stealth implementation и безопасных ограничений;
- mining/Stratum integration;
- wallet/RPC/IBD/storage;
- restored services integration;
- regression/E2E and documentation.

Не входит без отдельного решения:
- полная sender anonymity;
- confidential amounts;
- Curve Trees или новая proof system;
- смена PoW;
- автоматическая активация всех covenant/Toccata features;
- переписывание wallet/explorer/pool с нуля;
- экспериментальная storage architecture без benchmark;
- массовый рефакторинг несвязанных crates;
- изменение emission/genesis ради простоты merge.

Если аудит докажет, что дополнительная задача обязательна для безопасности MVP, её можно добавить с точным обоснованием, влиянием и owner decision. Нельзя незаметно расширять scope.

## 15. Открытые решения, которые нужно подготовить владельцу

Не блокируют независимый аудит и техническую работу, но должны быть решены до соответствующего protocol freeze:

1. ML-DSA parameter set и финальный PQ spend/output format.
2. Qaspa unique genesis/network identity and activation policy.
3. Coinbase payout script design при ограничениях размеров.
4. MVP policy для stealth spend: отключить до PQ-safe дизайна или отдельно утвердить безопасную схему.
5. Сохранение kHeavyHash с явным hashpower risk либо отдельное PoW/merge-mining решение.

Для каждого подготовить 2–3 реалистичных варианта, trade-offs, code impact, test evidence и recommendation. Не просить владельца принять абстрактное решение без анализа.

## 16. PR и delivery process

- Этот документ — отдельный documentation Draft PR.
- Implementation — отдельная интеграционная ветка после review плана.
- Один основной implementation PR в пределах репозитория.
- Промежуточные коммиты группировать по логическим подсистемам.
- Пушить завершённые изменения; не копить огромный локальный diff.
- Не назначать reviewers автоматически.
- Не обходить branch protection.
- Получить независимый APPROVED до merge.
- Не считать очереди CI/runner/deploy блокировкой; продолжать независимую работу.
- После merge проверить фактический master SHA, required checks и состояние сервисов.

## 17. Оценка

Ориентир 2–4 недели при активном использовании ИИ — предварительная гипотеза, а не обещание и не доказательство готовности. Срок уточняется после полного local diff inventory и первых compatibility spikes по consensus, PQ, coinbase и transaction mass.

Нельзя оценивать трудозатраты суммой LOC: часть upstream заменяет существующий код, часть — tests/config/docs, часть требует глубокой семантической адаптации.

Главные факторы неопределённости:
- Qaspa network identity/genesis;
- PQ coinbase/output format;
- stealth spend incompatibility;
- transaction mass/fees;
- upstream consensus/storage changes;
- restored services and historical local sources;
- ASIC/bridge qualification.

## 18. Финальное правило

**Синхронизировать техническую основу полностью; сохранять и проверять Qaspa-специфичные правила; новые сетевые функции включать только осознанно.**

Успех измеряется не количеством перенесённых строк, а отсутствием потери изменений обеих сторон, отсутствием необъяснённого consensus drift, обязательной PQ-проверкой защищённых расходов и практичным MVP без лишней сложности.


## 19. Результаты десяти предварительных ревизий этого плана

Эти ревизии относятся к документу и его scope, а не к ещё не выполненной реализации. При реализации все десять проверок повторяются на фактическом diff и evidence.

| Круг | Что критически перепроверено | Исправление/уточнение в плане |
|---|---|---|
| 1. Scope and architecture | Не превращается ли синхронизация в переписывание Qaspa или создание второй архитектуры | Зафиксированы одна integration branch, один основной implementation PR, reuse upstream и явные non-goals |
| 2. History and completeness | Не потеряются ли Qaspa-side changes, ветки, удалённые файлы и восстановленные сервисы | Добавлены полный Git inventory, recovery bundle, PR #17 services и проверка deletions/renames |
| 3. Consensus | Не наследуются ли случайно Kaspa genesis, NetworkId, activation, subsidy или covenant rules | Вынесены отдельные Qaspa network/economics invariants и consensus gate |
| 4. PQ security | Может ли ML-DSA быть обойдён обычной подписью; доказана ли защита coinbase payout | Запрещён fallback; отдельно вынесены coinbase/script size design и end-to-end reward-to-spend |
| 5. Privacy | Не называем ли Schnorr-based stealth spend постквантовым и не обещаем ли полную анонимность | Уточнены реальные privacy guarantees и временное ограничение небезопасного spend path |
| 6. Network security | Не создадут ли слишком большие или слишком малые лимиты DoS либо отказ легитимным PQ transactions | Лимиты должны согласовываться с Qaspa block/tx/script constraints и покрываться resource tests |
| 7. Data/API compatibility | Не сломаются ли transaction IDs, serialization, UTXO, DB, wallet backups и RPC | Добавлены golden vectors, state equality, migration/recovery и consumer compatibility checks |
| 8. Mining and economics | Не смешаны ли Stratum Bridge, miner agent и pool; доказана ли ASIC совместимость | Разделены bridge, ASIC qualification и pool accounting; добавлен реальный reward maturity + PQ spend flow |
| 9. Testing and evidence | Не выдаются ли smoke tests, старые CI или документационные примеры за E2E | Требуются fresh baseline, multi-node monetary E2E, реальные logs/results и актуальные CI |
| 10. Simplicity and delivery | Не создаём ли лишние framework/PR/рефакторинги и не блокируем ли независимую работу | Добавлены non-goals, targeted tests, параллельная работа с одним владельцем integration branch и один implementation PR |

### Проверка актуальности документа

- Документ создан в отдельной ветке от Qaspa master `d32b0316c63b20b87f9bd3341f498c777317cc72`, то есть после интеграции восстановления сервисов PR #17.
- Документ не меняет runtime code, consensus parameters, dependencies или genesis.
- PR #16 закрыт без merge; его findings остаются историческим evidence. PR #20 переносит аудит на current master и включает API rate-limit fix.
- Приведённые upstream/Qaspa SHAs в разделе 2 — исторические anchors предыдущего сравнения. Перед implementation требуется обновить оба HEAD и выполнить полный local Git inventory.
- Десять ревизий документа не являются десятью ревизиями реализации и не заменяют независимое ревью кода.



### 2.5. Проверенные HEAD при создании Draft PR (2026-12-04)

После того как доступ к GitHub App для `qaspa-org` был предоставлен, удалось создать отдельную ветку и повторно проверить актуальные refs:

| Объект | Проверенный SHA |
|---|---|
| Qaspa `master` на 2026-12-04 | `d32b0316c63b20b87f9bd3341f498c777317cc72` |
| Rusty Kaspa `master` на 2026-12-04 | `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` |
| Эта documentation branch после десяти ревизий | `56cd4c3a933b4e15f68c1ea1df803a582b438c6e` |

Новая ветка создана непосредственно от Qaspa master `d32b0316`. Следовательно, документ включает текущее восстановление сервисов PR #17 в своей базовой истории. Ветка не меняет master.



# Часть II. Детальная миграционная спецификация

Эта часть превращает архитектурный план в исполнимую последовательность миграции. Она намеренно отделяет уже подтверждённые свойства текущего исходного кода от решений, которые должны быть приняты только после полного анализа upstream diff.

## 20. Подтверждённые исходные особенности Qaspa, влияющие на миграцию

Следующие наблюдения получены чтением исходников Qaspa master `d32b0316` при расширении плана. Они являются **снимком baseline**, а не утверждением о том, что эти особенности останутся после реализации.

### 19.1. Network identity сейчас не является отдельной Qaspa NetworkType

В текущем `consensus/core/src/network.rs` перечислены четыре типа:
- `Mainnet`;
- `Testnet`;
- `Devnet`;
- `Simnet`.

В текущих преобразованиях:
- `NetworkType::Mainnet` отображается на `Prefix::Mainnet`;
- `NetworkType::Testnet` отображается на `Prefix::Testnet`;
- `FromStr` распознаёт только `mainnet`, `testnet`, `simnet`, `devnet`;
- ошибка для invalid prefix в коде говорит об ожидаемом prefix `kaspa`.

Следовательно, network identity — не мелкая настройка одного параметра. Она проходит через:
- consensus core;
- addresses;
- network ID parsing/serialization;
- RPC;
- WASM bindings;
- CLI;
- wallet;
- bridge;
- services;
- explorer;
- configuration defaults.

**Миграционное следствие:** нельзя просто добавить Qaspa enum variant в одном файле и считать проблему решённой. Нужна полная матрица consumers и compatibility tests. Решение о том, должен ли Qaspa иметь отдельный NetworkType или отдельный NetworkId/chain identifier поверх существующих типов, принимается после изучения всех downstream consumers и форматов. Не менять wire/serialization representation без явного плана.

### 19.2. MAINNET_PARAMS использует upstream Kaspa genesis и DNS seeders

В текущем `consensus/core/src/config/params.rs`:
- `MAINNET_PARAMS.net` задаётся как `NetworkId::new(NetworkType::Mainnet)`;
- `MAINNET_PARAMS.genesis` ссылается на `GENESIS`;
- `MAINNET_PARAMS.dns_seeders` содержит домены Kaspa mainnet;
- `coinbase_payload_script_public_key_max_len` равен 150;
- `mldsa_master_activation` выставлен в `ForkActivation::always()`.

Текущий `consensus/core/src/config/genesis.rs` определяет `GENESIS` как унаследованный main-network genesis constant с timestamp, bits, nonce, DAA score, payload и hash. Само имя `GENESIS` не делает его Qaspa genesis.

**Миграционное следствие:** в интеграционной ветке нельзя принимать upstream `MAINNET_PARAMS` или `GENESIS` как финальные настройки Qaspa. Нужно отдельно спроектировать и протестировать уникальный genesis/network identity до любого public mainnet release. Это не следует решать случайной заменой DNS списка или изменением только имени сети.

### 19.3. PQ mass и script limits уже отличаются от стандартных upstream предположений

В текущем Qaspa:
- `crypto/txscript/src/lib.rs` устанавливает `MAX_SCRIPT_ELEMENT_SIZE = 2500`;
- в script engine подключён `kaspa_mldsa`;
- ML-DSA public key в mass test представлен как 1,316-byte script public key;
- ML-DSA signature script в mass test представлен как 2,424 bytes;
- `consensus/core/src/mass/mod.rs` содержит отдельный ML-DSA transaction mass test;
- `MAINNET_PARAMS` использует `mass_per_tx_byte = 1`, `mass_per_script_pub_key_byte = 2`, `mass_per_sig_op = 800`, `max_block_mass = 2,000,000`;
- coinbase miner script limit при этом остаётся 150 bytes.

Текущий тест transaction mass проверяет приблизительные границы и расчётное число ML-DSA transactions per block. Он не заменяет реальный benchmark полного блока, propagation, signature verification, mempool memory и coinbase payout.

**Миграционное следствие:** при переносе upstream mass/limits необходимо сравнить не только формулы, но и все взаимосвязанные значения. Нельзя переносить mass implementation и оставлять старые параметры без повторного расчёта. Нельзя считать, что увеличение block mass автоматически компенсирует PQ signature overhead.

### 19.4. Общий signer API не равен доказанному PQ wallet path

Текущий `consensus/core/src/sign.rs` содержит публичные helper functions, документированные и реализованные как Schnorr signing/verification helpers. В `crypto/txscript/src/lib.rs` ML-DSA verification подключена в script engine, но это не доказывает, что каждый wallet/CLI construction path корректно выбирает PQ script, строит правильную signature script и не вызывает generic Schnorr signer.

**Миграционное следствие:** migration audit должен пройти полный call graph от wallet account/key selection до transaction construction, sighash, signature script, consensus validation, mempool admission и block inclusion. Не считать наличие ML-DSA opcode или primitive достаточным.

### 19.5. Текущая stealth/privacy документация содержит более широкие обещания, чем доказанные свойства

В `docs/PRIVACY_AND_QUANTUM_STRATEGY.md` описана гибридная модель master ML-DSA + ephemeral ECC/stealth. Её нужно сверить с текущим кодом, особенно с тем, что stealth spending использует secp256k1/Schnorr.

**Миграционное следствие:** план синхронизации не должен превращать документированную будущую архитектуру в утверждение о фактически работающей и PQ-safe функции. Каждая privacy/PQ claim должна ссылаться на code path и тест.

## 21. Migration dependency graph: правильный порядок изменений

Не все подсистемы независимы. Следующая последовательность задаёт реальные зависимости и запрещает опасное смешение.

```text
Baseline + recovery + complete inventory
                  |
                  v
       Toolchain / workspace / deps
                  |
                  v
       Common types / network identity
                  |
          +-------+--------+
          |                |
          v                v
     P2P transport     Serialization
          |                |
          +-------+--------+
                  |
                  v
       Consensus core / DAG / DAA
                  |
          +-------+--------+
          |                |
          v                v
    UTXO + pruning     Script engine
          |                |
          +-------+--------+
                  |
                  v
      Transaction validation / mempool
                  |
          +-------+--------+
          |                |
          v                v
     Transaction mass   Coinbase/rewards
          |                |
          +-------+--------+
                  |
                  v
       Wallet + ML-DSA spend path
                  |
          +-------+--------+
          |                |
          v                v
      Mining/Stratum    RPC/SDK/services
          |                |
          +-------+--------+
                  |
                  v
         Multi-node monetary E2E
                  |
                  v
        Independent review + release
```

Это не означает, что все задачи выполняются строго последовательно. Например, P2P audit, wallet call-graph analysis, bridge review и upstream commit classification могут выполняться параллельно. Но нельзя объединять и принимать dependent code paths до завершения их базовых contracts.

### 20.1. Compatibility contract перед интеграцией

Перед изменением подсистемы зафиксировать её входные/выходные contracts:
- публичные Rust types и traits;
- serialized formats;
- consensus-visible semantics;
- network/API message shape;
- feature flags;
- error semantics;
- resource limits;
- persisted state;
- callers/downstream consumers.

Для каждого contract указать: unchanged, additive-compatible, breaking-but-migrated, или consensus-changing. Не начинать адаптацию downstream callers до того, как upstream API change понятен и зафиксирован.

## 22. Фаза A — подготовка рабочей интеграционной среды

### A1. Синхронизировать refs

Получить свежие:
- Qaspa master;
- Rusty Kaspa master;
- upstream release tags;
- Qaspa tags;
- все Qaspa sync branches;
- open PR heads/bases;
- upstream merge commits.

Сохранить SHA и время получения. Сверить branch protection, required checks и default branch. Не использовать локальные refs, которые могли устареть.

### A2. Создать изолированную рабочую среду

- Отдельный clone Qaspa для интеграции.
- Отдельный upstream remote.
- Отдельный integration branch от актуального Qaspa master.
- Отдельный recovery clone/bundle.
- Не использовать существующие рабочие каталоги других незавершённых задач как место интеграции.
- Не выполнять destructive cleanup до подтверждения recovery.
- Не копировать credentials и локальные секреты.

### A3. Зафиксировать baseline build/test

Записать:
- Rust toolchain;
- OS/architecture;
- cargo version;
- используемые features;
- команды;
- pass/fail/ignored counts;
- время выполнения;
- артефакты и логи;
- существующие failures.

Baseline tests запускать на исходном Qaspa commit до изменений. Если полный набор слишком дорог, сначала выполнить минимальный build и критические targeted suites, затем продолжить остальной baseline параллельно с независимым аудитом.

### A4. Проверить восстановление

В отдельном временном каталоге:
- восстановить Qaspa bundle;
- проверить HEAD и refs;
- сравнить tree hashes;
- убедиться, что исходные commits доступны;
- проверить наличие сервисных источников и PR #17 recovery materials.

**Gate A:** интеграционная среда и recovery воспроизводимы; baseline сохранён; master не менялся.

## 23. Фаза B — полный inventory и выбор стратегии merge

### B1. Построить commit graph

Локально выполнить:
- merge-base detection;
- `git log --graph --decorate --oneline`;
- Qaspa-side commits;
- upstream-only commits;
- merge commits;
- branch ancestry;
- tags/release ancestry.

Если общий предок изменился или обнаружилось несколько merge bases, остановить автоматическую интеграцию и разобраться с историей.

### B2. Построить полный file inventory

Для обоих диапазонов получить:
- добавленные файлы;
- удалённые файлы;
- переименования;
- изменённые файлы;
- binary/LFS assets;
- submodules;
- generated files;
- lockfiles;
- workflows;
- docs;
- test fixtures.

Сравнивать не только paths, но и file content/behavior. Одинаковый путь может быть изменён в разных местах файла без текстового conflict.

### B3. Разбить commits на логические серии

Рекомендуемые группы:
1. security and input validation;
2. P2P/protocol;
3. consensus/DAG/DAA;
4. UTXO/mempool/coinbase;
5. mass/fees;
6. serialization/storage/IBD;
7. wallet/RPC/SDK;
8. mining/bridge;
9. dependencies/toolchain;
10. tests/docs/CI.

Сохранять mapping commit -> group -> affected files. Не объединять несвязанные серии только ради меньшего числа коммитов.

### B4. Выбрать integration method

Предпочтительно сохранить merge ancestry upstream. До применения:
- сделать test merge в disposable worktree;
- получить конфликтный список;
- определить, можно ли разрешить конфликты без изменения consensus;
- проверить изменения, которые Git сливает автоматически, но которые имеют разные semantics.

Если общий merge делает невозможным безопасный контроль:
- оставить integration branch от Qaspa;
- переносить логические upstream changesets по группам;
- сохранять upstream commit SHA в commit message/decision log;
- не переписывать upstream authorship;
- обеспечить возможность воспроизвести последовательность.

Не создавать одновременно несколько конкурирующих integration branches без необходимости.

### B5. Inventory gate

Каждый upstream commit должен быть:
- связан с конкретной file change;
- классифицирован;
- привязан к тесту/evidence или объяснению SKIP;
- проверен на влияние на Qaspa-side code.

Каждый Qaspa-side commit должен иметь решение о сохранении/адаптации/замене и доказательство, что его нужное поведение осталось.

**Gate B:** inventory закрыт; все изменения имеют решение; неизвестных удалений и неучтённых Qaspa-side функций нет.

## 24. Фаза C — workspace, dependency graph и общие типы

### C1. Workspace migration

Сверить Cargo workspace:
- members;
- default-members;
- package versions;
- crate names;
- path dependencies;
- feature propagation;
- target-specific dependencies;
- build scripts;
- workspace lints;
- profiles.

Сохранить Qaspa-specific crates и сервисные manifests. Не удалять временно неиспользуемый crate, если он является частью MVP или восстановленной интеграции.

### C2. Dependency migration

Для каждого обновления:
- old/new version;
- direct/transitive;
- security rationale;
- API break;
- MSRV;
- native requirements;
- WASM support;
- FFI behavior;
- license/advisory;
- impact on reproducible build.

Сначала обновлять минимальный необходимый dependency set. Большие unrelated refresh откладывать.

### C3. Общие типы и constants

Проверить:
- Hash/ID types;
- amount units;
- network types;
- address prefix;
- script versions;
- block/transaction version;
- activation wrappers;
- consensus constants;
- error types.

Не допускать неоднозначного значения типа `Mainnet`, которое может означать Qaspa mainnet или Kaspa mainnet. Если типы должны быть разными, изменения должны пройти через все serialization/API/CLI consumers.

### C4. Build gates

- `cargo metadata --locked`;
- workspace check;
- affected crate tests;
- clippy/lints;
- native build;
- WASM check/build;
- FFI build/tests;
- lockfile consistency.

Точные команды адаптировать к текущим workflow, не вводить дублирующие build systems.

**Gate C:** workspace graph целостен; Qaspa crates сохранены; общие types согласованы; build targets проходят.

## 25. Фаза D — сетевой слой и P2P

### D1. Transport layer

Переносить изменения по:
- framing;
- read/write limits;
- request/response lifecycle;
- timeout handling;
- backpressure;
- async cancellation;
- connection close;
- peer state.

Для каждого изменения проверить, что оно не нарушает обработку больших PQ transactions и допустимых блоков.

### D2. Message bounds

Установить единый источник правды для:
- maximum P2P message;
- maximum block payload;
- maximum transaction payload;
- maximum decompressed payload;
- maximum parent count;
- nested/collection count;
- per-peer in-flight requests;
- memory budget.

Лимиты должны быть согласованы между decoder, protocol handler, transaction validator, block validator и storage. Нельзя проверять размер только после полной аллокации.

### D3. Peer behavior

Проверить:
- invalid peer data;
- duplicate announcements;
- invalid parent references;
- excessive requests;
- timeouts;
- connection storms;
- banned peer reconnect;
- peer scoring;
- shutdown/restart.

### D4. Security tests

Каждый parser/decoder path тестировать:
- empty;
- minimum;
- exact maximum;
- maximum + 1;
- truncated;
- malformed length;
- integer overflow boundary;
- compressed oversized input;
- repeated/nested payload;
- cancellation mid-read.

### D5. Compatibility tests

Сравнить old/new nodes на:
- handshake;
- version negotiation;
- block relay;
- transaction relay;
- peer discovery;
- reconnect;
- reject behavior.

Если wire protocol version изменён, явно задать совместимую комбинацию Qaspa versions. Не соединять узлы, которые могут принимать несовместимые consensus rules, под видом обычной protocol compatibility.

**Gate D:** внешние сообщения ограничены до опасной аллокации; P2P security tests проходят; допустимый Qaspa traffic работает.

## 26. Фаза E — consensus, DAG и state transition

Это самый рискованный участок миграции. Изменения здесь объединять только небольшими логическими блоками.

### E1. Создать consensus reference corpus

До переноса сохранить:
- genesis block/hash;
- representative headers;
- valid/invalid blocks;
- fork/reorg sequences;
- DAA windows;
- merge sets;
- pruning proof samples;
- coinbase/reward examples;
- transaction/UTXO state snapshots.

Для каждого sample записать точный ожидаемый результат на старом Qaspa и объяснить, должен ли он остаться неизменным.

### E2. Переносить DAG primitives отдельно

Порядок:
1. data structures and indexes;
2. GHOSTDAG ordering;
3. merge-set selection;
4. reachability;
5. virtual state;
6. block processing pipeline;
7. pruning interactions.

После каждого блока запускать unit/property tests и сравнивать reference vectors. Не переносить весь consensus crate одной непрозрачной заменой.

### E3. DAA and difficulty

Проверить:
- sample windows;
- timestamp median;
- target calculation;
- compact target conversion;
- overflow/saturation;
- difficulty bounds;
- blockrate parameters;
- activation boundary;
- historical parameters.

Использовать фиксированные исторические окна и тесты на граничных значениях. Не тестировать DAA только на случайно сгенерированной короткой цепи.

### E4. Activation logic

Составить список всех fork/feature activation flags:
- upstream features;
- Qaspa features;
- deprecated flags;
- always/never activations;
- activation DAA scores.

Для каждого указать:
- network;
- activation value;
- consensus effect;
- wallet/RPC visibility;
- migration requirements.

Не переносить upstream activation scores. Не выставлять новую feature в `always()` только для удобства теста, если это влияет на реальную сеть.

### E5. Pruning

Проверить:
- pruning point selection;
- proof generation/verification;
- historical block availability;
- UTXO commitment;
- restart and resync;
- boundary conditions;
- proof incompatibility.

Новые invariants upstream переносить, если они исправляют корректность/безопасность. Qaspa-specific pruning assumptions должны быть пересмотрены на больших script/UTXO sizes.

### E6. Differential consensus gate

Для каждого corpus item:
- старый Qaspa result;
- новая интеграция result;
- expected equality/difference;
- reason;
- tests.

Любая необъяснённая разница — gate failure. Не исправлять её изменением expected value без разбора.

**Gate E:** DAG/DAA/state transitions детерминированы; Qaspa consensus parameters сохранены; нет необъяснённого divergence.

## 27. Фаза F — transaction, scripts, signatures и UTXO

### F1. Transaction model

Сверить:
- transaction version;
- input/output layout;
- outpoint;
- sequence/locktime;
- payload/subnetwork;
- script public key;
- signature script;
- tx ID/hash;
- serialization;
- limits.

Сначала адаптировать shared types, затем consumers. Не менять поля и порядок сериализации в рамках «рефакторинга».

### F2. Script engine

Проверить:
- opcode dispatch;
- stack limits;
- element limits;
- script length;
- operation count;
- signature op counter;
- conditional execution;
- error mapping;
- script version;
- cache keys;
- sighash behavior.

Убедиться, что upstream additions не переиспользуют Qaspa-specific opcode values или наоборот. Для каждого custom opcode документировать activation, encoding, cost и failure semantics.

### F3. ML-DSA script path

Отдельно пройти:
1. key format and parameter set;
2. public key encoding;
3. signature encoding;
4. pushdata length encoding;
5. opcode recognition;
6. sighash/domain separation;
7. verification implementation;
8. failure semantics;
9. sigop/compute cost;
10. cache behavior;
11. transaction mass;
12. block validation;
13. wallet signer;
14. hardware/offline signer support, если входит в scope.

Не кэшировать положительную verification result по неполному ключу: cache identity должна включать все данные, влияющие на результат. Проверить, что signature cache не смешивает ML-DSA и Schnorr entry types.

### F4. PQ downgrade tests

Тестировать не только happy path, но и попытки:
- использовать Schnorr signature для PQ output;
- изменить script version;
- заменить opcode;
- подменить key level;
- обрезать/добавить байты;
- повторно использовать signature для другого sighash;
- вызвать legacy signer из generic wallet API;
- передать invalid PQ transaction через RPC/mempool;
- получить mining payout на output, который нельзя PQ-spend.

### F5. UTXO lifecycle

Проверить полный жизненный цикл:
- create output;
- accept block;
- index UTXO;
- maturity;
- spend validation;
- mempool admission;
- block inclusion;
- UTXO deletion;
- reorg rollback;
- restart/recovery.

Для PQ output проверить, что UTXO stores enough script/version/key metadata for future validation without relying on wallet-local data.

### F6. Coinbase

Отдельно проверить:
- coinbase payload size;
- miner script size;
- miner payout address/script;
- Qaspa emission;
- miner reward;
- maturity;
- coinbase exclusion from mempool;
- PQ payout construction;
- coinbase serialization.

Текущий лимит `coinbase_payload_script_public_key_max_len = 150` несовместим по порядку величины с прямым размещением 1,312-byte ML-DSA public key в таком поле. Не делать вывод, что весь coinbase должен содержать ключ: изучить допустимый компактный commitment/anchor design, его binding to spend authority, revocation/rotation semantics и consensus verification cost. Решение требует security review и owner approval до genesis freeze.

**Gate F:** transaction lifecycle корректен; coinbase/reward можно реально получить и PQ-spend; downgrade невозможен; UTXO совпадает на узлах.

## 28. Фаза G — mass, fee и ресурсная экономика

### G1. Согласовать все mass dimensions

Не сводить mass к serialized bytes. Раздельно проверить:
- transaction byte size;
- script public key byte cost;
- signature/script execution cost;
- sigops;
- storage mass;
- contextual mass;
- block mass;
- mempool/template simplification.

Проверить, где upstream меняет формулы, где меняет параметры, а где меняет только API. Не переносить одну часть без зависимых частей.

### G2. PQ benchmarks

Использовать реальные подписанные транзакции, не только векторы с нулевыми bytes. Минимальный corpus:
- ML-DSA Level 2;
- Level 3 и 5, если заявлена поддержка;
- one input / many inputs;
- one output / many outputs;
- change output;
- maximum permitted payload;
- large script;
- malformed/invalid signature.

Измерить:
- actual serialized size;
- calculated mass;
- verification time;
- CPU under parallel validation;
- mempool memory;
- network propagation;
- fee estimate vs actual acceptance.

### G3. Block capacity and DoS

Не выводить throughput из простого деления max block mass на unit transaction mass. Реальный block capacity зависит от:
- coinbase;
- parent/header/merge-set overhead;
- contextual/storage mass;
- signature verification CPU;
- P2P propagation;
- mempool constraints;
- transaction dependency patterns.

Benchmark realistic blocks and adversarial mixes. Проверить, что злоумышленник не может заполнить block/mempool дешёвыми для отправителя, но дорогими для узла transactions.

### G4. Fee consistency

Wallet, RPC, mempool и consensus должны использовать согласованную mass model. Проверить:
- fee estimation;
- fee floor;
- dust/storage penalties;
- change creation;
- insufficient fee rejection;
- overflow;
- rounding;
- fee display units.

**Gate G:** mass/fees детерминированы, PQ overhead корректно учитывается, resource bounds подтверждены benchmarks/tests.

## 29. Фаза H — serialization, protocol, database и IBD

### H1. Serialization inventory

Для каждого формата записать:
- Rust type;
- encoding (borsh/serde/protobuf/custom);
- version marker;
- byte order;
- length prefix;
- canonicalization;
- compatibility expectations;
- hash/ID dependence.

Изменения, влияющие на hash, transaction ID, signature hash или consensus encoding, — consensus-sensitive.

### H2. Golden vectors

Сохранить old Qaspa vectors для:
- block header;
- block;
- transaction;
- outpoint;
- script public key;
- signature script;
- ML-DSA key/signature;
- stealth output;
- RPC messages;
- wallet serialization.

Для совместимых сценариев bytes должны совпадать. Для намеренно изменённых форматов нужны explicit versioning and migration tests.

### H3. Database schema

Проверить:
- schema version;
- key/value layout;
- column families;
- indexes;
- pruning metadata;
- UTXO representation;
- transaction index;
- address index;
- cache persistence;
- migration path.

Нельзя открывать production datadir новой версией без подтверждённой migration policy. Для MVP предпочтительнее поддержать clean reindex/rebuild, если это дешевле и безопаснее, чем сложная in-place migration. Но это решение должно учитывать размер chain data и user recovery.

### H4. IBD and chunking

Проверить:
- request/response size;
- chunk boundaries;
- resume token/state;
- partial data;
- retry/idempotency;
- peer disconnect;
- validation before persistence;
- pruning proof verification;
- UTXO state consistency.

Если переносится Protocol v11/chunked IBD, обеспечить, что старые/новые Qaspa nodes либо согласованно negotiate, либо отказываются от несовместимого режима. Нельзя молча трактовать частично полученный chunk как валидный объект.

### H5. Restart and recovery

Сценарии:
- shutdown cleanly;
- process kill;
- disk full;
- partial write;
- corrupted index;
- interrupted IBD;
- node restart;
- reindex;
- restore from snapshot, если поддерживается.

**Gate H:** формат/IDs стабильны там, где должны; DB recovery and fresh IBD pass; все nodes приходят к одному state.

## 30. Фаза I — wallet, CLI, RPC и сервисы

### I1. Wallet API audit

Найти все пути:
- account creation;
- key derivation;
- address generation;
- address parsing;
- UTXO discovery;
- signer selection;
- transaction construction;
- fee estimation;
- signing;
- broadcast;
- confirmation;
- recovery/export/import.

Проверить generic signer fallback и убедиться, что тип account/output однозначно выбирает допустимый алгоритм подписи.

### I2. PQ end-to-end wallet flow

Обязательный сценарий:
1. Создать PQ wallet.
2. Сохранить backup.
3. Получить Qaspa address.
4. Получить mining reward на совместимый PQ output.
5. Дождаться maturity.
6. Просканировать UTXO.
7. Построить spend.
8. Рассчитать fee/mass.
9. Подписать ML-DSA.
10. Проверить локально.
11. Отправить через RPC.
12. Получить mempool acceptance.
13. Включить в блок.
14. Подтвердить на другом узле.
15. Закрыть wallet.
16. Восстановить из backup.
17. Убедиться, что spent/unspent state корректен.

### I3. RPC/API compatibility

Для каждого изменённого method:
- request/response schema;
- field optionality;
- error code;
- pagination;
- network context;
- subscriptions;
- version support.

Обновить CLI, WASM SDK и services в той же логической интеграции, если они используют изменённый контракт. Не оставлять «почти совместимый» RPC, который компилируется, но возвращает неправильную сеть или пустые UTXOs.

### I4. Services из PR #17

Для explorer/API/indexer/socket/pool/faucet:
- определить реальные RPC calls;
- проверить Qaspa network ID/prefix;
- проверить address parsing;
- проверить block/tx IDs;
- проверить schema assumptions;
- проверить service startup against updated node;
- проверить reconnect/resync;
- проверить отсутствие утечки stealth metadata.

Не переписывать сервисы. Изменять только сломанные/необходимые adapters и contracts.

**Gate I:** CLI/wallet/service users используют правильную Qaspa network и выполняют реальные сценарии; PQ receive/send/restore E2E проходит.

## 31. Фаза J — mining, Stratum и reward qualification

### J1. Разделить компоненты

Проверять отдельно:
1. Node mining/template API.
2. Stratum Bridge.
3. ASIC client.
4. Pool/share accounting (если используется).
5. Miner payout/coinbase.
6. Wallet receipt/spend.

Успех одного компонента не доказывает успех всей цепочки.

### J2. Bridge security migration

Перенести upstream security fixes, затем проверить:
- path normalization;
- allowed file roots;
- request validation;
- websocket/HTTP lifecycle;
- close behavior;
- resource cleanup;
- metrics label cardinality;
- connection caps;
- logging redaction;
- malformed client requests.

### J3. ASIC compatibility

Проверить минимум один реальный поддерживаемый ASIC/client protocol path. Записать:
- device/client model and firmware;
- bridge version;
- Qaspa node SHA;
- job format;
- difficulty/target;
- accepted/rejected share behavior;
- stale job behavior;
- block submission;
- accepted block hash.

Не использовать только simulator для финального hardware claim.

### J4. Monetary qualification

Самый важный сценарий:
`ASIC -> Stratum Bridge -> Qaspa node -> accepted block -> Qaspa coinbase -> maturity -> PQ wallet discovery -> ML-DSA spend -> second node confirmation`.

Если coinbase payout пока не может быть безопасно представлен PQ output, этот gate не пройден и mainnet release не квалифицирован. Не подменять реальный payout обычным test faucet, если проверяется именно mining reward path.

## 32. Фаза K — rollout, rollback и управление версиями

### K1. Integration checkpoints

Создавать checkpoints после:
- workspace/deps;
- P2P;
- consensus;
- transaction/UTXO;
- mass/serialization;
- storage/IBD;
- wallet/RPC;
- mining;
- final E2E.

Каждый checkpoint должен иметь:
- commit SHA;
- список включённых upstream changesets;
- Qaspa changes preserved/adapted;
- tests run;
- known limitations;
- recovery point.

### K2. Rollback strategy

До изменения persisted formats:
- rollback к предыдущему бинарнику должен оставаться возможен для тестовых данных;
- если DB schema несовместима, новая версия должна явно отказать с понятной ошибкой, а не пытаться читать её как старую;
- сохранять backup datadir перед миграцией;
- не допускать частичного schema migration без version marker/atomicity.

Для consensus-changing changes rollback не равен возврату бинарника: если новые правила уже активированы или блоки приняты по новой политике, старый узел может разделиться с сетью. Поэтому:
- не активировать consensus changes на shared testnet без заранее согласованного activation;
- тестировать upgrade/downgrade boundary;
- фиксировать минимальную совместимую версию узла;
- иметь explicit network upgrade procedure;
- не обещать обратную совместимость там, где её нет.

### K3. Testnet rollout

Сначала private multi-node testnet:
- все узлы на одной интеграционной версии;
- разные ОС/архитектуры;
- fresh datadirs;
- upgrade from baseline;
- peer churn;
- block/tx load;
- PQ monetary flow;
- mining flow;
- restart/recovery.

Затем при необходимости ограниченный публичный testnet. Не требуется искусственно вводить многомесячный период, но нельзя сокращать критический monetary/security qualification.

### K4. Release candidate

Создать reproducible release candidate:
- pinned source SHA;
- pinned toolchain;
- locked dependencies;
- build provenance;
- checksums;
- release notes;
- network parameters;
- genesis hash;
- supported protocol versions;
- known limitations;
- rollback/upgrade instructions.

Не публиковать mainnet-ready claims до прохождения gates и независимого review.

## 33. Фаза L — финальный adversarial audit

Проверять не только «работает ли нормальный сценарий», но и как система ломается.

### L1. Потеря средств
- неправильно вычисленный sighash;
- неверный script version;
- transaction ID mismatch;
- incorrect UTXO deletion/restore;
- fee underestimation;
- coinbase maturity bypass;
- reward calculation overflow;
- wallet restore mismatch.

### L2. PQ downgrade
- legacy signer выбран для PQ account;
- PQ output принимается Schnorr path;
- неизвестный script version fallback;
- malformed key interpreted as legacy;
- signature length truncation;
- level mismatch;
- invalid ML-DSA treated as success.

### L3. Consensus split
- different network defaults;
- different activation score;
- DAA boundary;
- timestamp boundary;
- pruning proof mismatch;
- serialization difference;
- arithmetic overflow;
- nondeterministic iteration/order;
- database reconstruction mismatch.

### L4. Network/DoS
- oversized message;
- decompression bomb;
- parent-count flood;
- peer churn;
- mempool flood;
- signature verification exhaustion;
- huge scripts;
- unbounded metrics labels;
- stuck/half-closed connections.

### L5. Mining/reward
- stale job accepted incorrectly;
- invalid share credited;
- wrong difficulty target;
- duplicate payout;
- wrong network address;
- coinbase script truncated;
- reward mismatch;
- bridge submits block to wrong network.

Каждая найденная проблема получает severity, reproduction, affected version, fix, regression test и status. Critical/high issues нельзя закрывать одной ссылкой на CI.

## 34. Таблица миграционных транзакций по подсистемам

Эта таблица задаёт порядок внесения изменений и условия завершения каждого логического блока.

| Change set | Prerequisite | Основной diff | Targeted evidence | Rollback concern |
|---|---|---|---|---|
| M0 baseline | Нет | refs, recovery, test baseline | restore/hash checks | recovery integrity |
| M1 workspace | M0 | Cargo/deps/toolchain | metadata/build | dependency lock |
| M2 common types | M1 | types/constants/network abstractions | serialization/API tests | type compatibility |
| M3 P2P | M2 | transport/limits/peer lifecycle | fuzz/resource/interoperability | protocol compatibility |
| M4 DAG/DAA | M2 | consensus internals | deterministic vectors | consensus split |
| M5 tx/scripts | M4 | transaction/script/signature logic | script/tx vectors | spend validity |
| M6 UTXO/mempool | M5 | admission/state transitions | double-spend/reorg | persisted state |
| M7 mass/fees | M5+M6 | mass/fee formulas and params | golden mass/benchmark | fee compatibility |
| M8 storage/IBD | M3+M4+M6 | DB/pruning/chunk sync | fresh sync/recovery | schema rollback |
| M9 wallet/RPC | M5+M7+M8 | sign/build/lookup/APIs | receive/send/restore | user backup/API |
| M10 mining | M2+M5+M6+M7 | bridge/template/payout | ASIC/reward E2E | reward correctness |
| M11 services | M2+M8+M9 | adapters/indexer/UI services | service integration | API compatibility |
| M12 final | M0-M11 | fixes/docs/release artifacts | full matrix/review | network upgrade |

Нумерация — dependency order, а не требование делать отдельный PR на каждый change set. Все change sets входят в одну контролируемую integration campaign.

## 35. Практический commit discipline

Рекомендуемые логические commit prefixes:
- `sync(upstream): ...` — upstream changeset integration;
- `adapt(consensus): ...` — Qaspa consensus adaptation;
- `adapt(p2p): ...` — P2P adaptation;
- `preserve(pq): ...` — PQ preservation/fix;
- `preserve(privacy): ...` — privacy preservation/fix;
- `test(sync): ...` — regression/differential tests;
- `docs(sync): ...` — inventory/decision records.

Каждый commit должен:
- иметь понятный scope;
- ссылаться на upstream SHA(s), если переносит upstream change;
- содержать минимально необходимые изменения;
- не смешивать unrelated formatting/refactor;
- сохранять passing targeted tests для соответствующей подсистемы;
- не включать временные workaround без expiry/issue.

Не требуется дробить каждую строку на отдельный commit. Цель — bisectability и reviewability без излишней бюрократии.

## 36. Migration decision record — минимальный шаблон

Для каждого consensus/PQ/serialization/security decision достаточно одной короткой записи:

```text
Decision ID:
Date:
Affected upstream commit(s):
Affected Qaspa commit(s)/files:
Subsystem:
Observed upstream behavior:
Observed Qaspa behavior:
Risk if copied unchanged:
Chosen action: PORT / ADAPT / KEEP-QASPA / REPLACE / SKIP
Reason:
Consensus impact:
PQ/privacy impact:
Data/API compatibility:
Tests/evidence:
Reviewer:
Unresolved limitations:
```

Не создавать отдельный ADR на каждое trivial API rename. Decision record обязателен только для решений, которые меняют semantics, security, compatibility или требуют осознанного отказа от upstream fix.

## 37. Дополнительные acceptance gates по фазам

### Gate 0 — Recovery
- [ ] обе истории доступны;
- [ ] refs и bundles проверены;
- [ ] PR #17 service work inventory сохранён;
- [ ] baseline tests зафиксированы.

### Gate 1 — Inventory
- [ ] полный upstream commit inventory;
- [ ] полный Qaspa-side inventory;
- [ ] all file changes accounted;
- [ ] semantic overlap review;
- [ ] все SKIP обоснованы.

### Gate 2 — Network identity
- [ ] Qaspa network ID/prefix design выбран;
- [ ] mainnet genesis не наследуется случайно;
- [ ] DNS seeds принадлежат Qaspa;
- [ ] RPC/CLI/wallet/services используют правильную сеть;
- [ ] cross-network address rejection tests PASS.

### Gate 3 — P2P
- [ ] decoder bounds до опасной аллокации;
- [ ] peer lifecycle tests PASS;
- [ ] protocol compatibility tests PASS;
- [ ] no unbounded resource path found.

### Gate 4 — Consensus
- [ ] reference vectors;
- [ ] deterministic DAA/GHOSTDAG;
- [ ] block validity;
- [ ] pruning proof;
- [ ] activation map;
- [ ] no unexplained divergence.

### Gate 5 — Money/PQ
- [ ] coinbase and reward;
- [ ] UTXO lifecycle;
- [ ] ML-DSA verify;
- [ ] downgrade rejection;
- [ ] mass/fees;
- [ ] mature reward spend.

### Gate 6 — Storage/IBD
- [ ] fresh sync;
- [ ] interrupted sync;
- [ ] restart;
- [ ] recovery/reindex;
- [ ] state equality.

### Gate 7 — Wallet/mining/services
- [ ] wallet restore;
- [ ] PQ send/receive;
- [ ] bridge and ASIC;
- [ ] service adapters;
- [ ] no incompatible API assumptions.

### Gate 8 — Final
- [ ] CI required checks PASS;
- [ ] 10 review rounds on actual implementation;
- [ ] independent APPROVED;
- [ ] release artifacts reproducible;
- [ ] owner accepts explicit unresolved tradeoffs.

## 38. Что не делать во время миграции

Чтобы не превратить работу в over-engineering:
- не переписывать весь consensus ради красивой архитектуры;
- не вводить новый abstraction layer, если текущие traits/interfaces достаточны;
- не создавать второй wallet implementation;
- не заменять RocksDB без измерений;
- не внедрять новый event bus/queue только ради sync;
- не создавать отдельный framework для decision records;
- не переносить весь Kaspa product surface, если Qaspa MVP его не использует;
- не реализовывать все covenant features;
- не реализовывать будущую полную приватность в этой задаче;
- не переписывать explorer/services;
- не создавать много PR для одной репозитории;
- не считать количество review rounds мерой качества без закрытия findings.

Вместо этого: один source of truth для каждого contract, короткие decision records только для важных решений, targeted tests и одна интеграционная ветка.

## 39. Приоритеты, если обнаружатся непредвиденные проблемы

Если во время миграции появляется новый finding:

1. **Critical security / fund loss / consensus split:** немедленно остановить интеграцию затронутого блока; продолжать независимые направления.
2. **High correctness issue:** локализовать, добавить regression test, исправить до следующего dependent gate.
3. **Medium compatibility issue:** исправить в текущей фазе, если затрагивает MVP; иначе зафиксировать и обосновать.
4. **Low maintenance/refactor:** не расширять scope, если нет прямой пользы.
5. **Future feature request:** отложить за пределы sync campaign.

Никакое ожидание CI/runner не является причиной прекращать независимый анализ, review или подготовку тестов. Но нельзя обходить обязательные checks или объявлять незавершённую проверку успешной.

## 40. Как обновлять этот план во время реальной миграции

План является живым документом, но не должен становиться журналом каждого действия.

Обновлять его только при:
- изменении baseline;
- изменении выбранной migration strategy;
- обнаружении нового consensus/PQ/security invariant;
- изменении scope;
- решении владельца;
- появлении важного unresolved risk;
- завершении большого gate.

Подробные коммиты и тестовые результаты остаются в GitHub history/PR checks. В документе хранить summary, ссылки и принятые решения.

## 41. Финальный критерий успешной миграции

Успешная миграция — это не просто новая версия Rusty Kaspa в Qaspa и не только зелёный CI.

Это состояние, в котором:
1. Qaspa содержит актуальную и поддерживаемую upstream technical base.
2. Все необходимые upstream security/correctness changes учтены.
3. Ни одна полезная Qaspa-side функция не потеряна без явного решения.
4. Qaspa genesis/network/economics определены независимо от Kaspa.
5. Consensus одинаков на всех узлах одной версии Qaspa.
6. Все заявленные PQ-protected funds действительно требуют ML-DSA на consensus level.
7. Небезопасные legacy/stealth paths не маскируются под PQ security.
8. Transaction mass/fees учитывают фактический размер и стоимость PQ operations.
9. Wallet, mining, bridge, RPC и services работают на одном согласованном наборе contracts.
10. Fresh sync, restart, recovery, mining reward и PQ spend подтверждены реальными E2E.
11. Независимый review закрывает критические findings.
12. Оставшиеся ограничения явно известны и приняты, а не скрыты за зелёным CI.

**Итоговое правило миграции:** ни upstream, ни Qaspa не получают безусловного приоритета. Сохраняется правильное поведение и доказанные свойства обеих сторон; любое изменение сетевой семантики требует явного решения и тестового доказательства.


## 42. Детальная матрица compatibility и migration safety

### 41.1. Network identity propagation matrix

Отдельно проследить каждый слой, который может принимать или формировать network identity:

| Layer | Проверить | Неприемлемый результат |
|---|---|---|
| `NetworkType` / `NetworkId` | parsing, equality, suffix, display | Qaspa silently aliases Kaspa mainnet |
| Borsh/Serde | enum/tag representation, persisted values | existing IDs reinterpret |
| Address `Prefix` | encode/decode, stealth prefix | Qaspa address accepted as Kaspa or vice versa |
| Consensus params | network -> Params mapping | Qaspa gets upstream mainnet defaults |
| CLI/config | names, defaults, validation | command defaults to Kaspa network |
| RPC | network field and default ports | clients connect to wrong chain |
| WASM SDK | exported enum/string mappings | browser wallet derives wrong prefix |
| Wallet database | stored network/account metadata | wallet opens on wrong network |
| Bridge/miner | payout validation and node selection | reward submitted to wrong network |
| Services/explorer | index namespace and address parsing | data from different chains mixed |

Добавление нового enum variant — потенциально breaking change для Borsh, WASM, generated TypeScript and consumers. До реализации проверить конкретную serialization behavior. Если добавление variant влияет на persisted values, выбрать append-only/explicit encoding strategy и добавить compatibility tests. Не менять discriminant order случайно.

### 41.2. Upgrade matrix

Для каждой release candidate версии подготовить матрицу:

| Old node | New node | Expected behavior |
|---|---|---|
| old Qaspa | old Qaspa | baseline |
| new Qaspa | new Qaspa | supported |
| old Qaspa | new Qaspa | explicit protocol compatibility or clean reject |
| new Qaspa | old Qaspa | explicit compatibility or clean reject |
| wrong-network Kaspa | Qaspa | reject / never share chain identity |
| mismatched consensus activation | Qaspa | refuse unsafe mixed consensus |

Нельзя допускать, чтобы старый узел принимал блоки, которые новый узел считает invalid, или наоборот, без заранее объявленного activation protocol. Если совместимость не поддерживается, узлы должны корректно отклонять соединение/режим, а не молча синхронизировать разные правила.

### 41.3. Persisted data compatibility

Каждую persisted structure разделить на:
- consensus data;
- derived indexes;
- cache;
- wallet secrets/metadata;
- service/indexer data.

Для каждой определить:
- source of truth;
- rebuildability;
- version marker;
- migration required?;
- rollback allowed?;
- corruption handling.

Derived indexes обычно можно rebuild, если это предусмотрено и документировано. Consensus state и wallet secrets требуют отдельного безопасного пути. Не считать, что все RocksDB data одинаково disposable.

### 41.4. Arithmetic and monetary invariants

Для всех amount/mass/difficulty calculations проверить:
- единицы измерения и conversions;
- checked arithmetic vs saturating/wrapping;
- integer width;
- rounding direction;
- division by zero;
- maximum supply;
- subsidy boundaries;
- fee accumulation;
- sum of outputs vs inputs;
- storage mass calculations;
- compact target parsing;
- DAA window math.

Особое внимание — разнице между «overflow prevented» и «overflow handled with correct consensus result». Saturating arithmetic не автоматически корректна для денежного правила. Любое изменение арифметики должно иметь boundary vectors и ожидаемый результат.

## 43. Подробный порядок выполнения одного upstream changeset

Каждый логический upstream changeset проходит одинаковый короткий workflow:

1. **Discover:** получить commit metadata, parent, changed files и patch.
2. **Context:** прочитать предшествующие commits, related PR discussion и issue, если они нужны для понимания intent.
3. **Map:** связать changed files с Qaspa files/callers/tests.
4. **Classify:** определить PORT/ADAPT/KEEP-QASPA/REPLACE/SKIP/REVIEW.
5. **Risk:** определить consensus, security, PQ, privacy, data/API и performance impact.
6. **Plan:** перечислить минимальные необходимые изменения и targeted tests.
7. **Apply:** перенести changeset или адаптировать его в интеграционной ветке.
8. **Review diff:** проверить, что патч не захватил несвязанные изменения.
9. **Test:** запустить targeted suite и соответствующие differential vectors.
10. **Record:** записать commit mapping, decision, evidence и unresolved limitations.

Если один upstream commit затрагивает несколько независимых подсистем, его можно разделить на logical patches, но mapping к исходному SHA должен сохраниться. Если несколько commits образуют атомарный fix, переносить их вместе и документировать зависимость.

## 44. Migration freeze points

Некоторые решения после определённого этапа становятся дорогими для изменения. Их нужно явно freeze-ить.

| Freeze point | Что фиксируется | Когда |
|---|---|---|
| F0: source baseline | исходные refs and recovery | до любых изменений |
| F1: chain identity | NetworkId, prefix, genesis design, seeds | до public network test |
| F2: PQ spend format | parameter set, script/output format, signature rules | до final monetary E2E |
| F3: economics | emission, reward, maturity, DAA/blockrate | до genesis freeze |
| F4: serialization | consensus-critical encoding and IDs | до release candidate |
| F5: protocol compatibility | supported protocol versions | до multi-node qualification |
| F6: release | binary SHA, params, genesis hash, checksums | до mainnet launch |

Freeze не означает, что решение никогда нельзя менять. Он означает, что изменение после freeze требует explicit migration analysis, обновлённого test corpus и owner approval. Не использовать freeze как повод преждевременно принимать решение без evidence.

## 45. Migration test corpus: конкретная структура

Сохранить fixtures в существующей тестовой структуре, не создавать отдельный framework без необходимости. Логически corpus должен включать:

### 44.1. Network fixtures
- Qaspa genesis;
- expected network ID and prefix;
- Kaspa mainnet identity negative fixture;
- Qaspa test/dev network identity;
- wrong-network address examples.

### 44.2. Consensus fixtures
- valid header/block;
- invalid PoW;
- timestamp boundaries;
- DAA windows;
- parent-count boundaries;
- merge-set examples;
- reorg/fork sequences;
- pruning proof valid/invalid;
- activation boundary blocks.

### 44.3. Transaction fixtures
- standard Schnorr (legacy behavior only where permitted);
- ML-DSA valid;
- ML-DSA invalid;
- wrong level;
- wrong script version;
- truncated/oversized key and signature;
- multi-input;
- multi-output;
- maximum permitted payload;
- coinbase;
- coinbase submitted to mempool;
- double-spend;
- fee/mass boundaries.

### 44.4. Wallet fixtures
- create/restore;
- seed/key derivation;
- PQ master metadata;
- address derivation;
- unsigned transaction;
- signed transaction;
- invalid signer selection;
- spent/unspent state;
- backup compatibility.

### 44.5. Storage fixtures
- empty DB;
- baseline DB;
- upgraded DB;
- interrupted IBD;
- corrupted derived index;
- recovery/reindex;
- version mismatch.

Для каждого fixture фиксировать source commit, encoding, expected result и owner. Не хранить real user private keys или mainnet secrets в tests.

## 46. Quality gates: что означает PASS

Чтобы избежать ложноположительного результата, каждый gate должен иметь доказательство нужного уровня.

| Evidence | Что доказывает | Чего не доказывает |
|---|---|---|
| cargo check | компиляция выбранного target | runtime correctness |
| unit test | локальное поведение | multi-node consensus |
| integration test | взаимодействие ограниченного набора компонентов | production safety |
| fuzz campaign | устойчивость исследованных input paths | отсутствие всех bugs |
| benchmark | измеренное performance на заданной машине/workload | universal TPS |
| multi-node E2E | конкретный сценарий между узлами | все protocol cases |
| differential vectors | совпадение заданных результатов | полная эквивалентность сети |
| independent code review | найденные/не найденные замечания reviewer | formal proof |
| external crypto audit | review scope конкретной реализации | безопасность всего продукта |
| reproducible build | воспроизводимость артефакта | correctness of consensus |

Итоговый отчёт должен ссылаться на конкретный evidence type. Не писать просто «E2E passed», если реально прошёл только RPC smoke test.

## 47. Реальные риски и stop conditions по этапам

Stop condition применяется только к затронутой подсистеме. Независимые части продолжаются.

| Finding | Остановить | Продолжать |
|---|---|---|
| Qaspa genesis/network identity unresolved | public network/release qualification | upstream audit, P2P hardening, tests |
| PQ spend bypass found | PQ wallet/monetary release gate | unrelated upstream sync, build, docs |
| Consensus divergence | affected consensus merge and testnet rollout | dependency audit, bridge review, service inventory |
| DB migration corruption | storage cutover | stateless code work, test preparation |
| P2P DoS regression | P2P gate and network rollout | wallet review, mass analysis |
| ASIC mismatch | mining qualification | consensus, wallet, RPC |
| CI queued | no work is stopped | all independent tasks |
| Noncritical docs/test issue | affected doc/test gate | other independent phases |

Не использовать глобальный статус blocked, если есть независимая полезная работа. Для каждого stop condition записывать конкретный reproduction, affected component, owner/action и recovery plan.

## 48. PR review protocol для плана и реализации

### 47.1. Review этого documentation PR

Ревьюер должен проверить:
- полноту phases;
- отсутствие противоречий;
- корректность подтверждённых baseline facts;
- достаточность migration ordering;
- отсутствие ненужной архитектуры;
- ясность owner decisions;
- наличие тестовых gates;
- что документ не утверждает production readiness.

### 47.2. Review implementation PR

Review разделить на:
- history/completeness;
- security fixes;
- consensus semantics;
- PQ and privacy;
- state/data migration;
- API and services;
- mining/reward;
- test evidence.

Критические consensus/PQ changes должны иметь reviewer, не являвшийся автором соответствующего переноса. Не назначать reviewers автоматически; запросить независимое ревью по правилам владельца.

### 47.3. Review findings

Каждый finding:
- severity;
- exact file/line;
- affected behavior;
- reproduction/evidence;
- recommended fix;
- regression test;
- resolution commit;
- verification result.

Не закрывать finding словами «исправлено» без ссылки на diff/test. Не оставлять критический finding как TODO в момент merge.

## 49. Десять дополнительных ревизий расширенной миграционной спецификации

Эти проходы применяются к добавленным разделам 19–47. Они дополняют первоначальные десять проходов плана; это не замена десяти ревизий реальной реализации.

1. **Source-grounding pass:** проверить конкретные исходные файлы/параметры, не перепутать документированные планы с реализованным кодом.
2. **Dependency-order pass:** проверить, что каждая migration phase выполняется после своих prerequisites.
3. **Network identity pass:** проверить NetworkType/NetworkId, prefix, Borsh/WASM/CLI/wallet/services consumers.
4. **Consensus safety pass:** проверить genesis, activation, DAA, coinbase, UTXO и pruning freeze points.
5. **PQ spend pass:** проверить end-to-end call graph, signer, script, signature, mass, coinbase payout и downgrade tests.
6. **Privacy pass:** проверить stealth semantics, Schnorr limitation, view tags, scanning and metadata claims.
7. **Data migration pass:** проверить serialization, IDs, DB schema, recovery, rollback and upgrade matrix.
8. **Mining pass:** проверить раздельно node, bridge, ASIC, pool, payout и reward-to-spend flow.
9. **Evidence pass:** проверить, что каждое PASS claim имеет правильный evidence type и не завышает результат.
10. **Scope/simplicity pass:** убрать ненужные frameworks, extra PRs, refactors и speculative features; оставить только шаги, необходимые для безопасной полной синхронизации.

### Результаты ревизии расширенной части

- Добавлены реальные baseline observations по `NetworkType`, `MAINNET_PARAMS`, `GENESIS`, coinbase script limit, ML-DSA script/mass tests и generic Schnorr signer helpers.
- Уточнено, что добавление Qaspa network enum может затронуть Borsh/WASM/API consumers и не должно делаться только в одном файле.
- Разделены protocol compatibility и consensus compatibility.
- Добавлены freeze points для genesis, PQ format, economics, serialization и release.
- Добавлены rollback rules с явным предупреждением, что rollback consensus после activation не эквивалентен rollback бинарника.
- Добавлен конкретный migration test corpus.
- Добавлено различие evidence levels, чтобы не выдавать compile/smoke/benchmark за E2E/security proof.
- Добавлены scoped stop conditions: блокируется затронутый этап, но не независимая работа.
- Добавлен PR review protocol для документа и будущей реализации.
- Проверено, что дополнительные шаги не требуют отдельного migration framework или множества PR.



## 50. Source-level migration map: concrete paths to inspect

The following path map was checked against the recursive Git trees for Qaspa master `d32b0316` and upstream `68cf8a51`. It is an inspection map, not a statement that every listed file changed in the compared commit range. During implementation, regenerate it from the then-current trees.

### 49.1. Consensus and transaction core

| Qaspa path / area | Upstream comparison | Migration focus |
|---|---|---|
| `consensus/core/src/config/params.rs` | Same path | Qaspa network/economics/activation/mass values vs upstream structure |
| `consensus/core/src/config/genesis.rs` | Same path | Qaspa genesis must be independently frozen |
| `consensus/core/src/network.rs` | Same path | NetworkType/NetworkId/Prefix and serialized consumers |
| `consensus/core/src/constants.rs` | Same path | block/tx/script limits and constants |
| `consensus/core/src/mass/mod.rs` | Same path; upstream also has `mass/units.rs` | Mass algorithm and unit abstractions; preserve PQ costs |
| `consensus/core/src/sign.rs` | Same path | Legacy helpers vs ML-DSA script enforcement |
| `consensus/core/src/hashing/sighash.rs` | Same path | Sighash compatibility and PQ domain separation |
| `consensus/core/src/tx.rs` | Same path | Transaction/UTXO model and bounds |
| `consensus/client/src/transaction.rs` | Same path | Client serialization/transaction compatibility |
| `consensus/client/src/utxo.rs` | Same path | UTXO client representation |
| `consensus/client/src/sign.rs` | Same path | Client signing helpers and signer routing |
| `consensus/client/src/signing.rs` | Qaspa path present; compare upstream tree | Signing abstraction and caller compatibility |
| `consensus/src/pipeline/*` | Same subsystem | Validation pipeline ordering and consensus context |
| `consensus/src/processes/transaction_validator/*` | Same subsystem | Isolated/header/UTXO-context validation |
| `consensus/src/processes/pruning_proof/*` | Same subsystem | Proof build/apply/validate |
| `consensus/src/model/stores/*` | Same subsystem | Persistent consensus state and migration |

### 49.2. Qaspa-specific cryptography and wallet paths

Qaspa tree includes these unique or Qaspa-specific areas that must be explicitly inventoried and preserved where required:

- `crypto/mldsa/` — ML-DSA implementation wrapper, parameters, keypair, master derivation, signing and verification.
- `crypto/mldsa-ffi/` — C/Go FFI surface and header/example.
- `crypto/stealth/` — ECDH, key derivation, sender/receiver, fuzz targets, property tests and benchmarks.
- `crypto/txscript/tests/integration_mldsa.rs`.
- `crypto/txscript/tests/mldsa_transactions_e2e.rs`.
- `crypto/txscript/tests/stealth_transactions.rs`.
- `wallet/keys/src/keypair_mldsa.rs`.
- `wallet/core/src/account/variants/mldsa_master.rs`.
- `wallet/core/src/account/variants/stealth.rs`.
- `wallet/core/src/tx/generator/stealth_signer.rs`.
- `wallet/core/src/tx/generator/stealth_change.rs`.
- `wallet/core/src/utxo/stealth_handler.rs`.
- `wallet/core/src/tests/account_mldsa_master.rs`.
- `wallet/core/src/tests/mldsa_master_payload.rs`.
- `wallet/core/src/tests/stealth_payload_migration.rs`.
- `wallet/core/src/tests/stealth_unlock_address.rs`.
- ML-DSA/stealth wallet fuzz targets and corpus.

These files are not disposable merely because upstream lacks an equivalent path. They must be mapped to their upstream insertion points and downstream callers. Some may be retained as-is; others may need adaptation to changed upstream wallet signer/UTXO APIs.

### 49.3. Upstream-only additions requiring explicit review

The recursive tree comparison shows examples of paths present upstream but not in the Qaspa tree baseline:

- `consensus/client/src/covenant.rs`;
- `consensus/core/src/hashing/covenant_id.rs`;
- `consensus/core/src/mass/units.rs`;
- `consensus/core/src/utxo/pre_toccata.rs`;
- `consensus/core/src/utxo/utxo_entry.rs`;
- `crypto/txscript/src/covenants.rs`;
- `indexes/utxoindex/src/stores/covenant_ids.rs`;
- `indexes/utxoindex/src/stores/db_metadata.rs`;
- `indexes/utxoindex/src/stores/script_public_keys.rs`;
- `mining/src/mempool/check_transaction_limits.rs`;
- `protocol/flows/src/ibd/proof.rs`;
- `protocol/flows/src/ibd/trusted_data.rs`;
- `protocol/flows/src/v10/*` IBD/pruning request modules;
- `rpc/core/src/model/utxo_cursor.rs`;
- `rpc/grpc/core/src/convert/utxo_cursor.rs`;
- upstream wallet transaction storage and UTXO sync modules.

These are examples from the tree, not a complete list of the 172-commit diff. Each must be inspected for intent and dependency. In particular:
- covenant files must be evaluated as a coherent feature set, not copied piecemeal;
- UTXO storage additions may affect DB schema and wallet/indexer assumptions;
- IBD proof/flow additions may depend on protocol version negotiation and pruning invariants;
- UTXO cursor APIs may require synchronized RPC, gRPC, wallet and service updates;
- mempool transaction limit modules may contain relevant security fixes even if their API differs.

### 49.4. Bridge paths

Qaspa and upstream both contain the bridge tree, including:
- `bridge/src/client_handler.rs`;
- `bridge/src/stratum_context.rs`;
- `bridge/src/stratum_listener.rs`;
- `bridge/src/stratum_server.rs`;
- `bridge/src/share_handler.rs`;
- `bridge/src/prom.rs`;
- `bridge/src/net_utils.rs`;
- `bridge/src/kaspaapi.rs`;
- configuration and static dashboard assets.

Because the bridge is inherited and also a Qaspa mining integration point, compare the complete upstream bridge diff. Preserve Qaspa payout/network changes while porting relevant security fixes. Test bridge/node API compatibility after both sides are integrated.

### 49.5. How to use this map

For each path:
1. Confirm it exists in current HEAD(s).
2. Determine whether it changed in the selected upstream range.
3. Identify Qaspa-side additions/deletions.
4. Trace direct callers and public API consumers.
5. Identify tests and fixtures.
6. Record the decision and evidence.
7. Re-run the map after upstream HEAD changes.

Do not hard-code this snapshot as the permanent migration checklist. The full Git inventory is the source of truth.


## 51. Финальные десять проверок полной расширенной версии документа

После добавления source-level path map выполнена финальная проверка документа целиком. Эти проверки относятся к полноте и внутренней согласованности migration plan; они не являются проверкой runtime implementation.

| Pass | Проверка | Результат |
|---|---|---|
| 1 | Baseline consistency: Qaspa/upstream SHA, PR #16/#17 context, branch origin | Сверено; исторические SHA помечены как snapshot, текущие HEAD нужно обновить перед implementation |
| 2 | Completeness: upstream-only и Qaspa-side inventory, удаления, переименования, tree paths | Добавлен source-level map; полный commit/file inventory остаётся обязательной фазой локального Git audit |
| 3 | Network identity: NetworkType, NetworkId, Prefix, Borsh, WASM, RPC, wallet, services | Добавлена propagation matrix и предупреждение о enum/serialization compatibility |
| 4 | Consensus: genesis, params, activation, DAA, GHOSTDAG, pruning, rewards | Разделены технический перенос и consensus policy; добавлены freeze points и differential gates |
| 5 | PQ: primitive, signer call graph, script validation, coinbase, mass, downgrade | Добавлены concrete signer/script/coinbase checks; Schnorr fallback запрещён для PQ-protected funds |
| 6 | Privacy: stealth ECDH, view tags, spend semantics, metadata | Реальные privacy claims отделены от roadmap; текущая Schnorr-based spend limitation обозначена |
| 7 | Storage/data: serialization, transaction IDs, UTXO, DB schema, IBD, recovery | Добавлены golden fixtures, versioning, upgrade matrix и rollback limits |
| 8 | Mining: node, bridge, ASIC, pool, payout and spend | Разделены компоненты и добавлен полный reward-to-PQ-spend qualification flow |
| 9 | Evidence: build, unit, fuzz, benchmark, differential, multi-node, review | Добавлена evidence matrix; compile/smoke не приравниваются к E2E/security proof |
| 10 | Scope and simplicity: unnecessary frameworks, PRs, speculative features | Оставлена одна integration campaign; нет требования переписывать сервисы, wallet или storage без доказанной причины |

### Проверки структуры и source map

- Проверено, что документ содержит 51 numbered sections.
- Проверена парность fenced code blocks.
- Source map сверён с recursive Git trees Qaspa и upstream; tree responses не были truncated.
- Отдельно перечислены Qaspa-specific ML-DSA/stealth paths и upstream-only covenant/IBD/UTXO additions как предметы review, а не автоматического переноса.
- Документ остаётся одним Markdown-файлом; runtime code и consensus параметры не менялись.
- Полный local Git diff, build/test baseline и реализационные gates остаются задачами будущей implementation campaign.



# Часть III. Исполнимая программа миграции и технические runbooks

Эта часть добавляет операционную конкретику: что именно должен сделать интегратор, в каком порядке, какие артефакты оставить, какие команды использовать как шаблоны, какие результаты проверить и при каких условиях переходить к следующей фазе. Команды ниже являются шаблонами для локального clone; перед запуском сверить актуальные package names, workflow scripts и branch names. Не запускать destructive команды над единственной копией проекта.

## 52. Единая структура рабочей области миграции

Рабочая область должна быть простой и воспроизводимой. Не требуется новый orchestration framework.

Рекомендуемая структура вне tracked source tree:

```text
qaspa-sync-work/
  qaspa/                  # clone Qaspa, integration branch
  rusty-kaspa/            # read-only upstream clone
  recovery/
    qaspa.bundle
    qaspa-refs.txt
    upstream.bundle
    upstream-refs.txt
    baseline-manifest.txt
  audit/
    baseline/
    upstream-commits/
    qaspa-commits/
    file-inventory/
    overlap/
    decisions/
    test-results/
    benchmarks/
  fixtures/
    consensus/
    transactions/
    wallet/
    storage/
  artifacts/
    build/
    logs/
    e2e/
```

Правила:
- `recovery/` создаётся до любых reset/rebase/merge.
- `audit/` содержит результаты анализа, но не приватные ключи и не пользовательские datadirs.
- `fixtures/` содержит только синтетические/публичные данные.
- `artifacts/` может быть большим и не должен попадать в Git.
- В каждом отчёте указывать SHA исходника, SHA integration commit, toolchain и команду.
- Не хранить API tokens, SSH private keys, wallet seeds, mainnet credentials или приватные config в этой структуре.

## 53. Bootstrap runbook: точная последовательность подготовки

### 53.1. Получить исходные репозитории

Шаблон команд:

```bash
mkdir -p qaspa-sync-work/{recovery,audit,fixtures,artifacts}
git clone https://github.com/qaspa-org/qaspa.git qaspa-sync-work/qaspa
git clone https://github.com/kaspanet/rusty-kaspa.git qaspa-sync-work/rusty-kaspa
cd qaspa-sync-work/qaspa
git remote -v
git fetch --all --tags --prune
```

Для upstream clone:
- убедиться, что origin указывает на официальный `kaspanet/rusty-kaspa`;
- не пушить в upstream;
- добавить Qaspa remote только при необходимости для read-only сравнения;
- не путать fork remotes и deployment remotes.

### 53.2. Сохранить refs

```bash
git bundle create ../recovery/qaspa.bundle --all
git show-ref > ../recovery/qaspa-refs.txt
git status --short --branch > ../recovery/qaspa-status.txt
git log --graph --decorate --oneline --all -n 300 > ../recovery/qaspa-history.txt
```

В upstream clone выполнить аналогично для bundle/refs/history.

Проверить bundle:
```bash
git bundle verify ../recovery/qaspa.bundle
git bundle list-heads ../recovery/qaspa.bundle
```

Проверка только существования bundle недостаточна: восстановить его в отдельный temporary clone и сравнить refs/HEAD/tree hash.

### 53.3. Проверить незакоммиченные данные

- `git status --porcelain=v2`;
- `git stash list`;
- `git worktree list --porcelain`;
- `git submodule status --recursive`;
- `git ls-files -o --exclude-standard`;
- отдельно проверить ignored paths, перечисленные в `.gitignore`, если они могут содержать source recovery.

Не добавлять ignored `repos/`, .env, local database, node_modules, build output или credentials в integration commit автоматически. Сначала определить происхождение и принадлежность данных.

### 53.4. Зафиксировать manifest

Создать текстовый manifest:
- repo URL;
- branch;
- commit SHA;
- commit timestamp;
- tree SHA;
- Rust version;
- Cargo version;
- OS/arch;
- submodule SHAs;
- active PRs;
- clean/dirty status;
- recovery bundle SHA256.

**Gate 53:** чистые/грязные изменения известны; recovery bundle восстановлен; нет неучтённых worktrees/stashes/ignored source artifacts.

## 54. Full history audit runbook

### 54.1. Проверка merge base

Шаблон:
```bash
git merge-base --all qaspa/master upstream/master
git log --graph --oneline --decorate --boundary qaspa/master...upstream/master
```

Если merge bases несколько, выяснить, почему история имеет criss-cross merges. Не выбирать произвольно один.

### 54.2. Списки commits

```bash
git log --reverse --format='%H %P %ad %s' --date=iso-strict <BASE>..upstream/master > audit/upstream-commits.txt
git log --reverse --format='%H %P %ad %s' --date=iso-strict <BASE>..qaspa/master > audit/qaspa-commits.txt
```

Для каждого merge commit проверить все parents. Commit count без parent topology недостаточен.

### 54.3. Полный diff inventory

```bash
git diff --find-renames --find-copies --name-status <BASE>..upstream/master > audit/upstream-files.txt
git diff --find-renames --find-copies --name-status <BASE>..qaspa/master > audit/qaspa-files.txt
git diff --stat <BASE>..upstream/master > audit/upstream-stat.txt
git diff --stat <BASE>..qaspa/master > audit/qaspa-stat.txt
```

Отдельно:
- binary files;
- LFS objects;
- submodule changes;
- generated files;
- Cargo.lock;
- workflow changes;
- deleted files;
- file mode changes.

Не использовать только diffstat. Для consensus/security paths сохранить полный patch и контекст.

### 54.4. Semantic overlap

Сформировать три списка:
1. Same path changed on both sides.
2. Upstream-only paths.
3. Qaspa-side paths.

Для каждого same-path файла определить:
- overlapping line ranges;
- independent changes in different functions;
- public API changes;
- invariant changes;
- test changes;
- whether automatic merge is semantically safe.

**Gate 54:** все commits и paths имеют stable IDs; количество файлов и additions/deletions получено локально без API truncation; каждый same-path consensus/PQ/security file назначен reviewer.

## 55. Migration decision ledger: минимальная форма и правила

Один TSV/CSV/Markdown table достаточно. Не строить отдельную базу решений.

Обязательные поля:
- `change_id`;
- `upstream_sha`;
- `qaspa_sha`;
- `path`;
- `subsystem`;
- `upstream_intent`;
- `qaspa_intent`;
- `semantic_overlap`;
- `consensus_impact`;
- `pq_impact`;
- `privacy_impact`;
- `data_api_impact`;
- `decision`;
- `test_id`;
- `reviewer`;
- `status`.

Статусы:
- `unreviewed`;
- `reviewing`;
- `accepted-for-port`;
- `adaptation-required`;
- `preserve-qaspa`;
- `skip-approved`;
- `implemented`;
- `verified`.

Не использовать статус `done`, если тест не выполнен. `skip-approved` требует причины, особенно для security fixes.

## 56. Практическая последовательность integration commits

Рекомендуемый порядок логических commits:

1. `sync: record upstream and qaspa baseline`
2. `sync: update workspace and compatible dependencies`
3. `adapt(network): preserve qaspa network identity contracts`
4. `sync(p2p): port transport hardening`
5. `sync(protocol): integrate compatible protocol and IBD changes`
6. `sync(consensus): port non-policy DAG correctness fixes`
7. `adapt(consensus): reconcile qaspa consensus parameters`
8. `sync(utxo): integrate state and validation fixes`
9. `sync(mempool): port admission and resource protections`
10. `adapt(txscript): preserve and reconcile qaspa script extensions`
11. `adapt(pq): integrate ML-DSA validation and signer contracts`
12. `adapt(mass): reconcile transaction and storage mass`
13. `sync(storage): migrate pruning and database compatibility`
14. `sync(wallet): adapt upstream wallet and UTXO APIs`
15. `sync(rpc): adapt protocol and service consumers`
16. `sync(mining): integrate bridge and template fixes`
17. `test(sync): add differential and multi-node monetary E2E`
18. `docs(sync): record decisions and limitations`

Это ориентир, а не требование создавать 18 пустых коммитов. Объединять соседние шаги допустимо, если они образуют один reviewable changeset и тесты локализуют регрессии. Не объединять consensus policy, PQ format и unrelated refactors в один большой коммит.

## 57. Подробный playbook для разрешения конфликтов

### 57.1. До редактирования

Для каждого конфликтного файла:
1. Открыть Qaspa baseline version.
2. Открыть upstream baseline version.
3. Открыть общий ancestor version.
4. Прочитать полный commit context обеих сторон.
5. Найти callers и trait implementations.
6. Найти tests/fixtures.
7. Определить, затрагивает ли код consensus, serialization, state, PQ или security.

### 57.2. Во время разрешения

- Не использовать массовое `accept theirs` для consensus/crypto.
- Не использовать массовое `accept ours` для security fixes.
- Не удалять failing tests, чтобы merge стал зелёным.
- Не менять expected values без причины.
- Не менять public API без поиска всех callers.
- Не заменять checked arithmetic на saturating arithmetic автоматически.
- Не увеличивать limits без анализа resource cost.
- Не сохранять старую реализацию только потому, что она уже есть.
- Не принимать upstream новую функцию только потому, что она новее.

### 57.3. После разрешения

- Просмотреть итоговый файл целиком, а не только conflict markers.
- Проверить `git diff --check`.
- Проверить отсутствие conflict markers.
- Запустить targeted tests.
- Запустить relevant downstream crate checks.
- Сравнить behavior vectors.
- Обновить decision ledger.

### 57.4. Conflict acceptance record

Для high-risk file сохранить:
- before/after SHA;
- upstream commit(s);
- Qaspa commit(s);
- выбранная реализация;
- почему альтернативы отвергнуты;
- tests;
- независимый reviewer.

## 58. Подробная миграция NetworkType, NetworkId и address Prefix

Эта миграция должна быть отдельной до интеграции wallet/services, так как network identity влияет на большое число consumers.

### 58.1. Сначала построить полный consumer graph

Поискать usages:
- `NetworkType`;
- `NetworkId`;
- `Prefix`;
- `NetworkId::new`;
- `NetworkId::with_suffix`;
- `FromStr`;
- `TryFrom<Prefix>`;
- `default_rpc_port`;
- `default_json_rpc_port`;
- `NetworkType::iter`;
- network serialization/deserialization;
- network-specific address parsing.

Consumer categories:
- consensus;
- CLI;
- RPC;
- gRPC/wRPC;
- WASM;
- wallet;
- address crate;
- bridge;
- services;
- explorer/indexer;
- tests/fixtures;
- config examples.

### 58.2. Выбрать representation

До кода сравнить минимум:
- new explicit `QaspaMainnet`/network type;
- unique chain/network identifier layered over upstream type;
- explicit Qaspa prefix and network mapping while retaining generic network type.

Оценивать:
- serialization compatibility;
- enum discriminants;
- Borsh/WASM bindings;
- RPC schema;
- wallet database compatibility;
- address prefix collision;
- testnet/devnet behavior;
- third-party SDK ergonomics.

Не выбирать вариант только потому, что он требует меньше строк.

### 58.3. Implementation order

1. Define canonical network identity type.
2. Define address prefix and encode/decode rules.
3. Add explicit conversion tests.
4. Add RPC/CLI parsing.
5. Add WASM serialization tests.
6. Update wallet network metadata.
7. Update bridge network selection.
8. Update service configuration.
9. Add negative cross-network tests.
10. Only then switch Qaspa mainnet configuration.

### 58.4. Required tests

- Qaspa mainnet address round-trip.
- Qaspa testnet address round-trip.
- Kaspa mainnet address rejected by Qaspa-specific parser where intended.
- Qaspa address rejected by Kaspa-specific parser where intended.
- network ID round-trip through Borsh/Serde/RPC/WASM.
- wallet database retains network identity.
- CLI default is explicit and never silently chooses Kaspa mainnet.
- bridge cannot send a Qaspa payout to a Kaspa network node by accidental default.

**Gate:** all consumers resolve the same chain identity and no serialization ambiguity remains.

## 59. Подробная миграция Genesis и consensus parameters

### 59.1. Inventory every consensus parameter

Для каждой field в `Params`:
- value;
- source (upstream default / Qaspa override);
- consensus-visible?;
- activation-dependent?;
- network-specific?;
- used by wallet/miner?;
- test vector;
- decision owner.

Не ограничиваться `MAINNET_PARAMS`: testnet/devnet/simnet overrides также влияют на тесты и возможные публичные сети.

### 59.2. Build a parameter diff

Сравнить:
- max block mass;
- max inputs/outputs;
- max script public key length;
- max signature script length;
- coinbase payload limits;
- mass coefficients;
- storage mass parameter;
- blockrate;
- GHOSTDAG K;
- DAA windows;
- timestamp tolerance;
- pruning depth;
- finality depth;
- merge depth;
- coinbase maturity;
- subsidy/emission fields;
- activation flags;
- PoW target limits.

Каждое отличие должно быть объяснено. Не все отличия нужно сохранять навсегда: некоторые Qaspa изменения могут быть экспериментальными или некорректными. Но их нельзя удалять без проверки.

### 59.3. Genesis creation workflow

1. Freeze chosen network identity.
2. Freeze emission/reward rules.
3. Freeze PQ output/coinbase design.
4. Freeze block/DAA parameters.
5. Construct genesis transactions and payload.
6. Compute merkle root.
7. Compute UTXO commitment.
8. Compute genesis header hash.
9. Validate PoW target/nonce.
10. Recompute using independent code path/tool.
11. Add fixed expected vectors.
12. Verify every supported node build returns the same genesis.
13. Verify wallet/CLI/services display the same network and genesis hash.
14. Publish a genesis manifest for review before mainnet.

Не генерировать final genesis до решения coinbase PQ format. Не менять genesis после launch без отдельного protocol migration; в обычной модели genesis immutable.

### 59.4. Genesis manifest

Хранить:
- network ID;
- address prefix;
- genesis hash;
- merkle root;
- UTXO commitment;
- timestamp;
- bits/target;
- nonce;
- DAA score;
- initial payload;
- emission/subsidy rule version;
- activation map;
- software commit;
- generation tool commit;
- independent recomputation result.

**Gate:** Qaspa mainnet не использует случайно Kaspa genesis/defaults; параметры проверены независимым способом.

## 60. Подробная миграция ML-DSA и PQ transaction format

### 60.1. Algorithm/parameter decision

Зафиксировать:
- FIPS 204 implementation and version;
- ML-DSA parameter set;
- public key/signature exact lengths;
- domain separation;
- message prehash policy, если применяется;
- serialization;
- script version/opcode;
- verification cost model;
- wallet backup compatibility.

Не смешивать parameter sets в одном неразмеченном byte format. Level должен быть явно связан с key/script representation.

### 60.2. Script/output format

Сравнить:
- direct public key in script;
- compact commitment/anchor;
- separate key registration/authority output;
- delegation/rotation design.

Для каждого варианта проверить:
- binding to spend authority;
- replay/domain separation;
- revocation and key rotation;
- recovery if master key lost;
- consensus verification complexity;
- output size;
- UTXO storage mass;
- coinbase script limit;
- wallet scanning;
- upgrade path.

Не внедрять master-anchor только ради уменьшения размера без доказательства, что spend authority невозможно подменить/отозвать неверно.

### 60.3. Sighash and domain separation

Проверить, что ML-DSA signature commits to:
- correct transaction fields;
- input index;
- previous output/script context;
- amount/value context where required by design;
- network/chain domain if protocol specifies;
- script version;
- hash type;
- signature algorithm and parameter set.

Не переиспользовать Schnorr sighash assumptions без анализа. Изменение sighash меняет spend semantics и должно быть версионировано/протестировано.

### 60.4. Script engine execution

Проверить:
- opcode cost;
- maximum signature length;
- maximum public key length;
- stack element limits;
- script length;
- malformed pushdata;
- sigop counter;
- cache identity;
- parallel verification;
- failure/error mapping.

ML-DSA verification cost нельзя приравнивать к одному дешёвому Schnorr sigop без benchmark. Если используется единый sigop abstraction, его weight должен быть обоснован измерениями и защищать от CPU DoS.

### 60.5. Wallet signer routing

Wallet должен выбирать signer по output/script type, не по эвристике наличия ключа:
- PQ output -> ML-DSA signer only;
- legacy output -> legacy signer only if policy permits;
- unknown script -> explicit unsupported error;
- invalid PQ metadata -> fail closed.

Generic signer API не должен silently downgrade. Добавить тесты, где в wallet одновременно есть PQ и legacy keys, а input script однозначно выбирает нужный signer.

### 60.6. Coinbase/PQ payout

Рассмотреть отдельно:
- miner script field size;
- coinbase payload format;
- direct PQ public key;
- committed/registered payout key;
- mining pool payout model;
- reward maturity;
- key rotation and recovery.

Не разрешать production mining reward на адрес, который wallet не может обнаружить/расходовать PQ-safe способом.

**Gate:** один реальный Qaspa mining reward проходит весь путь до PQ spend без legacy fallback.

## 61. Подробная миграция Stealth и privacy

### 61.1. Capability inventory

Для каждой функции пометить:
- implemented;
- tested;
- E2E verified;
- PQ-safe?;
- privacy property;
- limitations.

Не использовать слово «private» как единственную характеристику. Указать, что именно скрывается и от кого.

### 61.2. Sender/receiver data flow

Пройти:
1. recipient key generation;
2. public address encoding;
3. ephemeral sender key;
4. ECDH;
5. shared secret derivation;
6. view tag;
7. one-time output;
8. wallet scan;
9. spend key derivation;
10. transaction signing;
11. recovery/import.

Проверить domain separation и отсутствие повторного использования ephemeral secrets. Проверить malformed point/key handling.

### 61.3. Quantum threat

Если stealth discovery использует secp256k1 ECDH, не заявлять quantum resistance. Если spend использует Schnorr, такой spend не удовлетворяет обязательной PQ spend policy.

Для MVP:
- либо отключить stealth spend/outputs на PQ protected funds;
- либо иметь отдельно специфицированный PQ-safe construction, прошедший independent cryptographic review.

Не смешивать receiver privacy feature с spend authorization security.

### 61.4. Privacy leakage tests

Проверить:
- публичные address reuse;
- view tag collisions;
- timing correlation;
- change output patterns;
- logs/metrics;
- RPC/indexer metadata;
- explorer address lookup;
- wallet scan cache;
- backup metadata.

Не добавлять в explorer/indexer функции, раскрывающие stealth recipient identity без scan key. Не логировать ephemeral secrets, scan keys и derived spend keys.

**Gate:** заявленные privacy properties подтверждены тестами и threat model; unsafe path недоступен в PQ protected MVP.

## 62. Подробная миграция UTXO, mempool и pruning

### 62.1. UTXO invariants

Для каждого output:
- создаётся один раз;
- имеет canonical outpoint;
- сохраняет amount/script/version/DAA/coinbase metadata;
- расходуется не более одного раза;
- удаляется из spendable set при принятом spend;
- корректно восстанавливается при reorg;
- одинаково интерпретируется после restart.

### 62.2. Mempool invariants

Проверить:
- coinbase cannot enter mempool;
- invalid PQ signature rejected before relay;
- double spend rejected;
- conflicting tx policy deterministic;
- fee/mass bounds;
- resource limits;
- dependency handling;
- eviction and replacement rules;
- reorg reinsertion;
- restart behavior, если mempool persistence exists.

### 62.3. Pruning/UTXO commitment

Сравнить upstream pruning changes по:
- proof input/output;
- UTXO commitment format;
- multiset/hash algorithm;
- proof verification order;
- trusted/untrusted data;
- pruning point;
- historical state availability.

Не переносить только proof verifier без связанных changes в producer/consumer и stored state. Для каждого pruning vector иметь valid and tampered variants.

### 62.4. State consistency

После одинакового блока на нескольких узлах сравнить:
- UTXO count;
- total supply;
- per-outpoint data;
- commitment/hash;
- pruning metadata;
- accepted/rejected transactions.

Сумма UTXO должна согласовываться с emission/burn rules; не использовать только количество записей как проверку.

**Gate:** UTXO/commitment одинаковы, double spend невозможен, pruning proof tampering отклоняется.

## 63. Подробная миграция IBD и protocol v11/chunked sync

### 63.1. Protocol negotiation

Зафиксировать:
- supported protocol versions;
- minimum version;
- chunk support capability;
- request/response IDs;
- maximum chunk size;
- total object bounds;
- timeout/retry policy;
- compatibility behavior.

Не считать backward compatibility доказанной только потому, что upstream пишет о v10/v11 compatibility. Проверить фактические Qaspa network identifiers и message semantics.

### 63.2. Chunk lifecycle

Проверить:
1. request;
2. peer authorization/selection;
3. response metadata;
4. chunk boundaries;
5. checksum/hash;
6. validation;
7. persistence;
8. acknowledgment/progress;
9. retry;
10. cancellation;
11. resume after restart.

Частично полученные данные не должны попадать в consensus state до полной проверки и атомарного commit.

### 63.3. Adversarial sync

- missing chunk;
- duplicate chunk;
- out-of-order chunk;
- corrupted chunk;
- oversized metadata;
- peer disconnect;
- conflicting peer responses;
- disk full;
- process kill;
- stale sync token;
- malicious trusted-data response.

### 63.4. Performance

Измерить:
- initial sync duration;
- throughput;
- peak memory;
- disk write amplification;
- CPU validation;
- retry rate;
- peer bandwidth;
- resume time.

**Gate:** fresh sync and interrupted/resumed sync дают идентичный validated state на независимых узлах.

## 64. Подробная миграция RPC, wallet API и service contracts

### 64.1. API inventory

Для каждого RPC/wRPC/gRPC method:
- method name;
- request type;
- response type;
- required/optional fields;
- error semantics;
- pagination;
- network identity;
- auth/permissions;
- version availability;
- callers.

### 64.2. Contract migration

1. Сохранить current Qaspa API snapshot.
2. Сравнить upstream API changes.
3. Определить additive vs breaking.
4. Обновить server implementation.
5. Обновить Rust client.
6. Обновить CLI/wallet.
7. Обновить WASM bindings.
8. Обновить services/indexers.
9. Добавить contract tests.
10. Удалять старый API только при explicit versioning/deprecation policy.

### 64.3. Service compatibility

Для каждого восстановленного сервиса:
- build;
- config validation;
- node endpoint;
- network identity;
- address prefix;
- block/transaction IDs;
- pagination;
- websocket reconnect;
- reindex/resync;
- failure handling.

Не проводить массовый refactor service repos в core sync. Исправлять только контрактные несовместимости.

**Gate:** каждый MVP consumer обращается к правильной Qaspa сети и обрабатывает новые API responses.

## 65. Подробная миграция Stratum Bridge и mining integration

### 65.1. Job lifecycle

Проверить:
- new job;
- job update;
- clean jobs;
- extranonce allocation;
- target/difficulty;
- share submission;
- stale share;
- duplicate share;
- invalid nonce;
- block candidate;
- block submission;
- accepted/rejected result.

### 65.2. Resource/security behavior

Проверить:
- client count;
- per-client memory;
- idle timeout;
- read/write timeout;
- malformed JSON;
- oversized line/frame;
- reconnect flood;
- metrics label cardinality;
- close/half-close;
- file/path handling;
- logging of secrets and credentials.

### 65.3. Network and payout safety

- Bridge must bind to explicit Qaspa node endpoint.
- Payout address must parse as Qaspa address.
- Wrong-network prefix rejected.
- Coinbase script size checked before job publication.
- Reward destination must be spendable under Qaspa PQ policy.
- Node and bridge must agree on template, target and block validity.

### 65.4. Hardware qualification report

Сохранить:
- hardware/client model;
- firmware;
- bridge commit;
- node commit;
- network/genesis hash;
- job protocol;
- share acceptance;
- block acceptance;
- payout script;
- reward maturity;
- PQ spend tx ID;
- second-node confirmation.

**Gate:** подтверждён не только Stratum handshake, но и реальный принятый блок с последующим безопасным расходованием награды.

## 66. Финальная migration execution checklist

### Before first integration commit
- [ ] Fresh Qaspa/upstream refs fetched.
- [ ] Recovery bundles created and restored.
- [ ] All branches/PRs/worktrees/stashes inventoried.
- [ ] Baseline test results saved.
- [ ] Full commit/file inventory generated.
- [ ] All Qaspa-side changes mapped.
- [ ] Consensus/PQ files have named reviewers.

### Before consensus integration
- [ ] Network identity decision documented.
- [ ] Genesis and params diff understood.
- [ ] Activation map complete.
- [ ] Consensus corpus generated.
- [ ] Transaction/script formats mapped.
- [ ] PQ coinbase design decision prepared.

### Before wallet/mining integration
- [ ] UTXO/mempool semantics stable.
- [ ] Mass/fee vectors pass.
- [ ] Serialization stable.
- [ ] RPC contracts updated.
- [ ] PQ signer routing fail-closed.
- [ ] Bridge uses Qaspa network explicitly.

### Before final Draft PR is marked ready
- [ ] All 12 migration gates pass.
- [ ] Full CI required checks pass.
- [ ] No queued/skipped required checks.
- [ ] Multi-node monetary E2E passes.
- [ ] Independent consensus/PQ review complete.
- [ ] 30 plan review passes are not substituted for implementation review.
- [ ] All unresolved decisions and limitations are explicit.
- [ ] Mainnet launch is not implied by sync completion.

## 67. Последний принцип практической реализации

Каждая фаза должна заканчиваться не количеством перенесённых строк, а проверяемым состоянием:

- понятен исходный код;
- понятна цель upstream изменения;
- сохранены необходимые Qaspa свойства;
- известны последствия для downstream consumers;
- тесты доказывают требуемое поведение;
- recovery path существует;
- следующий этап может начинаться без скрытого долга.

Если upstream реализация лучше и полностью совместима — использовать её. Если Qaspa содержит уникальное необходимое поведение — сохранить и адаптировать. Если изменение меняет consensus или PQ trust model — не принимать автоматически. Если функция не нужна MVP — явно отложить, не создавая её альтернативную реализацию.

Так достигается полная синхронизация без механического переноса всего подряд и без переписывания проекта ради самого процесса миграции.


## 68. Десять adversarial проходов по исполнимым runbooks (52–67)

Эти проходы проверяют, что расширенная инструкция действительно применима инженером и не предлагает опасные или лишние операции.

1. **Recovery safety:** проверено, что bundle создаётся до destructive operations, отдельно восстанавливается и не смешивается с secrets/ignored user data. Уточнено, что `git status`, stash, worktree, submodule и ignored source inventory проверяются до integration.
2. **Git history correctness:** merge-base может быть множественным; commit ancestry и merge parents сохраняются; локальный diff нужен вместо ограниченного GitHub preview.
3. **Workspace reproducibility:** toolchain, lockfile, features и targets фиксируются; unrelated dependency refresh не требуется.
4. **Network identity:** добавлена отдельная миграция consumers, enum/Borsh/WASM risk и negative cross-network tests; нельзя ограничиваться одним enum edit.
5. **Consensus freeze:** genesis не генерируется до решений по PQ payout, economics и network identity; параметры всех сетей сравниваются, а не только mainnet.
6. **PQ spend correctness:** script/output, sighash, opcode cost, cache identity, signer routing, coinbase и UTXO lifecycle связаны в одном проверяемом денежном пути.
7. **State/data rollback:** database migration отделена от consensus activation; после activation rollback бинарника может вызвать split, поэтому нужна upgrade policy.
8. **IBD and P2P adversarial behavior:** chunk ordering, partial writes, retry, malformed sizes, decompression and peer disconnect включены в тестовый план.
9. **Mining reality check:** Stratum handshake не считается mining success; требуется принятый блок, Qaspa coinbase, maturity и PQ spend.
10. **Scope economy:** runbooks используют стандартные Git/Cargo/test tools, один decision ledger, одну integration campaign и не требуют нового migration framework или отдельного PR на каждую фазу.

### Исправления и итог

- Уточнено, что команды — шаблоны, а не слепо исполняемый скрипт для любого checkout.
- Добавлены manifest/recovery verification steps.
- Добавлена проверка всех branches, worktrees, stashes, submodules и ignored sources.
- Добавлена migration ledger schema и status lifecycle.
- Добавлен порядок логических commits с разрешением объединять их для reviewability.
- Добавлен playbook conflict resolution до/во время/после ручного разрешения.
- Network identity, genesis, ML-DSA, stealth, UTXO, IBD, RPC/services и Stratum получили отдельные пошаговые runbooks.
- Добавлены concrete gates перед первым integration commit, consensus integration, wallet/mining integration и ready-for-review.
- Никаких runtime changes и consensus policy changes не внесено.



# Часть IV. Детальная операционная карта реализации, контроль переходов и проверка готовности

## 69. Общая модель состояний миграции

Миграция должна иметь конечный автомат состояний, но не отдельный orchestration service. Состояния фиксируются в PR description и коротком migration ledger.

| State | Смысл | Допустимые действия | Запрещённый переход |
|---|---|---|---|
| S0 Baseline unknown | исходники ещё не зафиксированы | только чтение, recovery, inventory | merge/integration |
| S1 Baseline protected | refs и recovery подтверждены | аудит, тесты baseline | destructive history operations |
| S2 Inventory complete | commits/files классифицированы | выбрать integration method | принимать неизвестный diff |
| S3 Integration prepared | disposable merge/patch strategy проверена | начать изменения по фазам | менять master |
| S4 Infrastructure integrated | workspace/deps/common contracts согласованы | P2P и независимые subsystem work | принимать consensus изменения без gate |
| S5 Network layer qualified | P2P/protocol проверены | DAG/consensus integration | public testnet с несовместимыми узлами |
| S6 Consensus qualified | DAG/DAA/UTXO core доказаны | tx/mempool/mass integration | включать неизвестные activation rules |
| S7 Monetary path qualified | tx/script/PQ/mass/coinbase согласованы | wallet/mining/service E2E | считать mainnet-ready без reward spend |
| S8 Full integration qualified | IBD/storage/RPC/mining/services E2E | независимый review | merge при открытых critical findings |
| S9 Merge-ready | required checks PASS, independent review APPROVED | owner approval и merge по protection rules | обход branch protection |
| S10 Post-merge verified | main HEAD и post-merge checks подтверждены | release qualification | объявлять mainnet launch без отдельного release gate |

Состояние Sx присваивается только по evidence. Нельзя повышать state по проценту LOC, числу закрытых задач или факту успешной сборки.

### 69.1. Transition record

Для каждого перехода сохранять:
- previous state;
- target state;
- integration SHA;
- checks/evidence links;
- unresolved findings;
- reviewer;
- date;
- decision.

## 70. Планировщик миграции: work packages и их зависимости

Каждый work package имеет владельца, входы, результат, тесты и критерии выхода. Один package не должен дублировать соседний.

| WP | Work package | Prerequisites | Output | Gate |
|---|---|---|---|---|
| WP-00 | Protect baseline | none | refs, bundles, manifest | restore verified |
| WP-01 | Full source inventory | WP-00 | commit/file/overlap ledger | 100% changes classified |
| WP-02 | Workspace/dependencies | WP-01 | buildable integrated workspace | build + metadata |
| WP-03 | Network identity | WP-01, WP-02 | explicit Qaspa network contract | cross-network tests |
| WP-04 | P2P/protocol | WP-02, WP-03 | bounded transport | malformed/resource tests |
| WP-05 | Consensus DAG/DAA | WP-02, WP-03 | deterministic DAG core | differential corpus |
| WP-06 | Transaction/scripts | WP-05 | agreed transaction/script contract | script/tx vectors |
| WP-07 | UTXO/mempool | WP-05, WP-06 | correct spend/state lifecycle | double-spend/reorg tests |
| WP-08 | Mass/fees | WP-06, WP-07 | PQ-aware mass and fee rules | golden mass vectors |
| WP-09 | Pruning/storage/IBD | WP-04, WP-05, WP-07 | recoverable sync/storage | fresh/resume/restart |
| WP-10 | Wallet/RPC/SDK | WP-03, WP-06, WP-08, WP-09 | compatible clients | receive/send/restore |
| WP-11 | Mining/bridge | WP-03, WP-06, WP-07, WP-08 | working miner path | accepted block + payout |
| WP-12 | Services | WP-03, WP-09, WP-10 | compatible restored services | service E2E |
| WP-13 | Full network qualification | WP-04..WP-12 | full testnet evidence | all critical gates |
| WP-14 | Independent review/release candidate | WP-13 | merge-ready evidence | APPROVED + checks |

Parallelizable:
- WP-01 audit can run with baseline test investigation after WP-00.
- WP-03 network identity analysis can run with WP-02 dependency work.
- WP-11 bridge review can start before consensus implementation, but final hardware test waits for WP-07/08.
- WP-10 wallet call graph audit can start during WP-05, but final spend E2E waits for WP-08/09.
- WP-12 service inventory can start early, but contract integration waits for RPC/IBD decisions.

## 71. Standard work package template

Every implementation work package must contain exactly the information needed to review and verify it:

### 71.1. Input
- source Qaspa SHA;
- source upstream SHA(s);
- paths/commits included;
- dependency package(s);
- baseline test status.

### 71.2. Change
- intended upstream behavior;
- Qaspa behavior that must remain;
- exact files/API/contracts affected;
- decision type;
- explicit non-changes.

### 71.3. Risk
- consensus impact;
- funds/security impact;
- PQ/privacy impact;
- wire/storage/API impact;
- performance/resource impact.

### 71.4. Verification
- targeted test command;
- expected result;
- differential fixture;
- fuzz/benchmark where relevant;
- downstream consumers tested;
- evidence link.

### 71.5. Exit
- code committed;
- no unexplained diff;
- targeted tests PASS;
- required independent review complete;
- ledger updated;
- next dependency unlocked.

Do not create separate ADRs for trivial changes. Use this template in PR/commit notes or the ledger for meaningful changes.

## 72. Build and test command catalogue

Exact crate names and feature flags must be verified against the current workspace and workflows. Commands below are standard starting points, not guaranteed exact for every checkout.

### 72.1. Repository integrity
```bash
git status --short --branch
git diff --check
git diff --name-status <BASE>...HEAD
git diff --stat <BASE>...HEAD
git grep -n -E '^(<<<<<<<|=======|>>>>>>>)' -- ':!*.lock'
```

Expected:
- clean tree after commits;
- no whitespace errors;
- no unresolved conflict markers;
- diff paths match the approved ledger.

### 72.2. Cargo metadata and lockfile
```bash
cargo metadata --locked --format-version 1 > /tmp/qaspa-metadata.json
cargo tree --locked -e normal
cargo tree --locked -d
```

Expected:
- metadata resolves with committed lockfile;
- duplicate dependencies are understood, not automatically eliminated;
- unexpected dependency source/version changes are explained.

### 72.3. Workspace checks
```bash
cargo check --workspace --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Run only if these are supported by current workspace features and existing CI conventions. If upstream CI uses narrower package groups, preserve the canonical CI command set rather than introducing an expensive duplicate.

### 72.4. Targeted crate checks

Examples, after verifying package names:
```bash
cargo test -p kaspa-consensus-core --locked
cargo test -p kaspa-txscript --locked
cargo test -p kaspa-mldsa --locked
cargo test -p kaspa-stealth --locked
cargo test -p kaspa-wallet-core --locked
cargo test -p kaspa-bridge --locked
```

If package names differ, use `cargo metadata` to identify exact names. Do not silently skip a suite because the sample package name is wrong.

### 72.5. Cross-target checks

Use the exact supported target list from CI. Typical checks:
```bash
rustup target list --installed
cargo check --target wasm32-unknown-unknown --locked
```

Do not assume WASM support for native-only crypto/FFI modules. Use existing feature gates and CI jobs.

### 72.6. Test evidence capture

For each command record:
- exact command;
- exit code;
- start/end time;
- commit SHA;
- OS/architecture;
- toolchain;
- test counts;
- log/artifact link.

A copied terminal excerpt without command/SHA is not sufficient evidence for a gate.

## 73. Phase-by-phase exact exit criteria

### 73.1. WP-00 baseline exit
- Both repos cloned from canonical remotes.
- Baseline SHAs recorded.
- Recovery bundles verified and restored.
- PRs/branches/worktrees/stashes inspected.
- No source-only ignored files left unaccounted.
- Baseline build/test failures recorded.

### 73.2. WP-01 inventory exit
- Full commit graph generated.
- All upstream commits classified.
- All Qaspa-side commits classified.
- Full file changes generated locally.
- Renames/deletions/binaries/submodules reviewed.
- Same-path overlaps reviewed semantically.
- New upstream-only paths assigned decisions.
- Qaspa-side paths assigned preservation/replacement decisions.

### 73.3. WP-02 workspace exit
- All required crates present.
- Cargo.lock consistent.
- MSRV/toolchain decision explicit.
- Native/WASM/FFI target matrix known.
- No unexpected dependency replacement.
- Baseline-supported targets build.

### 73.4. WP-03 network identity exit
- Canonical Qaspa network identity decision documented.
- Address prefixes round-trip.
- Network serialization round-trip.
- CLI/RPC/WASM/wallet/services consume same identity.
- Wrong-network negative tests pass.
- Genesis remains intentionally Qaspa-specific.

### 73.5. WP-04 P2P exit
- Message bounds validated before expensive allocation.
- Decompression bounds enforced.
- Peer lifecycle resource limits enforced.
- Protocol negotiation tested.
- Malformed/oversized messages rejected.
- Valid Qaspa blocks/transactions relay.

### 73.6. WP-05 consensus exit
- DAA/GHOSTDAG deterministic corpus passes.
- Genesis and params are explicitly Qaspa.
- Activation table reviewed.
- Pruning/virtual state invariants reviewed.
- No unexplained state divergence.
- Arithmetic boundaries covered.

### 73.7. WP-06 transaction/script exit
- Serialization and transaction IDs validated.
- Script version/opcode mapping documented.
- Signature hash and domain separation validated.
- ML-DSA valid/invalid/wrong-level vectors pass.
- Legacy path cannot spend PQ-protected output.
- Resource limits cover real payload sizes.

### 73.8. WP-07 UTXO/mempool exit
- Coinbase rejected from mempool.
- Double-spend and duplicate inputs rejected.
- UTXO lifecycle deterministic.
- Reorg restores/removes entries correctly.
- Invalid PQ spends rejected before acceptance/relay.
- Node state equality passes.

### 73.9. WP-08 mass/fees exit
- Formula and parameters reconciled.
- Real ML-DSA signed tx corpus measured.
- Storage mass and compute mass covered.
- Fee estimate and consensus admission agree.
- Max-size boundary and resource tests pass.

### 73.10. WP-09 storage/IBD exit
- Fresh sync passes.
- Interrupted/resumed sync passes.
- Chunk corruption/reordering rejected.
- Pruning proof valid/tampered cases pass.
- Restart and recovery pass.
- UTXO/commitment equality across nodes.

### 73.11. WP-10 wallet/RPC exit
- Qaspa network selected explicitly.
- Address derivation and parsing pass.
- PQ signer routing is fail-closed.
- Fee/mass matches consensus.
- Receive/send/restore passes.
- RPC/SDK/services use current contract.

### 73.12. WP-11 mining exit
- Bridge connects to explicit Qaspa network.
- ASIC job/share flow passes.
- Block submission accepted.
- Qaspa coinbase reward is correct.
- Maturity enforced.
- Reward can be discovered and spent through PQ path.

### 73.13. WP-12 services exit
- Restored services still build.
- Indexer catches up from clean node.
- API/socket reconnect works.
- Address/network formats match Qaspa.
- No cross-network mixing.
- No secret/stealth scan key leakage.

### 73.14. WP-13 full network exit
- Multi-node testnet stable.
- All nodes agree on consensus state.
- Monetary and mining flows pass.
- Restart/IBD/pruning passes.
- Load/resource tests pass.
- All P0/P1 findings closed or explicitly accepted by owner if non-blocking.

### 73.15. WP-14 final exit
- Independent review APPROVED.
- Required checks PASS.
- No queued/skipped required checks.
- Draft is marked ready only after gates.
- Branch protection satisfied.
- Owner approves merge.
- Post-merge main verification passes.

## 74. Migration test case format

Use a consistent case format so tests can be mapped to requirements:

```text
Test ID:
Requirement:
Source Qaspa SHA:
Upstream commit(s):
Test fixture:
Setup:
Action:
Expected result:
Observed result:
Evidence/log:
Consensus-sensitive: yes/no
Funds-sensitive: yes/no
PQ-sensitive: yes/no
Regression owner:
```

A test case should prove one primary property. Avoid giant tests that perform ten unrelated assertions and provide no useful failure localization.

## 75. Required negative test scenarios

### 75.1. Network identity
- Wrong network address supplied to wallet.
- Kaspa peer connects to Qaspa seed endpoint.
- Wrong genesis hash peer.
- RPC reports different network from consensus params.
- WASM serializes enum to a different network than Rust.
- Wallet DB reopened under different network config.

Expected: explicit rejection or isolated network context; never silent aliasing.

### 75.2. PQ authorization
- PQ UTXO spent with Schnorr.
- PQ UTXO spent with missing signature.
- Wrong ML-DSA level.
- Truncated signature/key.
- Modified sighash field.
- Signature reused for another input/transaction.
- Legacy wallet signer selected for PQ output.
- PQ script interpreted as unknown legacy script and accepted.

Expected: deterministic rejection.

### 75.3. Resource limits
- Oversized message before allocation.
- Huge collection count with tiny payload.
- Decompression bomb.
- Excessive parents.
- Huge signature script.
- Excessive parallel ML-DSA verifications.
- Mempool flood with invalid expensive transactions.
- Prometheus high-cardinality labels.

Expected: bounded CPU/memory and clean rejection/backpressure.

### 75.4. State integrity
- Duplicate outpoint.
- Double-spend in same block.
- Reorg after mempool admission.
- Interrupted DB write.
- Interrupted IBD chunk.
- Pruning proof tampered.
- Restart after partial migration.
- Reindex from raw validated data.

Expected: no accepted invalid state and deterministic recovery.

## 76. Observability and diagnostics requirements

Migration must preserve enough diagnostics to debug network integration without leaking secrets.

Required operational metrics/logs:
- node version and source SHA;
- network ID and genesis hash;
- peer protocol version;
- peer disconnect/reject reason category;
- IBD phase/progress;
- block validation failure category;
- pruning proof status;
- UTXO state/commitment diagnostics;
- mempool rejection category;
- transaction mass and fee;
- ML-DSA verification result category (not key/signature bytes);
- bridge connection/share/job status;
- storage recovery/migration status.

Never log:
- private keys;
- ML-DSA secret key bytes;
- stealth scan keys;
- ECDH shared secrets;
- wallet seed;
- raw authorization tokens;
- sensitive user metadata.

Metrics labels must be bounded. Do not label metrics by arbitrary peer address, transaction ID, wallet address or untrusted string if that creates unbounded cardinality.

## 77. Security review of arithmetic and resource accounting

For every arithmetic change from upstream, classify the operation:
- money amount;
- subsidy/reward;
- fee;
- mass;
- difficulty/target;
- timestamp/DAA;
- count/length;
- allocation size;
- storage index.

For each operation:
1. Determine valid input range.
2. Determine maximum reachable value.
3. Identify integer type and conversion path.
4. Check overflow/underflow.
5. Check division and rounding.
6. Check signed/unsigned conversion.
7. Check whether saturation is consensus-correct.
8. Add boundary vectors.
9. Fuzz malformed external inputs.
10. Compare result across supported architectures.

For resource accounting:
- validate lengths before allocating;
- use checked conversions for external lengths;
- enforce per-peer and global caps;
- avoid unbounded queues;
- avoid unbounded metric labels;
- ensure cancellation releases resources;
- ensure errors close/recycle resources correctly.

Do not treat a Clippy lint change as proof that all arithmetic is safe. Review the actual critical paths.

## 78. Change ownership and parallel integration rules

To prevent agents from overwriting each other's work, define ownership by subsystem and file set.

| Area | Primary editor | Independent checker |
|---|---|---|
| Workspace/dependencies | Integrator | Build auditor |
| Network identity | Network implementer | Consensus/API auditor |
| P2P | Network implementer | Security auditor |
| DAG/DAA | Consensus implementer | Independent consensus reviewer |
| Script/ML-DSA | PQ implementer | PQ reviewer |
| UTXO/mempool/mass | Consensus implementer | Funds/security reviewer |
| Storage/IBD | Sync implementer | Data integrity reviewer |
| Wallet/RPC | Wallet implementer | PQ + API reviewer |
| Mining/bridge | Mining implementer | Hardware/E2E reviewer |
| Services | Service adapter owner | Integration reviewer |

Rules:
- A primary editor owns the active patch for a file set.
- Other agents submit findings/patch suggestions, not simultaneous writes.
- Integrator rebases/merges completed subsystem commits.
- If two areas need the same file, agree an interface/change boundary first.
- No agent approves its own critical consensus/PQ change as the only reviewer.
- No automatic reviewer assignment.

## 79. Definition of migration completion versus release completion

These are distinct:

### Migration complete
- upstream technical base synchronized;
- Qaspa-specific features preserved/adapted;
- all relevant changes classified;
- tests and differential checks pass;
- no unexplained consensus divergence;
- implementation PR merged under branch protection;
- post-merge checks pass.

### Mainnet release ready
In addition to migration complete:
- genesis/network identity frozen;
- economics/emission/reward reviewed;
- PQ spending path independently audited;
- coinbase payout can be safely spent;
- hashpower/51% risk addressed;
- ASIC/pool qualification complete;
- release builds reproducible;
- upgrade and incident procedures ready;
- independent security review findings closed;
- owner explicitly approves launch.

A green sync PR is not a mainnet launch approval.

## 80. Итоговый практический принцип

Полная миграция должна быть воспроизводимой и проверяемой. Любой инженер должен иметь возможность по документу понять:
- какой исходный код используется;
- почему переносится конкретное upstream изменение;
- какие Qaspa изменения затрагиваются;
- какие контракты должны остаться неизменными;
- какой тест доказывает сохранение поведения;
- как восстановиться при ошибке;
- почему следующий этап безопасно начинать.

План не требует переносить каждый upstream feature в MVP. Он требует учесть каждый upstream change, сохранить каждое необходимое Qaspa изменение и иметь доказательства корректности выбранного решения.


## 81. Реальная CI-карта текущего Qaspa baseline

Этот раздел основан на чтении workflow files в Qaspa master `d32b0316`. Workflow может измениться независимо от этого документа; перед каждым integration milestone перечитывать актуальные YAML и run logs.

### 81.1. Основной Rust CI

Workflow: `.github/workflows/ci.yaml`.

Сейчас:
- запускается на push и pull_request;
- исключает из path filters `services/**` и только `docs/monorepo.md`;
- поэтому изменение `docs/plans/RUSTY_KASPA_FULL_SYNC_PLAN.md` не исключается этим filter и может запускать широкий Rust CI;
- включает cargo check workspace/tests/benches;
- собирает workspace с `devnet-prealloc`;
- запускает `cargo nextest run --workspace`;
- запускает doc tests;
- запускает отдельные no-asm tests для kaspa-hashes;
- генерирует cargo docs;
- запускает clippy и fmt;
- имеет no_std/WASM checks и связанные jobs.

Команды, фактически указанные в workflow:
```bash
cargo check --tests --workspace --benches
cargo build --features devnet-prealloc --workspace --all --tests --benches
cargo nextest run --workspace
cargo test --doc --workspace
cargo nextest run -p kaspa-hashes --features=no-asm --benches
cargo test --doc -p kaspa-hashes --features=no-asm
cargo doc --no-deps --workspace
cargo fmt --all -- --check
cargo clippy --workspace --tests --benches --examples -- -D warnings
```

Для migration implementation это базовый широкий CI, но он не заменяет отдельные multi-node, monetary, ASIC или PQ security scenarios.

### 81.2. ML-DSA workflow

Workflow: `.github/workflows/mldsa-tests.yml`.

Триггеры:
- изменения `crypto/mldsa/**`;
- `crypto/txscript/**`;
- `crypto/addresses/**`;
- `testing/integration/**`;
- `tests/**`;
- test Docker files;
- сам workflow;
- schedule/manual dispatch.

Текущие explicit commands:
```bash
cargo test -p kaspa-mldsa --release
cargo test -p kaspa-wallet-keys --release
cargo test -p kaspa-txscript --release --test integration_mldsa -- --ignored --nocapture
cargo test -p kaspa-testing-integration airgap_mldsa -- --nocapture
cargo fuzz run wallet_mldsa_delegation --fuzz-dir wallet/core/fuzz -- -max_total_time=600
cargo fuzz run wallet_mldsa_master_state --fuzz-dir wallet/core/fuzz -- -max_total_time=300
```

Fuzz jobs запускаются только schedule или workflow_dispatch. При обычном PR они могут быть skipped — это не PASS fuzz evidence.

**Важное обнаруженное ограничение:** job с названием `ML-DSA E2E Tests (Docker)` в текущем YAML строит Docker test image с cache-only output, но в просмотренном workflow нет запуска контейнера или команды, исполняющей внутри него полноценный monetary E2E. Поэтому один только успешный результат этого job нельзя считать доказательством Docker E2E. Настоящие E2E команды/runner должны быть найдены и проверены отдельно либо добавлены в рамках implementation PR, если такого runner нет.

Также `integration_mldsa` помечен как ignored и запускается явным `--ignored`; случайный запуск стандартного `cargo test` может его пропустить. В migration checklist нужно проверять, что именно этот ignored suite действительно исполнился.

### 81.3. Services workflows

Текущие workflow:
- `.github/workflows/services-api.yml`;
- `.github/workflows/services-explorer.yml`;
- `.github/workflows/services-faucet.yml`;
- `.github/workflows/services-pool.yml`;
- `.github/workflows/services-python.yml`.

Например, explorer workflow выполняет `npm ci`, `npm test`, `npm run typecheck`, `npm run build` в `services/explorer`.

Pool workflow сейчас помечен как manual development checks и запускается через workflow_dispatch; он выполняет WASM SDK build, DB generation, service build и unit subset. Он не является автоматическим PR gate, пока workflow не вызывается/не настроен отдельно.

**Следствие:** если core sync меняет RPC/WASM contracts, сервисы могут не провериться автоматически, если файлы `services/**` не менялись. В implementation PR необходимо явно запускать соответствующие service workflows или добавить небольшие contract tests в core CI. Не считать отсутствие service check доказательством совместимости.

### 81.4. CI coverage gap register

| Gap | Почему важно | План закрытия |
|---|---|---|
| Docker E2E job только build image | image build не проверяет runtime payment flow | добавить фактический container test execution или отдельный multi-node E2E job |
| Ignored ML-DSA integration suite | обычный cargo test может пропустить критический тест | проверять explicit job/command и test count |
| Fuzz только nightly/manual | PR не доказывает fuzz coverage | запускать targeted fuzz smoke при критических parser/crypto changes; длительный fuzz отдельно |
| Services path filters | core RPC changes могут не запускать service workflows | явный dispatch/contract test для затронутых consumers |
| Pool workflow manual-only | pool build/test может не запуститься на core PR | запускать при изменении bridge/RPC/WASM contract |
| Docs-only PR запускает Rust CI | дорогой CI не проверяет полноту текста напрямую | не считать Rust CI markdown review; сохранить как repo check, а структуру документа проверять отдельно |

Не требуется переписывать CI в рамках документационного PR. Эти gaps нужно учесть в implementation scope и закрыть минимально необходимыми workflow/test changes.

## 82. План проверки самого migration plan как документа

Поскольку текущий PR содержит только Markdown, его качество проверяется отдельно от Rust runtime CI.

Перед переводом PR из Draft:
- [ ] Markdown structure and heading numbering are valid.
- [ ] Fenced code blocks are balanced.
- [ ] Tables render correctly.
- [ ] All commands are marked as verified commands or templates.
- [ ] Every source-grounded claim has a path/commit reference.
- [ ] Historical SHAs are labelled as snapshots.
- [ ] No claim says implementation has passed before it exists.
- [ ] CI limitations are documented.
- [ ] PR diff contains only the intended plan.
- [ ] Independent reviewer confirms scope is complete and not over-engineered.

Если в репозитории есть markdown linter/docs checker, использовать его. Если нет, не добавлять отдельный framework только ради одного файла. Достаточно существующего markdown tooling или простых structural checks.

## 83. Финальный review CI и migration evidence

Перед merge implementation PR составить один concise evidence index:

| Claim | Required evidence |
|---|---|
| Upstream synchronized | commit/file inventory + merge ancestry |
| Qaspa changes preserved | Qaspa-side mapping + regression tests |
| Network identity independent | genesis/prefix/NetworkId tests |
| Consensus correct | differential vectors + multi-node state equality |
| PQ enforced | ML-DSA integration + negative downgrade tests |
| Stealth behavior preserved | wallet scanning/spending tests and limitations |
| Mass/fees correct | golden vectors + real signed transaction tests |
| IBD/storage correct | fresh sync + interrupted resume + restart |
| Mining works | ASIC/share/block/reward evidence |
| Reward spend works | mature coinbase -> PQ spend -> peer confirmation |
| Services compatible | API/explorer/indexer/socket/pool workflow evidence |
| Security fixes included | mapping from upstream fix to test/evidence |
| No regression | baseline vs integration results |
| Review complete | independent APPROVED and resolved findings |

Каждая строка должна иметь ссылку на commit/check/log/artifact. Нельзя ссылаться на один общий зелёный workflow как доказательство всех свойств.

## 84. Результат дополнительного CI-focused review

Дополнительная проверка текущих workflow выявила и документировала:
- основной CI фактически запускает широкий Rust workspace suite на этом documentation path;
- ML-DSA workflow содержит explicit ignored integration test command;
- ML-DSA fuzz targets не являются обычным PR gate;
- Docker-labelled ML-DSA job на текущем YAML строит image, но не исполняет контейнерный E2E;
- service workflows имеют отдельные path filters, а pool workflow manual-only;
- поэтому будущая implementation campaign должна явно закрыть эти gaps, не считая пропущенные workflow PASS.

Это конкретное улучшение плана: он теперь описывает не только желаемые тесты, но и реальные ограничения существующей CI-системы.


## 85. Десять проверок CI-focused дополнения

1. **Workflow source accuracy:** все описанные commands сверены с текущими YAML на Qaspa master; при смене workflow перечитать их.
2. **Trigger semantics:** различены push, pull_request, paths filters, schedule и workflow_dispatch.
3. **Core coverage:** зафиксированы реальные cargo check/build/nextest/doc/clippy/fmt targets, без утверждения, что они покрывают multi-node money flow.
4. **Ignored tests:** отдельно отмечено явное `--ignored`, чтобы критический ML-DSA integration test не считался запущенным по умолчанию.
5. **Docker job semantics:** название E2E не принято за доказательство; проверено, что YAML выполняет build/cache шаги, но не показывает запуск контейнерного сценария.
6. **Fuzz scheduling:** nightly/manual fuzz не засчитывается как PR PASS.
7. **Services coverage:** учтены отдельные service path filters и отсутствие гарантированного запуска service workflows при изменениях только core/RPC.
8. **Pool workflow:** manual-only workflow не считается автоматическим gate.
9. **Documentation scope:** не предлагается перестраивать весь CI в documentation PR; gaps закрываются только там, где implementation реально затрагивает contract.
10. **Evidence mapping:** каждый claim должен ссылаться на свой workflow/test/log, а не на один общий зелёный status.

### Результат

Добавлена CI-карта, точные текущие команды, реальные trigger semantics и gap register. Это предотвращает ложное утверждение, что существующие workflows уже проверяют все требуемые миграционные E2E.


# Часть V. Обязательная интеграция аудита MVP #16 и уточнение точного MVP-пути

## 86. Новый authoritative input: Qaspa MVP security/launch audit

В ходе финального cross-check обнаружен открытый PR #16:
- [PR #16 — Qaspa MVP, post-quantum security and launch audit](https://github.com/qaspa-org/qaspa/pull/16)
- Source branch HEAD: `59f4851e066d933de2f131a1276c40648914c95a`
- Audit document: `docs/audits/2026-12-04-mvp-security-and-launch-audit.md`
- Document size: 671 lines at that audit revision.
- PR #16 is documentation-only and is not yet merged at the time of this plan review.

Этот аудит содержит более точный source-level анализ wallet, mining, stealth, genesis, network identity, ignored local repos, test gaps и upstream divergence. Он должен считаться **обязательным входным техническим evidence** для будущей sync implementation.

Не копировать его выводы как вечные факты: baseline PR #16 использует старый core SHA `e671e737` до восстановления сервисов PR #17. Перед реализацией перепроверить каждый claim на текущем master `d32b0316` и обновить ссылки. Но не игнорировать его findings только потому, что audit PR ещё не merged.

### 86.1. Согласование PR #16 и PR #18

- PR #16 остаётся whole-system MVP/security audit.
- PR #18 остаётся upstream synchronization migration plan.
- Не объединять оба документа в один гигантский audit/implementation PR.
- В PR #18 сохранять ссылки на #16 и переносить только те findings, которые меняют sync order, migration safety или MVP acceptance.
- Если PR #16 получает исправления, сверить их перед finalizing #18.
- PR #17 уже merged и восстановил services; его источники и provenance должны оставаться частью baseline.

## 87. Исправление понимания upstream/Qaspa commit delta

Предыдущий документ указывал 172 upstream commits after common ancestor. Дополнительная проверка compare endpoints подтвердила:
- upstream compare: 172 commits, 300 files returned (API response cap);
- Qaspa compare: 197 commits, 300 files returned (API response cap);
- Qaspa compare includes its own fork commits and merge ancestry; 197 is **not** 197 unique Qaspa feature commits and not a count of files needing manual port;
- compare API returns a capped file list; the full diff must be generated locally.
- Qaspa HEAD now also includes the PR #17 service restoration checkpoint and provenance-preserving history bundles.

**Implementation rule:** do not derive "Qaspa-side commit count" by subtracting 172 from 197. The two compare histories contain merge commits and different ancestry. Use local Git graph and per-commit parent analysis to compute:
1. upstream commits reachable from upstream HEAD but not Qaspa;
2. Qaspa commits reachable from Qaspa HEAD but not upstream;
3. common commits;
4. merge commits and their parents;
5. file-level changes and semantic overlaps.

Record separate counts for unique commits, merge commits, changed paths and logical changesets. An earlier rough 36-path overlap estimate was incomplete. The later recursive Git tree comparison in section 115 is authoritative for the exact refs and finds 141 same-path changes.

## 88. Exact MVP product boundary derived from audit

For the first mainnet candidate, the plan must not silently grow into a complete privacy coin, public pool, Flutter wallet and analytics explorer.

### Required first-launch product
1. Independent Qaspa network identity and genesis.
2. One consensus-enforced PQ spend format.
3. One usable native CLI wallet path for create/restore/receive/balance/send/fee/backup.
4. PQ-safe mining reward output and spendable coinbase maturity flow.
5. Existing Stratum Bridge qualified against Qaspa, preferably solo mining first.
6. Minimal read-only explorer/status surface, only if launch needs it; do not claim it exists until verified.
7. Reproducible release binaries and public genesis/network manifest.
8. Private multi-node monetary E2E with actual blocks and spends.
9. Operational security and explicit initial hashpower risk acceptance.

### Explicitly defer unless owner changes scope
- Flutter UI and its unfinished native/WASM bridge sites.
- Full pooled share accounting/payouts unless local pool source is recovered and qualified.
- Stealth outputs/spending in first PQ-protected mainnet, unless a PQ-safe construction is independently reviewed.
- Sender anonymity and confidential amounts.
- ML-DSA master delegation/rotation if not necessary for the simple spend path.
- Rich explorer analytics, stealth indexing and address tracing.
- Token/NFT/covenant product features.
- New PoW algorithm or merge-mining implementation unless kHeavyHash risk is rejected.

This is a product boundary, not a reason to discard the code. Deferred Qaspa changes remain preserved in source history and are not silently deleted.

## 89. P0-01 — Independent Qaspa network identity: exact work breakdown

### Current evidence from audit
The audit at old baseline found:
- `MAINNET_PARAMS.net = NetworkId::new(NetworkType::Mainnet)`;
- `MAINNET_PARAMS.genesis = GENESIS`;
- inherited Kaspa mainnet DNS seeds;
- `NetworkType` has Mainnet/Testnet/Devnet/Simnet only;
- conversion maps Mainnet to inherited Kaspa address prefix;
- default RPC/P2P ports are inherited.
The expanded sync plan independently re-read `params.rs`, `genesis.rs` and `network.rs` at Qaspa master `d32b0316` and confirmed the same structural concern.

### Required implementation tasks
**NI-01 inventory**
- Search all uses of `NetworkType`, `NetworkId`, `Prefix`, `NetworkId::new`, `with_suffix`, `TryFrom<Prefix>`, `FromStr`, `iter()`, port defaults and network display.
- Search Rust, generated protobuf, Borsh/Serde, WASM/TypeScript, CLI, wallet, bridge, testnet, services, explorer and deployment configs.
- Build a consumer matrix with exact paths and owner.

**NI-02 representation decision**
Compare explicit Qaspa NetworkType variant against a separate chain ID/NetworkId representation. Evaluate Borsh enum discriminants, protobuf values, WASM bindings, address prefixes, persisted wallet metadata, RPC compatibility and external SDK support.
Do not implement until a chosen representation has a complete migration map.

**NI-03 canonical constants**
Define one canonical Qaspa identity module/config containing:
- network type/ID/magic;
- address prefix and checksum rules;
- P2P/RPC/JSON-RPC ports;
- DNS seeds;
- data directory namespace;
- genesis hash;
- supported protocol versions;
- default node endpoints.

Avoid duplicate hard-coded values in bridge, wallet and services. Consumers should derive from the canonical config or receive explicit config.

**NI-04 migrate consumers**
Update:
- consensus parameter mapping;
- address parser/encoder;
- CLI network selector and defaults;
- RPC/wRPC/gRPC network reporting;
- WASM enums and TypeScript exports;
- wallet metadata and restore validation;
- bridge node/payout validation;
- testnet tooling;
- restored services and explorer config;
- release manifest.

**NI-05 negative tests**
- Qaspa address accepted by Qaspa parser.
- Kaspa address rejected by Qaspa-specific parser, unless explicitly supported as a non-spend display format.
- Qaspa address rejected by Kaspa parser.
- Wrong genesis peer rejected.
- Wrong network ID peer rejected.
- Wallet restore with mismatched network rejected.
- Bridge cannot submit payout to wrong network.
- CLI with omitted network uses an explicit Qaspa default only in Qaspa build; generic upstream binaries retain safe explicit network behavior.

**NI-06 acceptance**
Every component reports the same Qaspa identity. No silent Kaspa fallback. Network serialization round-trips and enum discriminants are stable.

## 90. P0-02 — Genesis and parameters: exact freeze workflow

### Parameter inventory
Generate a machine-readable table from the current `Params` struct and all network presets. For every field record old Qaspa, upstream, proposed Qaspa, consensus-sensitive flag, source and test.

Include:
- genesis;
- DNS seeds;
- NetworkId;
- target limits;
- timestamp tolerance;
- median-time window;
- difficulty window;
- min difficulty window;
- coinbase payload limits;
- max tx inputs/outputs;
- max signature script;
- max script public key;
- mass coefficients;
- max block mass;
- storage mass;
- deflationary phase score;
- base subsidy;
- blockrate;
- max block level;
- pruning proof parameter;
- all activation flags;
- coinbase maturity and any other reward/UTXO parameters in current source.

### Genesis decision dependencies
Do not generate final mainnet genesis before:
1. Network identity is frozen.
2. ML-DSA parameter set and spend format are frozen.
3. PQ coinbase payout format is validated.
4. Emission/subsidy and maturity rules are frozen.
5. DAA/blockrate and initial target rules are reviewed.
6. Genesis payload and initial UTXO design are approved.

### Deterministic genesis procedure
- Generate genesis with a version-pinned tool.
- Independently recompute transaction merkle root, UTXO commitment and block hash.
- Verify target/bits/nonce.
- Add exact vectors to tests.
- Verify all supported node builds report the same genesis.
- Verify CLI, wallet, RPC, bridge and services report the same hash and identity.
- Store manifest and tool/source SHAs.
- Do not change after public launch without a separate migration/launch decision.

## 91. P0-03 — PQ coinbase payout: resolve the 150-byte / 1,316-byte contradiction

### Source-grounded issue
The Qaspa ML-DSA-44 pay-to-public-key script is approximately 1,316 bytes in the existing mass test. Current `coinbase_payload_script_public_key_max_len` is 150 bytes in the inspected mainnet/testnet/devnet parameter presets. A direct ML-DSA public key script therefore cannot be assumed to fit the current miner script field.

The ignored Rust test `crypto/txscript/tests/mldsa_transactions_e2e.rs` statically appears to attempt mining directly to a PubKeyMLDSA address via `generate_blocks`. Its funding path reaches coinbase payload serialization, which enforces the 150-byte limit. The test may return early if `target/release/kaspad` is missing, and the propagation test can print a success-like message without asserting every peer sees the transaction. This is a static source finding pending runtime reproduction, not a reported executed failure.

### Design candidates to evaluate
1. **Direct expanded coinbase script:** simplest semantics but requires changes to coinbase size, payload, mass, wire limits, miner compatibility and DoS accounting. Likely undesirable without strong evidence.
2. **Compact script-hash/commitment payout:** coinbase contains short commitment; later spend reveals/validates a script containing ML-DSA public key. Must prove the commitment binds the exact ML-DSA parameter set and spend authority.
3. **Registered/anchored PQ authority:** a short output points to an authenticated registered master/descriptor. Must prove registration, rotation, revocation, recovery, replay/domain separation and deterministic consensus state. Existing ML-DSA master account is a delegation/metadata account; do not assume it already implements a spendable compact coinbase output.

### Mandatory design review
For each candidate document:
- byte format;
- hash/commitment domain;
- script version/opcode;
- spend authorization;
- parameter set binding;
- key rotation/revocation;
- lost-key recovery;
- coinbase maturity;
- UTXO storage;
- transaction mass and fees;
- validation CPU;
- P2P size;
- miner template/Stratum compatibility;
- old/new wallet backup compatibility;
- consensus activation implications.

### Implementation sequence
1. Write the smallest formal format specification.
2. Implement independent encode/decode tests.
3. Implement script verification and invalid cases.
4. Add consensus validation vectors.
5. Add wallet key derivation and signing.
6. Add coinbase construction.
7. Add actual node mining test.
8. Verify UTXO discovery after maturity.
9. Spend with ML-DSA.
10. Relay to two independent nodes and confirm.
11. Restart node/wallet and repeat spend.
12. Only then freeze genesis payout format.

**Gate:** actual Qaspa coinbase reward is received and spent through the CLI PQ path. A synthetic faucet or manually inserted UTXO does not satisfy this gate.

## 92. P0-04 — CLI PQ wallet: exact integration tasks

### Existing CLI reuse
Reuse inherited `kaspa_cli`, `wallet/native` and `wallet/core`. Do not create a new wallet UI or rewrite wallet lifecycle.

### Current audit findings
- Standard wallet wizard creates BIP32 mnemonic/account.
- Import help documents BIP32 mnemonic import.
- `account create` defaults to BIP32.
- ML-DSA master account is an anchor/delegation account, not demonstrated as a normal spendable ML-DSA account.
- Generic signer derives 32-byte secp256k1 keys and calls Schnorr `sign_with_multiple_v2`.
- Existing wallet mass estimator uses a fixed Schnorr-sized `SIGNATURE_SIZE = 1 + 64 + 1`.
- Dust and standard input size logic assumes a conventional ~148-byte P2PK input.
- Therefore a PQ signer alone will not make CLI send work; fee/mass/coin selection can still under-estimate and produce rejected transactions.

### Required code-path mapping
Trace exact current call graph:
- CLI command parser -> wallet command handler;
- wallet/account selection;
- account variant;
- address receive derivation;
- UTXO scanner and binding;
- transaction generator;
- input script classification;
- sighash/domain separation;
- signer dispatch;
- signature script encoding;
- mass estimation;
- fee/dust/change calculation;
- RPC broadcast;
- mempool validation;
- confirmation;
- backup/restore.

### Required implementation tasks
**WAL-01** Explicit PQ account type for the chosen ML-DSA parameter set; do not overload master/delegation account semantics.
**WAL-02** PQ key derivation, encrypted storage, backup/export/import and restore.
**WAL-03** Qaspa prefix/network-bound receive address.
**WAL-04** UTXO discovery for the exact PQ output format.
**WAL-05** Input script-aware signer dispatch: PQ output -> ML-DSA only; legacy output -> legacy only where policy allows; unknown output -> fail closed.
**WAL-06** Actual signed-size estimator, including pushdata framing, hash type and selected parameter set.
**WAL-07** PQ-aware compute/storage mass, fee, dust and change selection.
**WAL-08** Multi-input and change-output construction.
**WAL-09** CLI commands/help for create, restore, address, balance, receive, send, estimate, backup and recovery.
**WAL-10** Explicit warning/rejection if selected account is BIP32 while user expects PQ protection.
**WAL-11** Ensure no CLI command silently chooses legacy signer for a PQ UTXO.
**WAL-12** Clean-profile restore and second spend.

### Acceptance
- Create new PQ wallet.
- Back up.
- Receive actual mature PQ coinbase.
- Query balance and UTXO.
- Estimate fee before signing.
- Sign ML-DSA.
- Actual mass is within estimator bounds and fee accepted.
- Broadcast/confirm.
- Restore to clean profile.
- Derive same address and spend remaining output.
- Attempt legacy signer and verify hard rejection.

## 93. P0-05 — Disable unsafe stealth paths for first PQ mainnet

### Why
Current stealth account/output discovery uses secp256k1 ECDH and stealth spend signer uses Schnorr. This is not compatible with a promise that every spendable mainnet UTXO is PQ-protected.

### Minimal MVP decision
- Keep source/history/tests.
- Disable stealth address generation and stealth send/spend for mainnet PQ mode.
- Ensure consensus cannot accept stealth/Schnorr output as a way around the PQ policy if all spendable funds must be PQ protected.
- Make CLI report explicit unsupported status instead of silently falling back.
- Keep dev/test experiments isolated and clearly labelled.

### Re-enable conditions
A separately specified PQ-safe stealth protocol must have:
- formal threat model;
- PQ-safe recipient discovery/key agreement;
- ML-DSA spend authorization;
- domain separation and replay protection;
- size/mass/scan performance benchmarks;
- wallet backup/restore;
- independent cryptographic review;
- consensus tests and multi-node E2E.

Do not implement this in the upstream sync MVP.

## 94. P0-06 — Replace false-positive E2E with actual monetary assertions

### Existing test gap
The audit reports `tests/network_e2e.sh` is a process/RPC smoke test:
- does not mine and verify a real payment;
- block propagation sections are TODO;
- final PASS checks process alive and log grep;
- no strict UTXO/balance/txid assertion.

The ignored Rust ML-DSA E2E:
- may return successfully if release kaspad binary is absent;
- direct coinbase-to-MLDSA path conflicts with 150-byte miner script limit;
- propagation can pass without every peer receiving transaction;
- uses custom helper wallet rather than actual CLI create/restore/send path.

### Required replacement tests
Separate tests by property:
1. **Node smoke:** process and RPC available; label smoke only.
2. **Consensus E2E:** actual block mined/accepted and same hash/state on peers.
3. **PQ funding E2E:** actual coinbase payout to the chosen PQ output.
4. **PQ spend E2E:** mature UTXO -> CLI ML-DSA spend -> mempool -> block -> recipient UTXO.
5. **Peer propagation:** assert exact txid and state on every required peer; timeout fails.
6. **Wallet recovery:** restore backup to clean profile and spend again.
7. **Negative security E2E:** Schnorr fallback, invalid key/level, malformed signature, wrong network, double spend and fee underestimation all fail.
8. **Restart E2E:** kill/restart one node after persistence and prove state equality.

### Test implementation rules
- Missing node binary is a hard failure for an E2E job, never a successful early return.
- Do not mark critical E2E `#[ignore]` unless a dedicated CI workflow explicitly runs it.
- If `#[ignore]` is needed for local runtime, CI command must use `--ignored` and assert nonzero test count.
- No print-only assertions.
- No “still in mempool” fallback that converts failed peer propagation into pass.
- Verify accepted block hash, txid, outpoint, value, script version and final wallet balance.
- Test must use the actual release candidate binaries and actual CLI wallet path.

## 95. P0-07 — ML-DSA test and fuzz qualification

The previous audit records a historical ML-DSA workflow failure in `wallet_mldsa_master_state` on 2026-06-10; logs were no longer retrievable (410). Treat this as an unresolved historical finding until reproduced or explained.

Required:
1. Run `cargo test -p kaspa-mldsa --release`.
2. Run `cargo test -p kaspa-wallet-keys --release`.
3. Run explicit ignored txscript ML-DSA integration test and assert test count.
4. Run airgap/delegation integration test if that feature remains in MVP.
5. Run wallet fuzz targets `wallet_mldsa_delegation` and `wallet_mldsa_master_state`.
6. Reproduce prior fuzz failure if corpus/input exists.
7. Minimize crash input and add regression fixture.
8. Verify ML-DSA known-answer vectors for selected parameter set.
9. Fuzz malformed public keys, signatures, lengths, scripts and serialization.
10. Run cross-platform deterministic verification vectors.

If master/delegation is deferred from MVP, its code remains preserved but its feature-specific release gate can be deferred; basic PQ key/sign/verify and spend path remain mandatory.

## 96. P0-08 — kHeavyHash security decision and launch boundary

The existing audit establishes a real trade-off:
- retaining kHeavyHash is the direct path to compatibility with existing Kaspa ASIC/Stratum;
- a new chain with low initial hashrate may be vulnerable to external hashpower concentration/51% attack;
- fair launch, reward ramp, IP caps and multiple VPS do not solve this;
- merge-mining is not a mitigation until protocol, pools and independent hashrate are actually integrated.

Required before mainnet:
1. Measure private testnet honest hashrate and distribution.
2. Estimate rental/redirected hashpower available for the same algorithm.
3. Estimate attack cost over relevant windows and compare to expected economic value at risk.
4. Document confirmation policy and exposure limits.
5. Determine whether at least one independent mining operator/pool is committed.
6. Decide whether solo ASIC bridge is enough for first launch.
7. If risk is unacceptable, delay mainnet or select a separately designed PoW/merge-mining strategy; do not pretend code hardening solves hashpower risk.

This is an explicit owner go/no-go decision, not a code merge detail.

## 97. P1 — Recover ignored local pool/explorer work before recreating it

PR #16 confirms root `.gitignore` excludes `repos/` and lists intended local repos:
- `repos/qaspa-explorer-ng`;
- `repos/qaspa-db-filler`;
- `repos/qaspa-socket-server`;
- `repos/qaspa-rest-api`;
- `repos/qaspa-pool`.

Makefile/Compose references the pool source for Dockerfile, SQL init, app and E2E commands. Therefore earlier statement that no pool implementation exists publicly must be distinguished from whether local source exists. The repo tree cannot inspect ignored local data.

### Recovery runbook
1. Inspect original development project directory and ignored `repos/`.
2. Inventory each directory, Git remote, branch, commit, dirty status, untracked files, stash and worktrees.
3. Copy/backup each repository before changing it.
4. Create verified Git bundles for each recovered repo.
5. Check license and provenance before moving sources into tracked monorepo.
6. Compare with PR #17 restored services; avoid duplicate copies.
7. Run each project's existing tests and E2E as found.
8. Only after recovery audit decide whether to reuse, port or defer.
9. Never recreate a repo over an existing local directory or discard untracked changes.

If the original development workstation is inaccessible to the agent, continue all independent core/upstream work and prepare a precise recovery request; do not declare that local source never existed.

### Pool-specific qualification
If pool is included:
- share difficulty vs network target;
- share accounting and duplicate/stale handling;
- worker identity;
- vardiff;
- crash/restart idempotency;
- durable accounting;
- payout batching and thresholds;
- fees and reward reconciliation;
- SQL migrations;
- Redis/Postgres secret handling;
- admin/auth/rate limits;
- metrics cardinality;
- miner compatibility;
- actual Qaspa coinbase and PQ withdrawal.

If not recovered/qualified, first MVP is solo bridge only; do not promise pooled proportional payouts.

### Explorer-specific qualification
If explorer is included:
- start minimal read-only blocks/transactions/network status;
- no stealth scan key or stealth recipient history;
- review GPL-3.0 obligations of any reused DB filler source;
- avoid large indexer if RPC suffices for first release;
- test reorg/resync and chain identity;
- don't claim existing implementation until exact source and deployment are verified.

## 98. P1 — Operational security from devnet to mainnet

The audit identifies testnet-only configurations that must not enter production:
- Compose transaction generator has a hard-coded private key;
- controller mounts Docker socket and runs privileged/root-like;
- devnet flags `--devnet`, `--enable-unsynced-mining`, `--nodnsseed` can mask mainnet bootstrap behavior;
- pool config includes default development password `pool_secret`.

Required:
1. Search repository, restored services and deployment manifests for private keys, mnemonics, passwords, API tokens and default credentials.
2. Classify each occurrence: public test fixture, ephemeral test secret, or real secret.
3. Remove hard-coded test private key; generate ephemeral disposable test keys at runtime.
4. Ensure no test key is reused outside isolated testnet.
5. Keep Docker socket controller local-only; do not deploy to public seed nodes.
6. Bind RPC/admin endpoints to private network or authenticated proxy.
7. Separate public P2P from private RPC/metrics/admin.
8. Remove default passwords and require generated secrets for pool if included.
9. Ensure metrics labels bounded and sensitive data redacted.
10. Validate production configs do not contain devnet/unsynced mining/nodnsseed flags.
11. Run secret scanning on complete release tree and container images.
12. Record firewall/port policy and operational owner.

## 99. P1 — Stratum Bridge and test miner separation

Retain the upstream-derived Stratum Bridge as the candidate ASIC adapter. Do not treat `testnet/miner_agent/src/stratum.rs` as a production miner.

Audit findings to preserve:
- test miner difficulty-to-target helper contains an explicit comment that its formula is not production standard;
- configured THREADS is not used in that Stratum mining loop;
- line-oriented JSON-RPC client does not prove full Stratum compatibility;
- bridge is a separate component and is documented beta;
- bridge support for ASIC dialects is upstream capability, not a Qaspa hardware qualification.

Required implementation:
1. Pin a bridge commit and record upstream security delta.
2. Port relevant arithmetic/Stratum buffer/metrics fixes.
3. Add Qaspa network ID and address prefix support.
4. Verify exact block template and target semantics.
5. Test subscribe/authorize/notify/submit, extranonce, reconnect, stale jobs, duplicate shares and invalid shares.
6. Connect at least one real ASIC or production miner client.
7. Mine actual Qaspa block and verify accepted hash.
8. Validate coinbase PQ payout and subsequent spend.
9. Keep pool accounting separate.
10. Remove test miner endpoint from any production-facing docs/config.

## 100. Upstream critical changeset register: first concrete review batch

The following upstream commits were identified from the actual compare history and selected patch inspection. This is the first mandatory review batch, not a substitute for the complete 172-commit inventory.

| Upstream SHA | Change | Initial action | Qaspa impact to inspect |
|---|---|---|---|
| `2a47b2496b93160e91a064ad0cb1a9f40c8b12f2` | Arithmetic safety policy and lint | ADAPT | Consensus, bridge, target/mass arithmetic, checked conversions |
| `eb0a856d4e1ef9d884c5997bc43408091f5a5632` | Explicit coinbase rejection from mempool | PORT/ADAPT | Verify no equivalent guard; preserve Qaspa coinbase/reward semantics |
| `f2f87ff69af66403c35d56ad1492bb99bb6db3e2` | Split headers into 20 MiB IBD chunks | REVIEW/ADAPT | Qaspa PQ block/message bounds and protocol negotiation |
| `bb738ee0d789344234666e4497864a2086f0f4a2` | Mempool spent-outpoint index cleanup | REVIEW/PORT | Confirm stale bookkeeping and spend/reorg behavior |
| `7de0d4ac4013b2081f3c3c924109a8f2e7824432` | Bridge dashboard under load and bounded metrics cardinality | PORT/ADAPT | Preserve Qaspa dashboard/payout config |
| `3cef6adaf2c79cfa34704070a49fe10d712b5729` | Bound Stratum input buffer against remote memory exhaustion | P0 PORT/ADAPT | Qaspa bridge exact code and input framing |
| `f94053a097981276318663949be83fe9d32933de` | P2P version bump and Toccata IBD guard | REVIEW | Separate generic P2P safety from Toccata activation |
| `4e8f3135828d9c77146469424ba5a0801ea626e3` | Unknown script version handling | REVIEW/P0 | Critical script consensus semantics; preserve PQ version rules |
| `44ffdd25b86950b44540ffd5fef0d825dbf08586` | Consensus DB metadata version bump | REVIEW/ADAPT | DB migration and rollback/version guard |
| `2ea8e9d171ef614c20568c8730993656d24818f2` | Low-I/O RocksDB preset | SKIP-MVP unless benchmark | Memory budget and storage workload |

### 100.1. Arithmetic safety changeset details

The selected patch includes:
- enabling `clippy::arithmetic_side_effects` warning at workspace level;
- replacing unchecked subtraction in bridge extranonce sizing with `checked_sub`;
- converting CLI/peer limits to checked i32 conversions and checked subtraction for file descriptor budget;
- safer timestamp delta handling;
- checked division in difficulty-to-target alternatives;
- explicit local allowances only with documented range invariants.

Qaspa should port the actual correctness fixes and arithmetic review, not blindly copy all lint suppressions. Every allowance needs a local proof/range test. Audit money, subsidy, fee, mass, target, DAA, time, lengths, counters and resource-budget arithmetic.

### 100.2. Coinbase mempool change

Upstream commit adds explicit rejection for coinbase transactions entering mempool. Qaspa must:
- inspect current mempool admission path;
- verify no equivalent check is already enforced at a lower layer;
- add a direct regression test;
- ensure coinbase remains valid only in block context;
- ensure Qaspa coinbase payout changes do not bypass this invariant.

### 100.3. Chunked IBD change

20 MiB chunking is a transport/flow change, not permission to increase total object limits. Verify:
- chunk sequence/order;
- total length;
- validation before persistence;
- retries/duplicates;
- interruption/resume;
- protocol negotiation;
- compatibility with Qaspa PQ-heavy transaction/block payloads.

### 100.4. Unknown script version change

Unknown script version semantics are consensus-critical. Do not assume “accept unknown version” is universally correct for Qaspa. Review the exact upstream behavior, historical activation and Qaspa script version allocation. Add tests for:
- known standard;
- known Qaspa PQ;
- reserved future version;
- malformed version;
- disabled feature;
- version mismatch across nodes.

Unknown-version behavior must not create a route for bypassing mandatory PQ validation.

### 100.5. Database version change

Upstream metadata version bump may be a no-op migration in upstream context, but Qaspa DB version may differ. Compare current schema version and all Qaspa-specific tables/indexes. Do not set the version number to upstream value without validating the actual migration path.

## 101. Exact owner decisions to prepare — do not ask abstractly

Before final protocol freeze, prepare concise decision briefs for:
1. ML-DSA-44 vs ML-DSA-65: measured size, verify throughput, category tradeoff, wallet support, genesis impact.
2. PQ output/coinbase: direct script vs compact commitment/anchor; security and resource analysis.
3. Network identity: explicit NetworkType vs separate chain ID; all serialization/API consumers.
4. kHeavyHash: quantitative hashrate/attack cost, solo bridge or pool, acceptable exposure.
5. Stealth: disable for PQ MVP (recommended) vs separate PQ-safe protocol project.
6. Pool: recovered local code and operator evidence vs solo-only launch.
7. Explorer: recovered local code/license vs minimal read-only RPC client.

Each brief must include:
- current source evidence;
- alternatives;
- exact files and consensus/API impact;
- tests/benchmarks;
- recommendation;
- residual risk;
- whether it blocks genesis, MVP E2E or only a deferred feature.

The owner should receive actionable choices, not be asked to invent the architecture without evidence.

## 102. Final MVP migration critical path

The true critical path is now:

1. Protect/recover all source history and ignored local work.
2. Complete the exact 172-upstream / 197-Qaspa compare inventory locally; classify ancestry correctly.
3. Port critical upstream security/correctness fixes in an isolated branch.
4. Decide and implement unique Qaspa NetworkType/NetworkId/prefix.
5. Freeze Qaspa genesis and network params only after PQ payout design.
6. Resolve compact PQ coinbase output and ML-DSA parameter set.
7. Implement actual PQ CLI account/signer/fee/mass/backup/restore path.
8. Disable Schnorr stealth spend for PQ MVP.
9. Qualify P2P, UTXO/mempool, IBD/storage and multi-node consensus.
10. Qualify Stratum Bridge with real ASIC/client and accepted Qaspa block.
11. Mine actual PQ reward, wait maturity, spend with CLI, confirm on multiple nodes, restore and spend again.
12. Run security/fuzz/benchmark and operational security checks.
13. Recovered services/pool/explorer are included only if their source and contracts are verified; otherwise defer honestly.
14. Independent consensus/PQ review, CI PASS, owner decisions and mainnet go/no-go.

This critical path supersedes any earlier impression that “upstream merge + build + basic PQ test” is enough.

## 103. Confidence statement

The plan can become precise enough to execute when the following artifacts exist:
- full local commit/file/parent inventory;
- completed upstream/Qaspa decision ledger;
- network identity decision brief and consumer graph;
- selected ML-DSA parameter and PQ output format;
- coinbase payout specification;
- wallet signer/mass call-graph map;
- executable no-skip monetary E2E;
- exact bridge/ASIC qualification;
- recovered local repo inventory or explicit defer decisions;
- test evidence and independent reviews.

Until those artifacts are produced, the plan is detailed and source-grounded but cannot honestly claim certainty about every code change. The implementation campaign must produce these artifacts as its first gates, not treat them as assumptions.



## 104. Полный commit inventory от общего предка до проверенных HEAD

### 104.1. Источники и метод

Использован GitHub Compare API с точными refs:
- base: `3be6630fea6eccc87c906b632f3cd1ec2152907a`;
- upstream head: `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`;
- Qaspa head: `d32b0316c63b20b87f9bd3341f498c777317cc72`.

Compare API вернул полный commit list для обоих диапазонов: **172 upstream commits и 197 Qaspa-side commits**. File list при этом ограничен 300 entries на compare response. Этот пробел уже закрыт tree-based file inventory в section 115 и manifest files в `docs/plans/sync-inventory/`; они рассчитаны по трём полным recursive Git trees с `truncated=false`.

Qaspa-side 197 commits — это достижимая история Qaspa от общего предка, включающая upstream merges, собственные Qaspa changes, historical sync merges и PR #17 service restoration. Это не 197 уникальных функций и не 197 файловых конфликтов. Аналогично 172 upstream commits включают merge ancestry. Не вычитать одно число из другого для получения Qaspa-side count.

Категории ниже — preliminary title triage по subject. Они помогают навигации, но commit может затрагивать несколько подсистем. Финальное решение PORT/ADAPT/KEEP-QASPA/REPLACE/SKIP/REVIEW требует чтения полного patch, parent commits, связанных PR и тестов.

### Upstream: kaspanet/rusty-kaspa

Всего commits: **172**. Категория — предварительная triage по subject; она не заменяет чтение patch.

| Категория | Количество |
|---|---:|
| DOCS_OTHER | 36 |
| MERGE | 28 |
| P2P_SYNC | 5 |
| TX_MEMPOOL | 7 |
| CONSENSUS | 75 |
| WALLET | 4 |
| DEPENDENCIES_CI | 9 |
| RPC_SDK | 5 |
| MINING | 2 |
| STORAGE | 1 |

#### DOCS_OTHER (36)

| SHA | Commit subject |
|---|---|
| `e2b77bb88a8eaa8eedefe677ed21994e3dea024d` | KIP 17 implementation (#797) |
| `889abddf7338bb00c7d795dfeb4ff41b06a1c7fd` | Adding testnet 12 (#802) |
| `0a90c69a7dabe4c485b48c367fe9f36b8ee20f83` | testnet12.md fixes (#804) |
| `0add22c457f68ca1f1783d36134f7468a466edd9` | Update testnet12.md (#805) |
| `10a4af3bea9e4befac63826195740a3891effd22` | KIP-16 (#775) |
| `ef56208673e432cd54f94a044fe454865265abe8` | chore(dnsseeder): add for tn-12 (#873) |
| `7eee1db43495cb4fc5e669a5723ee6659a2e5708` | Update TN12 doc (#874) |
| `e76968e3e1de2d2b115fba20cc8071a351119b0d` | Add Windows workaround for risc0-zkvm-platform linking errors (#879) |
| `2833bd65e334e035c84d7b3d2402f6c760635403` | Rename `OpCovOutCount` to `OpCovOutputCount` (#915) |
| `2cfb9be9c6f51c329ff571dc0e70c214b732592c` | Allow non-minimal i32 encoding (#938) |
| `592aef59d57d519e82f2ac4e4e964acfeb5204d4` | Implement OpCheckSigFromStack and OpCheckSigFromStackECDSA (#926) |
| `337df1c78c7e352e4c2ab06b8b2c05ba508de66c` | Covpp reset2 blake (#945) |
| `acdd9b9a91a1fa917c4c3b2edea1bfc7f830590d` | Propagate upstream control ID check (#957) |
| `fd6b386aa41e591c0d00e639e5f66ec00274fa24` | Kip21 impl (#943) |
| `e17d2a6e7a9aadc688f1a637ebe76108c1b9ba27` | Fix slo promotion (#968) |
| `477027df5de4d34498ada4016ef28a24452f04ba` | aDBptation (#956) |
| `366e8379e382c565689e44c2d8942ac89309fc39` | Allow non-minimal bool encoding in OpIf/OpNotIf (#974) |
| `85e3eb6f24792e8806486f0cc6acf6afee4469a7` | Update genesis for TN12 launch 3 (#975) |
| `1cad10c61bd3d4b055e0a9a6f8df9f83e5c9dd03` | supertypo seeder + minor const fix + version bump to 1.1.1-toc.1 (#977) |
| `42b734f16e2e09078175028ab33158a9f75e91cf` | DNS seeders: add a tn12 & rename a tn10 (#982) |
| `7b1e18cc6e7098d83927049781c91740b90e7754` | Add configurable user agent admission rules (#981) |
| `d7f9b1590ca68c95ebe9f7242b822ecdf867de7e` | dashboard session (#1015) |
| `a07d8b38d45f38a02a1f35f601e874358f6c7846` | fix  IPv4-looking worker labels display as unnamed-asic (#1014) |
| `78fc1c16d9ae99f7ae788c52a6f88ef7ebc0c03d` | fix/zero-share-worker-ui-retention (#1016) |
| `34b6c3fe93edc765cd40af01d4a6c30dc7c55cad` | SPM calculation Fix (#1033) |
| `72f814edb91419dee5bda0d503f85a3f95d0afa6` | Integrate finalized ZK hardening and KIP-21 shortcut (#1027) |
| `bac62c25d2ad7437257ae8107b4d63dac63a2499` | Sig refactor (#1035) |
| `04b0d135f8c8023676ea74dcf496c99d5d0bc2a5` | chore: 1.3.0 pre-release (#1037) |
| `ae51b8a5072ed42984b58d32032569be9d2f7d22` | Reenable TN10 (#1038) |
| `98a4ccd8d200853787f227bd4536ac540cf34957` | fix(windows/zk): remove syscall symbol def (#1064) |
| `a41a333b08848f41bf737b72592e463a6011b8ac` | Add append_r0_groth16_verifier_dynamic_image_id (#1067) |
| `2a47b2496b93160e91a064ad0cb1a9f40c8b12f2` | Arithmetic safety and more (#1138) |
| `01b532e8b553523216471682649693af92f0fd16` | Bump version to v2.1.0 (#1139) |
| `91888a4a25ddeb941124ceaa05d7357fe72fe3d5` | Fix workspace packaging for future crates.io releases (#1154) |
| `24854ef83998a6da29f4012fb6d2a8e225685702` | Include .asm files in published crates (#1153) |
| `338d13c13826531ccbf9b29df4c2bdaeef895900` | Add SECURITY.md (#1171) |

#### MERGE (28)

| SHA | Commit subject |
|---|---|
| `6cc329eafc528f332d4653cc0fc0c3a134f3febf` | Merge remote-tracking branch 'origin/master' into covpp |
| `4e2a1f7a47d9d5d99cec490fe8fbd72e9a5dabe8` | Merge remote-tracking branch 'origin/master' into covpp |
| `6de9b799fdbe9b8937789d24d886b87323bfa3b6` | Merge remote-tracking branch 'origin/master' into covpp |
| `399ebb57c7abf4957748343586b3987af14d4c64` | Merge remote-tracking branch 'origin/master' into covpp |
| `e7d8e58899819800443b08fa0f2502ac3e6ebc90` | Merge remote-tracking branch 'origin/master' into covpp |
| `a552e408fae4e4dedefb58538cf574c7478efd5d` | Merge remote-tracking branch 'origin/master' into covpp |
| `668d44a97d9c3e476186242f3d08162ea048c89a` | Merge branch 'master' into covpp |
| `c28f04248c0d50e59893590ea89ac05994516118` | Merge branch 'master' into covpp |
| `258d344e7a191e94bd526883472a0cae2c5f8143` | Merge branch 'master' into covpp |
| `14a62cca748012c29bfca3e82270de6c34bc5474` | Merge branch 'master' into covpp-reset1 |
| `f643baf49ce7e35c30f22e1f29c7f10774fb1c34` | Merge branch 'master' into covpp-reset1 |
| `caef861f039c78606fd2b1a5952d9ebd6717b5af` | Merge remote-tracking branch 'origin/master' into covpp-reset1 |
| `fe95b68b4458cf0edae4f0b4d115cc3ebf690d79` | Merge branch 'master' into covpp-reset1 |
| `f5f527668cbe507628a8986c8679ecfe1bcb2fd0` | Merge branch 'master' into covpp-reset1 |
| `c6aa186537f0177ce84e33d0ea2597d2113eb42b` | Merge branch 'master' into covpp-reset1 |
| `a666855272a56402a65731e91488d92d139b62c4` | Merge branch 'master' into tn12 |
| `84ef5d2797fbc0bf8ccb4e0652659d978e8bd6ae` | Merge branch 'master' into tn12 |
| `9a3af4e3f2ab941cf421dcf472f93da4ab03cef8` | Merge branch 'master' into tn12 |
| `3f0ab55228dc1011e2a9919969ae40e8a9df142c` | Merge branch 'master' into tn12 |
| `1748defcb82f5d7384f7ca77a3729bb922531550` | Merge branch 'tn12' into covpp-reset2 |
| `9b185f80cd2a5f6fbb3ca6c7ae5c3bb6385352ef` | Merge branch 'master' into tn12 |
| `cbb0fdb1a729922afdfa1b1729340d81efa3abe3` | Merge branch 'tn12' into covpp-reset2 |
| `8c8d0366df910367e40ea7095977d0a3e8e1fe56` | Merge branch 'master' into tn12 |
| `d3bf177869d6c01548e25908dd2a96c6d8eb0250` | Merge branch 'tn12' into covpp-reset2 |
| `b8146b472d9fc40dbc8d20a548427884e1972d1e` | Merge master into tn12 |
| `b97d1089993b6466148e412c8c0a96ce671f9758` | post-merge toccata-specific audit cleanup: arkworks 0.6 (#978) |
| `6dea2bd7cc011f8e20809c71e76aa54f719128e6` | Finalize Toccata cleanup before master merge (#1036) |
| `0ae28f939e61994a11eb8eb6dd775255e2924afb` | Merge remote-tracking branch 'origin/master' into toccata |

#### P2P_SYNC (5)

| SHA | Commit subject |
|---|---|
| `998ba4fb4b2227b8b1f41d9ac07938291d6566a2` | fix(wallet/core): network params (#803) |
| `ab4c51afde90dc6e0bce3f782d0a18af5da29434` | Raise the network minimum relay fee and refine mempool gas selection (#1004) |
| `1fe3697b4ebf5d5ceac33fbe3b73b8d3348b3325` | fix(connectionmanager): don't panic on wakeup send during shutdown (#989) (#1029) |
| `778b21e2700f458e24b93ece53346643763b5d12` | Bump version to v2.0.1 + RPC and sync improvements (#1053) |
| `f2f87ff69af66403c35d56ad1492bb99bb6db3e2` | Split headers to 20 MiB chunks during IBD (#1136) |

#### TX_MEMPOOL (7)

| SHA | Commit subject |
|---|---|
| `d3830f48a2cdae3202af83c2b906949f45a71e35` | Use v0 for most tx hashing tests (#816) |
| `7743351c592cb3b4db4a2d22a25599618f64b49a` | Remove tx version check from mempool (#847) |
| `285fe070109d6e3ccd05046135bf401bb7cf5d64` | introduce new method of calculation txid for transaction of version 1 (#849) |
| `580fa8b5d5a66b55db368cd47781784b8b631222` | fix(wasm): mempool entries request args are required (#951) |
| `b2d8759c5408cdea9c6ce4306d0285e4cdafa0d2` | feat(roth): generate tx targeting user lanes (#1021) |
| `cfafeb4c093fa37a303f1b9f19c58f986b870ce3` | fix(wasm/client): transaction v0 deserialization (#1052) |
| `bb738ee0d789344234666e4497864a2086f0f4a2` | fix(mempool): remove the actually-spent outpoint in add_transaction (#1160) |

#### CONSENSUS (75)

| SHA | Commit subject |
|---|---|
| `3d33ae16d413fef929f989e886a7df0fc3ff15c3` | Covenant id scheme + Seq commit opcode (#813) |
| `65121fb058a6696786c9e7de152431773dbe4f84` | Add Covenant Related fields in Transactions, UTXOs, PSKT, RPC, and JS Bindings; Resolve Related TODOs (#835) |
| `26b2c65e968ea597555f5a9dcd26d845828119e6` | Temporary increase MAX_OPS_PER_SCRIPT to 2010 (#845) |
| `93b641bef5ba5e60f2d27992edae64d4daf3a4a7` | More Covenant ID related opcodes (#837) |
| `66c91ce1c7a8d48115a0d81e01a93b9094690605` | Update covenant genesis hashing to include all auth outputs (#848) |
| `d0c5196a906b921fffe2aacdc7c113b60ef153c6` | change ChainSeqCommitment  calculation algo (#834) |
| `728ac8b56f536350bf7f97514bd7acca8315316c` | Allow retrieving script engine stacks (without final check) (#851) |
| `c9f21362b70b12fee07992c13240bc5b0cf4cef0` | Expose TxScriptEngine fns (#853) |
| `16526b41d1092f111cdafbcbbc569bd6d9e7dfd6` | Sync pruning-point chain segment for seqcommit validation (#859) |
| `a692d5780d2af94d653a76c2c7157cb4154f0eba` | Enable OpTxInputDaaScore (#861) |
| `690cf0a94603280d650f7daf9a46be55d9c5040c` | Multidimensional mass (#868) |
| `596f37c2f724efddec0943fc3f1992662d0ece4a` | Fix Covenant RPC serialization + feat(rothschild) which adds covenant id and new tx version (#839) |
| `c6819f3b3fe37f712acd88dafbb583297e2ef938` | Expose script i64 serialization (#890) |
| `c11f7a610065ae138d31c58994f69c4b0cfc4516` | Add API for covenant genesis ID computation & output population (#885) |
| `8b13ce7778d83a1b6cb24419939e027503da2bb4` | Add intropsections ops for tx covenant fields (#920) |
| `07cbcb419c7dc9aac363bb775ee6100bb365e967` | Disable minimal data encoding policy after covenants activation (#913) |
| `ae36a9419fa8d8ab08f054c811ba427ec557a9c9` | Change consensus-client TransactionOutput to use consensus-client CovenantBinding (#924) |
| `bd6d582f7b35bfb80ee9c1244bb0ba3a1172a759` | feat: Lower maximum standard transaction mass to 500,000 in mempool standards (#942) |
| `a97d238fdadbd986d7397a6a09b328b7038947b9` | Add more granular script pricing and compute_budget field for v1 transactions (#884) |
| `42282a2fba449a623c64a205af1a7754f6d848fb` | Coinbase transaction version should be 1 after Toccata activation (#952) |
| `2eca0d00025d1c7a5f13f01da6814754d0d2df6f` | Refactor txscript runtime metering into versioned resource meters (#955) |
| `d312fd6ae1349dab579c3c6a43ec522be47251d6` | Fix optional tx input mass validation rejecting protobuf default values (#958) |
| `3a8e9f00f748b2e0ac94c43efd7a0699800f1866` | fix(indexes/utxoindex): spk key pre-allocation (#964) |
| `d1e3761328c76efc63e25cd532c72914aae567e4` | Add Toccata lane/gas limits to consensus and implement corresponding mempool policies  (#963) |
| `9fd353426e32e3b2cc5b907f314a482dbc94733d` | SMT: fix incorrect blue score during ibd (kip21-impl followup) (#966) |
| `f1370755bf695778616a340279a3cc6c447ce36a` | Add script pricing benchmarks and price hash opcodes (#971) |
| `08d41eb5ee8e06296fb42843e933c3aaff21823d` | SMT: bound prune branch deletes by per-block max touched depth (#972) |
| `b32d832b555594a339e3f9da6385a033464e90e4` | Finalize txscript limits, benchmark tuning, and TODO cleanup (#976) |
| `d290179438511ac3ee145339f4f23d0542c2e657` | reject pruning point anticone request if pruning point is genesis (#980) |
| `4cf828f9a32e05ae2bb49052f6dd4aa89ddb0bd0` | Add activation logic for script engine consts (#987) |
| `53cb0f3e7d91a9f52fd41d422af74aff8d3bd21c` | Toccata transient mass activation and mempool policy refinement (#995) |
| `c5cd6be3d944ee802a5b814147f01c43af78c7c1` | Bump the header version for Toccata (#998) |
| `530402be4824a50d2f5914af96246df27f207121` | stabilize daemon utxo propagation notifications (#1003) |
| `f94053a097981276318663949be83fe9d32933de` | Bump P2P protocol version and guard Toccata IBD (#997) |
| `439bbf54612c97bc2a87668b003942de10492675` | Some cleanup + Toccata logger (#1001) |
| `5ff8c8c6817dac24e8846ec92f64f8a7efd69490` | Toccata (#1005) |
| `aea66c80c61ba3c53b72ebf703c2f1a24ab8acd5` | chore(tn10/toccata): hard fork (#1006) |
| `44ffdd25b86950b44540ffd5fef0d825dbf08586` | fix(consensus/db): bump meta version (#1007) |
| `97415b689462bec8a1a36f1665302529ea8a3108` | fix(ibd): raise smt flag in pre-toccata no-op sync (#1008) |
| `7a582973959d7ffe564d613707632d7656ac47c9` | Clarify seqcommit tx validation contexts (#1011) |
| `ee018ee6a04fd218db0cba02d63c64f73cc0ef6a` | feat(mempool): allow p2p relayed tx with low fees before toccata activation (#1022) |
| `af1b97244a98fc95583b8cbfc67df365ed6d93cd` | Toccata (#1000) |
| `770e3e9d4fd29e56869646193308bf39aeeac3e2` | feat(rpc): get block reward by hash (#927) |
| `a9451167d721fd9760582eedf34cec7b51c4f36a` | Rename tx.mass -> tx.storage_mass (#1039) |
| `c26d517a80aaaf52b80cbb426355abbae3a470b6` | Rename input.mass -> input.compute_commit, TxInputMass -> ComputeCommit (#1040) |
| `9bd6581b9c25cb0940856d136924b1c644e4042e` | Make storage_mass a required field in RpcTransaction when decoding JSON (#1043) |
| `36126503b812a5ea2e1a673cd3beea111a715e35` | clean: remove consensus get current block color (#1042) |
| `c1d8189303cd9cacbb39ef326ac4aa23a5971a70` | feat(wasm/txscript): allows passing script builder flags (#999) |
| `bbadf5e5717042ad30634f389505a3e2f8b6902a` | fix(wallet/generator): include covenant bindings (#896) |
| `b8deb638dab0b60806e1c32b3b9d53f1b07a78a1` | Set Toccata to activate on mainnet (#1044) |
| `4e8f3135828d9c77146469424ba5a0801ea626e3` | Fix script engine handling of unknown script versions (#1046) |
| `90dbf074275d60c1fe74a3491883196f110970c0` | Add Toccata upgrade guide (#1045) |
| `895766fd6e882e5ebf1ede74f9de610d616afa14` | feat(wallet/core): smt sync event handling (#1047) |
| `c53a83bf4829d430d5179fd02f6d756dab782028` | Change consensus-client CovenantBinding's inner type (#935) |
| `4e9252fb0ca67eb538116cfb53266dfe7c1abbed` | Add rocknroll SMT prune scanner (#990) |
| `9fdbaf1b1886fb5742783d2da73c36239bd6f272` | fix(rpc/vspcv2): covenant field was missing from tx outputs (#1056) |
| `46bf884387f5941e32b3740ae844763070fcbb27` | docs(toccata): enhanced guide (#1059) |
| `78257f273a26c4be085bab0f79437dee99ca8835` | fix(windows): enable export-syscalls in kaspa-txscript to resolve LNK2019 (#1071) |
| `34ff1e4bebf02c77cd2bc5c2eb938b7156539acb` | Toccata Cleanup - Part 1 (#1082) |
| `887fd5f6206db5602fdb8fb0db7fbbb2353ed3bf` | Toccata Cleanup - Part 2 (#1083) |
| `bbf12cd67e12bfb8319d6e6a80cd081a0b5da70e` | Toccata Cleanup - Part 3 (#1084) |
| `02dcf442e6a33e275760af02c025addb027bf18b` | Toccata Cleanup - Part 4 (#1086) |
| `059d61ec093d2696232d12e4375ec33e21f896f6` | Toccata Cleanup - Part 5 (#1087) |
| `593399eb0187764c11f7f5c3729ae63d4c8e6505` | Toccata Cleanup - Part 6 (#1089) |
| `c338d495bec29e4dc8b5149f99e8db6fa916ed4a` | Toccata cleanup - P2P follow-ups (#1101) |
| `eb0a856d4e1ef9d884c5997bc43408091f5a5632` | Explicitly reject coinbase transactions from mempool (#1137) |
| `ecb9b1f5974baf3b8f2acf98a55c6f61273e967f` | fix: report output counts in txscript errors (#1096) |
| `a92c4f9f31c72d135da3399880f355702ee98ae1` | consensus: replace accepted_id_digests Vec with SeqCommit (#1099) (#1142) |
| `67686482511d8f4518d10cb38d4b113f90b109b6` | compute commit, mass calculation and generator fixes (#1074) |
| `7cc22feadb36cbb9678bffed5896aebe1a30b14d` | UtxoIndex: Key UTXOs by DAA score, adds pagnated and cursor-based api, exposes this via `get_utxos_by_addresses_v2` RPC (#991) |
| `f7d7877363fb97c2ec6871be0e8cbc351d44df10` | Consensus core nostd (#1060) |
| `b85380d16514e65136001530e7c717eef304e654` | docs(rpc): get utxos by addresses v2 cursor comment reflects reality (#1159) |
| `af6ff23a0b3e8271407da3203ce4017dd188d7ec` | UtxoIndex: covenant id index, adds paginated GetUtxosByCovenantIds RPC (#1152) |
| `4863866fce8439d0305b410fc4d802e7261d54d0` | rpc: add GetTransactionsByAcceptingBlock (#1164) |
| `68bd2e91cddbdcdca5e59357344c7e26f2d6d97b` | Update the R0 G16 SDK while preserving native STARK consensus behavior (#1176) |

#### WALLET (4)

| SHA | Commit subject |
|---|---|
| `2aec19dbbb9579474a2338192c0294197266eab5` | Add #[inline] annotations and fix `seq_commit_accessor` assignment in `EngineContext` (#856) |
| `4969c6c31bec6a1a31e17c2e8a43532e17834240` | chore(deps): address cargo audit/deny advisories (#970) |
| `c7d73f25883123e3f7ba8a7c8a3d45380a230e84` | fix(wallet/bip32): xprv eq (#1072) |
| `12db0f35d4bba48cf9962f59cc27d5adb5ae6324` | Add --allow-non-sighashall flag to pskb signing (#1135) |

#### DEPENDENCIES_CI (9)

| SHA | Commit subject |
|---|---|
| `d575bc08671dd6a1ce9cb29e29fc750fc5b6545b` | update succinct js example (#872) |
| `388f93bc78024d25bfd6bd0278e88be42be9e2dc` | Add `test_r0_succinct_not_field_elem` to validate execution failure f… (#881) |
| `e45141f805a8e3f1e9c64a6a8abf2fb42afe3e16` | Use kaspanet workflow-perf-monitor (#965) |
| `2d7d5ec0aab191e06740b1f3eafbfdd2c36ede57` | refactor: isolate git build.rs into its own crate (closes #1002) (#1010) |
| `f1d1a1ae6a4131a3d6124fef443192323c1c382f` | Bump risc0 deps and remove redundant external checks (#1012) |
| `d5205cc72ab7b811e88a23595dfac5b9facdeece` | chore(docker): bump alpine rust version to 1.91 (#984) |
| `da2a3d137a37e8cd112801d5093130351149a724` | test(math): exercise overflowing_shr instead of overflowing_shl twice (#1161) |
| `5417ed03f4732459cdd594ee0d1bb868c3838bde` | Update locked chacha20 dependency to 0.10.2 (#1169) |
| `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` | chore(deps): update dependencies (#1182) |

#### RPC_SDK (5)

| SHA | Commit subject |
|---|---|
| `5e2fd7bd14bb9783e9ead229e89eddf9df35834c` | add kip-17 opcodes to wasm struct (#880) |
| `2787953efb84d58f5cdda282953e60bea7da253b` | Add get_seq_commit_lane_proof RPC (gRPC + wRPC) (#961) |
| `a8951cd4063f1b02ec670735c6ef860f817b39ce` | Zk sdk (#953) |
| `3563f06ba48428de831e7b9d6b0d09beee89afd1` | fix(wasm): sighash type mapping (#1085) |
| `4edcbbccb449f84832afb1ca157904b35f37d006` | workflow-rs v0.19.0 (maintenance release update) + Client SDK wRPC TLS features (#1065) |

#### MINING (2)

| SHA | Commit subject |
|---|---|
| `3cef6adaf2c79cfa34704070a49fe10d712b5729` | Fixes #1017 — unbounded Stratum input buffer allowing remote memory exhaustion (#1023) |
| `7de0d4ac4013b2081f3c3c924109a8f2e7824432` | fix(bridge/web): keep dashboard available under load & bound /metrics cardinality (#1079) |

#### STORAGE (1)

| SHA | Commit subject |
|---|---|
| `2ea8e9d171ef614c20568c8730993656d24818f2` | Add lowio RocksDB preset (#1148) |


### Qaspa: qaspa-org/qaspa

Всего commits: **197**. Категория — предварительная triage по subject; она не заменяет чтение patch.

| Категория | Количество |
|---|---:|
| WALLET | 23 |
| CONSENSUS | 29 |
| DOCS_OTHER | 54 |
| PQ_PRIVACY | 25 |
| DEPENDENCIES_CI | 19 |
| P2P_SYNC | 3 |
| TX_MEMPOOL | 4 |
| MERGE | 27 |
| STORAGE | 2 |
| RPC_SDK | 9 |
| MINING | 2 |

#### WALLET (23)

| SHA | Commit subject |
|---|---|
| `b4ab667372f743df3c424b7a066d0a16a9380d19` | feat(crypto): Add ML-DSA post-quantum signatures (Phase 1 complete) |
| `7f0265e4c52515bce123c140b2ed24abe095b5b3` | docs: Add migration strategy for legacy address support |
| `ae5afa375f34ac3926221887d3da4d5b67d82c29` | feat(wallet): Add ML-DSA keypair support to wallet/keys module |
| `94c33ad8c7d8a1b8bb42cf07ae947dda521b7f0b` | fix: Address code review feedback (comments 1-3) |
| `ee87d8cab662a98e6d3eb6375d5bbfd9acea3a9f` | fix: Address CI/CD lint failures (dead_code, large_enum_variant) |
| `abd8b6817c48785ac5f4982ce426815b8bddae0e` | enhancement: add OpCheckSigMLDSA to signature operation count |
| `0f37a8159085fcb2d13d4375c780e008b56ee2f4` | feat(wallet): flutter wallet |
| `b96a40eea1faf8ec719b7fb4d7cc82051ff93ee7` | fix(mldsa): improve error handling for receive_address and delegation nonce checks |
| `86bfd540733c29bdd1cb2b8a7f2025158b7da7ac` | refactor(mldsa): enhance keypair and signing functions with error handling |
| `87d9c72a11f1ab7ec90d77d866adba05d8851645` | fix: use repeat_n instead of repeat().take() in wallet-core test |
| `c3e0e4523074a850fa83ee0329ac3901e697005f` | fix: enhance address handling for stealth addresses |
| `f3a368db167c3925a84ed6ab8f1fa00fcf4f1866` | fix: enhance address validation and error handling for stealth addresses |
| `1a70d617a58419e9cbb5c10421d6161d9638cb02` | fix: prevent panic in address tracker when decrementing ref count at zero |
| `d14f1ec3a31b8f746352c5cf819c7f1281b681e3` | feat: make ValidateAddressUseCase injectable |
| `1150fd65d990b36e14013bbcc7090e37df04a200` | fix: enhance error handling and logging in wallet features |
| `61f637ca909166f80ea6b10ffc3dfd483485a3d7` | refactor: update MLDSA signing to use try_sign and enhance error handling |
| `729051b71f77a25da997bff4a6aa7c97ac04a6af` | feat: enhance stealth address handling and validation |
| `ef63f8bbb500faeb73bf136de803f94372625bfb` | refactor: improve address validation and error handling |
| `b68c1e03869f071115733fa81305e7203b04deac` | fix: improve error handling in header and wallet modules |
| `f4bd76e027e7d26fbb1133aa6c0f3500d0a25dec` | improvement: update flutter wallet |
| `3be181867dc0a2ef8ede2beca7485f1d74521e5d` | improvement: update flutter wallet + !rust changes! |
| `d1d5550561c2039c6739b8498a3545e860ef8cb6` | explorer: plans + qaspa address display (aliases) |
| `63d691765e6d14616fed9044366e009374418cc7` | test: avoid Address::new debug assert in stealth invalid payload |

#### CONSENSUS (29)

| SHA | Commit subject |
|---|---|
| `a7d4db512ff1512c5cf333f57a9987f3ae3bf15e` | feat(txscript): Add ML-DSA signature support (Phase 2) |
| `59dd2db2c8768f88d5b46084c97507caab1293c3` | Add ML-DSA integration tests and increase script element size limit |
| `7e95b780aafc8e4f01aaab3b426ab37b3980465d` | feat(consensus): Optimize mass parameters for ML-DSA transactions |
| `a890b0c2659d1f504fbc6e2a9b57debe9a899ae4` | feat: Add quick start script for Docker testing |
| `1af2e15bc9b8df99ded7cfaf7bb82dd9cd6c057c` | fix: Add ScriptClass::PubKeyMLDSA pattern match handling |
| `f2ac83708f3d6e55f7bd49d342b84a171dfc9acd` | fix(mldsa-ffi): Wrap unsafe FFI function calls in tests with unsafe blocks |
| `9a3d7248f2d234c5ed88315e40f61ac8c7e931c1` | test: Update sig_op_count in compute mass limit test |
| `1d2c3ec166fce7dc2b60bcb7338ddc5dea107a09` | fix: Update test for ExceedsComputeMassLimit with u8-compliant approach |
| `4e64eb3e6db47678a33bf294706c750b53dc607e` | fix: Use transaction with inputs for compute mass test |
| `e357e8ac0fe335f9bc3a87d3cbfb0e34293a02db` | fix(wallet): Update tx generator tests for new mass parameters |
| `415694e1a5e49b859882cd52d28d24000ce02b5f` | fix: clippy op_ref and needless_borrow in txscript tests |
| `bdfa480d5c7b2c4a85fc2854f7555eb3c6a85257` | fix: allow clippy type_complexity and while_let_on_iterator in utxoindex |
| `94e6443a6fa99699fff9346315265343d2537b1f` | fix(stealth): enhance UTXO handling and improve block scanning logic |
| `0a716c49dd7266b5daff97103629da7d61543442` | fix(ci): align getrandom wasm config and build scripts |
| `f723c7a2828386b48427717d3898c271e4a1251f` | fix(ci): run txscript ML-DSA test binaries |
| `abb70978bb65760e14216f3215a7f5f86dde7382` | fix: add missing Result import and Math error conversion in consensus-client |
| `c50d7fb450750905bb5faf41ac7c97bfb540ba1a` | feat: implement UTXO filtering and enhance error handling in derivation scans |
| `4b705b11d41af57902bf95b84c75f8e926863420` | fix: unwrap pay_to_address_script Result in devnet-prealloc feature |
| `0ea32ac082f4b84e404aa8cfabd2d30e4884bbc4` | fix: enhance error handling and logging in UTXO index and RPC services |
| `f8d17c35487e650c2dacc5e26bf5497ad94a88e6` | fix: improve error handling and validation in wallet and consensus modules |
| `1f44aa2f45eaf158495988aa9dc57cf862bbecac` | consensus: fix TooManyOutputs reported limit |
| `f47a36adcd91655210ba278e42755e69ff00dacd` | fix: avoid fd_budget panic when opening consensus db |
| `f9ae6c3a0fcefa63aee562c885ab060edf8e4cc1` | fix: make consensus db open resilient to fd budget contention |
| `8d99e780d558f86cae11f49bfa9fa5ccc12ab41e` | fix: avoid fd_budget panic when opening utxoindex db |
| `0ec18371e1734a844330c207465ef7dbb73f8738` | test: fix simnet override params for get_block_template tests |
| `32d63b989b80212ed5e5aeff50618b9b05e8072e` | test: fix simnet override for coinbase maturity in stealth spend test |
| `d808060e54d9f072fccbf06e764a9514d1dda540` | fix: harden pruning points, WAL dir, optional header |
| `e8e7ba6fcbfe3a19c9a2797001e9a8dd14ccd1fd` | fix: demote collector UTXO debug logging to trace |
| `e671e73775ea1a82fd066b29a162589edf77770a` | fix(wasm): enable getrandom 0.3 wasm backend in consensus core tests |

#### DOCS_OTHER (54)

| SHA | Commit subject |
|---|---|
| `90de5e2377ec3a5ad7dfb15db3f0d984ef18bd3c` | Fix ML-DSA doctest: correct secret key size from 2528 to 2560 bytes |
| `8ded441c28e79339cab837aed365f2ac7798f408` | docs: Add comprehensive ML-DSA performance benchmarks |
| `eb855d9adca8127bf4e1b230201bec46648aac7e` | docs: Add comprehensive test coverage summary |
| `3de3ee7372e7596b9da94d73a02b61811bb14e40` | docs: Add comprehensive implementation status report |
| `14208ff8242b196405ea56d6e14fbfd8aad30fe8` | docs: Add comprehensive testnet deployment guide |
| `aa115cd7ff7ff12587563e50c4d097c5c9af92ad` | test: Add comprehensive E2E tests for ML-DSA integration |
| `00b903586315acfad509f53ae6eba5d4cc5e2710` | docs: Add comprehensive Kasplex L2 compatibility analysis |
| `2758dd35c7dd58b769d966fc52a62fcaa8f13411` | feat: Add Kasplex L2 integration support with FFI library |
| `b5452898057abb9d3c89b9824a6602c8aab3398a` | feat: Add Docker testing infrastructure for ML-DSA E2E tests |
| `b72215418c04b261a649c45b407835b102259514` | fix: исправление ошибок clippy (unused import, mutable_key_type, borrow after move) |
| `9dc43109b7d55b834cc98110ddd9ea7bfcd8a912` | docs: refacotr |
| `e5b53d1b0461d23ca3beb84912cb51c7d0b4fd58` | feat(privacy): random fees |
| `f3bd31d697a92aba9a36c6daa94dddfcbfa61d9f` | fix: clippy warnings (needless_borrow, clone_on_copy, too_many_arguments threshold) |
| `0388160a50812434c5ec43dadb04b47a59162add` | fix: add missing random_fee_settings argument to CLI modules |
| `b145343e0e9e6a7511708daf0df206c8d57c2796` | fix: add missing random_fee_settings argument to integration tests |
| `d5a389dab2ce426db9d405c8d2c4f1d2287eb851` | fix(lint): resolve remaining clippy warnings |
| `860b63d30497bc1720888a3ce55624756e310be5` | feat: iteration 3 done + docs about all iterations |
| `f40ed670ee9b83dfa8fbc5a6ec2beab2ad1bd15b` | fix: lints |
| `e663dd387d7f9861deb237dc6905442dbfd0d292` | fix: lints |
| `e40d0b43847ffbcfe4ac9916724a3067951c12af` | fix: lints |
| `285b93ec029da02b89d522b3905e025b9e712b8a` | feat: done 5 iteration |
| `7ae2baaa099c3b51a8a1b7cb6960bd2965cc339f` | improvement: done 5 iteration fully |
| `7b87444d0999d024a16cd6f26eaf4d7404d64666` | fix: format |
| `131846cb869e2e13141a77f533d6fb574430fc99` | fix: lints + improve docs |
| `9b5b159e5ec14b557bdc1287038a620f77d632be` | fix: simplify tuple access in get method |
| `4666eff0ffe0d3928d7df5292e693d683f2d72a4` | fix: lints |
| `f276b094e65a54d71e24a0f3c886d866f42bbe76` | improvement: done 6 iteration fully + fix fork bugs |
| `b667ce3d53a7c7faf3b9b5f540beb02dd9eaa21a` | refactor(tests): simplify code formatting and improve readability in integration and unit tests |
| `ca2954c874a2d4bed706842b423cc2c88243cb57` | fix: lints/format |
| `9a76f27300956f1040994e7ba8a7d4155c96c4ee` | merge: resolve conflicts with master |
| `f1c71d471b51077b8bf0449c72cc483feed21cf1` | chore: drop flutter .dart_tool from repo |
| `cc6c09b8cc55a831e17905dad6b98765769291c2` | fix: improve error handling and validation across multiple modules |
| `ec74d746a2477e3feb1d714789716d509cef2d95` | refactor: streamline error handling and improve code readability |
| `940c297ab867ffb7a39d59e4b0e75e152b3d48e2` | docs: enhance development setup and guidelines |
| `a25747198849f160a99817638fd6ce8ae4c50532` | fix: add entryPointStrategy to typedoc config |
| `b21bcf836b7c59fa84b1c78dc44dd7e468a33ced` | fix: improve error handling and logging in various components |
| `7205be67f242c475619c212e83ac2378dd4efbbf` | fix: improve error handling and logging in various modules |
| `8d4aeb8f34e4fc046c0b70064a780e79414ab47e` | feat: testnet |
| `866c596cd426798afc7f4c84819e1e655240bf4b` | chore: clean .dart_tool |
| `5d8e79ad9d87c6baefe42e15a998624beee640d7` | feat: testnet |
| `831339d087310a4fb06ab33d41b5202095caa08e` | chore: clean .dart_tool |
| `86a53356a4967442f7476478f79cdebe526d8208` | feat: enhance testnet |
| `300331312b2238dcde941bf9f3baecd5bb8904c4` | testnet: dag api/ws uses verbose_data chain flags |
| `cb0531d17645267a5f1eb1a7a8a5bc0c073a9121` | feat: fresh updates |
| `db8ea8ac6e8ebdb21fb12fa7ff3cb08e93282aed` | fix: lints |
| `38e3de3f463c6213874a5bde34fb712f10a9aa06` | fix: remove unnecessary clone() on Copy type |
| `c71aefab569b1a0d56fc50ca496917b007571c26` | chore: remove .tmp dir |
| `95828dfb8f6c5b12e4d664bc849e84eac907aa5a` | fix: keep MSRV-safe controller handlers clippy-clean |
| `bfcd631d94e50f8cbe2929e43c87fa72fa47b4d6` | fix: silence clippy manual_is_multiple_of on MSRV |
| `fff94f467031d71435a36302df0625f81a8ad6bf` | fix: make workspace clippy-clean on stable |
| `ba914431883cbb17724edb805753f275dd415c88` | fix: drop unused info import in collector |
| `a1702cfcdf32b947b79afafb1d37b323cf25e0a5` | chore(monorepo): restore local service development snapshots |
| `c29980a43fc541532f2a77b87a5c844f7638458e` | fix(monorepo): align packaging and preserve upstream provenance |
| `d32b0316c63b20b87f9bd3341f498c777317cc72` | chore: restore Qaspa services in one monorepo (#17) |

#### PQ_PRIVACY (25)

| SHA | Commit subject |
|---|---|
| `5dd22b365ff9fe512fda49c0480e306fcec652c1` | test(mldsa): Expand unit test coverage to >85% |
| `f64836c337471274c1cc8e29f72b0d6e189ef2d9` | fix(mldsa-ffi): Update from_bytes API calls to include MlDsaLevel parameter |
| `2b3795a0530a3b37e3b597a0c90046aa5867bab8` | style(mldsa-ffi): Run cargo fmt |
| `b2470d88d69526ad17e06831fdccad0917cdff60` | fix(mldsa-ffi): Mark FFI functions as unsafe |
| `1dd7fd7ce9f612d6b1528b5da8c65da0a6db3227` | fix: Migrate from pqcrypto-dilithium to ml-dsa 0.1.0-rc.2 |
| `0259a80ad7bf032ed40ed553cd8c4db653be8a54` | feat: stealth |
| `8feed036121427798c37aa63fd460680753ebe25` | fix(stealth): bugs |
| `95f6482e2bc791f19231e9ee69950a12af43b388` | improve: stealth |
| `13ba4bbd39fddabd772a5035f6693373dccd7199` | feat(stealth): add progress notification for stealth scan |
| `9b6fa88af402993a883cd791d3d79014d30447ff` | feat(mldsa master): 0-2 iterations done |
| `456928efb8350984e6ebe87084898a9d62eee9bf` | feat(mldsa master): done iteration 4 |
| `547d44536ac380d80c6bef5003babe883c8ca457` | fix(ci): install protoc for mldsa integration tests |
| `03ae4a17a4f9952cb7f00f25fb75dd31ce24ea6d` | feat(mldsa master): done 7 iteration |
| `8ae8238dbd8632cadc176405ae63325467fc05a5` | fix: stabilize stealth progress test and params activation |
| `49ebe24c37ffa6cc2cbd8f84fb6259038ecfd115` | feat(mldsa master): done 8 iteration |
| `fb315c7df9d1f3a43b161dffd614b448ae761775` | feat(mldsa): done with 10 iteration |
| `0b6bbcf3bff6048155f1ee0c743055ffac231030` | fix(ci): restore wasm32 and mldsa integration compatibility |
| `5660ddb6059af92bb687bb8a096550169d44490d` | chore: update dependencies and enhance wasm build process + fix mldsa bugs |
| `ff804fe5f6a1aa81f4af67a6131f60d4bcc540b3` | fix: use unwrap_or_default instead of match in mldsa-ffi |
| `99aabc225fc8ee3cda37df8e14c1d8b878632038` | fix: improve delegation ID handling in StealthAccount and DelegationStore |
| `1561707a96ebe3485e2fba0b8b2735badb5f0d35` | fix: enhance delegation selection logic in StealthAccount |
| `b6758ba08a08e076d7dad901ed37ca4e537b65e8` | feat: enable MLDSA master by default |
| `d2225fbe4e2fe72bbcf5887dd117308c1961f411` | feat: enhance stealth account functionality and delegation handling |
| `9cd3600a296f88599f4c7364cb7e329fe9a93b69` | feat: enhance stealth account tests and error handling |
| `af554d8f7f29c95697fa103cf5081879d819cdcc` | Revise MLDSA details in README |

#### DEPENDENCIES_CI (19)

| SHA | Commit subject |
|---|---|
| `21872b74a1d1f419b97ebba600d48648eb46000a` | chore: Update Cargo.lock for serde_json dev-dependency |
| `3fe8a72ee7a027b6cb806ad640a43257bec27595` | style: Fix code formatting (cargo fmt) |
| `c58d2376d82db9173f184673e26aad2f88926d17` | fix: cargo lock |
| `08e22a884fb2508ff29a162fe58155b40813afd6` | fix(ci/cd): jobs |
| `df00fb3cf346e95759c7968243198c6edd5ccb07` | fix: ci/cd jobs |
| `ce48755da229e3310b892744fc75cdc9a7c948a1` | fix(ci): avoid docker e2e disk exhaustion |
| `558577c2ae553bb6efcf7071c035a0468fad3923` | fmt: apply cargo fmt |
| `aa6bd81be98ef76d28adaf430685e3131deed34d` | ci: fix typedoc docs tsconfig and clippy warnings |
| `8cd5cd19b3cf4d7a24934dde208c349edd2faccf` | fix: resolve CI failures in check, lints, and test suite |
| `c8eb8ca81333ab3c40f05503175a51d2b61ef032` | chore: update Protoc version in CI and deployment workflows |
| `b6d5b1d46bd7612233692cfd7d3da4a4ed54c886` | fix: tests CI/CD |
| `34fddd5e6f4ecd55b0be97d535d876cc97cee9e1` | fix: align Cargo.lock + getrandom API after kaspanet merge |
| `8290758b8b57a105eda2c04b06082ca83a0e80b3` | fix: build OpenSSL for musl cross-compilation |
| `c64144c24b69c57acd1f850bcc29570273c5d53f` | fix: add disk cleanup for Build Linux Release job |
| `a92c0192159dbab617be27aa0b102722b99d7f66` | fix: restore Rust 1.85 compatibility for ML-DSA tests |
| `f003d10faeb81e91e10c51c4e7d39388786ea5d4` | ci: bump ML-DSA workflow to Rust 1.88 |
| `a13fd2c5ab5633494bab4c878112fb1354c64dba` | fix: clippy-clean fork crates on Rust 1.88 |
| `8762176b5ccc21462e2639abfb86d64fbb7d244c` | fix: bump Dockerfile.test to Rust 1.88 |
| `9720cd08b2a5031c7db3f5a49cec123a2f62f687` | chore: update dependencies in Cargo.lock to latest stable versions |

#### P2P_SYNC (3)

| SHA | Commit subject |
|---|---|
| `f7bba749e51cf19ad2a38fca27ec4016c4db9783` | test: Add comprehensive network E2E testing infrastructure |
| `b97c2dd1663da115681085042044db385bc522f4` | test: relax node sync timeout in mldsa reorg test |
| `05076a219ca70ea63ffcbefcfeed1478cc9042fa` | fix: update node sync logic and improve error handling |

#### TX_MEMPOOL (4)

| SHA | Commit subject |
|---|---|
| `2839b7d3816f808fd39a452b19828cac6ddeee98` | test: Add advanced ML-DSA transaction E2E tests |
| `ecc75b06b0a7a156a0ce41349135819c76b9fd3a` | fix: Move and fix ML-DSA transactions E2E test |
| `f388740502b2fe7fd2ddce8c8a716da3248d0d98` | fix: Create unique transaction inputs with distinct outpoint indices |
| `68fc38872bab568246758f41ecb620b786326d1c` | feat: enhance transaction signing and stealth output creation |

#### MERGE (27)

| SHA | Commit subject |
|---|---|
| `4fdc81d9cca013fefc44198a16127216dc1b80c8` | Quantum resistance Merge pull request #1 from 777genius/claude/kaspa-rust-quantum-01GbScjmf7uqkVZddjhQaGhr |
| `7bb9bdd87e0cc7ef8e41711789dac4d6149e2995` | Merge branch 'kaspanet:master' into master |
| `692067d16a18a454507a03d05a5b41b0597f806b` | Merge branch 'kaspanet:master' into master |
| `b2cadc67479ccb9bdc5ed8832d53ea24074fb2c7` | Merge remote-tracking branch 'origin/master' into pr-2 |
| `f40425686b82316e029191d91255ba1618fa510a` | Merge branch 'kaspanet:master' into master |
| `12987688d637b0babe67c65ebff6595eec29344d` | Merge kaspanet/master into master with stealth compat |
| `425b4f4dc34a0a421589ba432dc5279c07828089` | Merge pull request #4 from 777genius/sync/kaspanet-master-2025-12-12 |
| `4e33a79cd9bf8c04f953675962db01e280eefd1f` | Merge branch 'master' of https://github.com/777genius/qaspa |
| `a90f661394b9f00d884b385a73dc7227efccb4ac` | Merge branch 'master' of https://github.com/777genius/qaspa |
| `77edeb0c86987a2985ea87014c0cccf372d79a08` | Merge remote-tracking branch 'kaspanet/master' into merge/pr-5-kaspanet-787-part4 |
| `a63a9e031b8da28b0ee19b6cdb2ac49c46e585b9` | Merge pull request #6 from 777genius/merge/pr-5-kaspanet-787-part4 |
| `11952e7d91ae170dfe7b179c670ac2c017aa0548` | Merge branch 'kaspanet:master' into master |
| `62969e4ac09061df7df8fa5365391dee1d68547c` | Merge branch 'master' of https://github.com/777genius/qaspa |
| `012d4a55992d3fdc1326314ee10bfcc2d4fa4490` | Merge remote-tracking branch 'kaspanet/master' into sync/kaspanet-master-2025-12-25 |
| `0116bbcd37078ae1f3f801a45562163bc0c4c105` | Merge pull request #8 from 777genius/sync/kaspanet-master-2025-12-25 |
| `e1a7ad0505448e4f91cce83011d99fc38f3a03e1` | Merge branch 'kaspanet:master' into master |
| `34aced14b7e858f76bc087cdc6a3e5118495e095` | Merge branch 'master' of https://github.com/777genius/qaspa |
| `d89aa7c25ee20f03b160bfde311bad40799c311a` | Merge branch 'kaspanet:master' into master |
| `60a7aa8e425405c3f42d2bf7552aa33faf8d81ed` | Merge branch 'master' of https://github.com/777genius/qaspa |
| `6159ec8f36f95f239a63d1f2fa319545d4b477f0` | sync: merge kaspanet/master (PR #9) |
| `2a8d65322d5afa57f8e8b81460951c922f81db73` | Merge pull request #10 from 777genius/sync/kaspanet-master-2026-01-09 |
| `32f913a71798ccebcdca649fc02c904ff07a32f8` | Merge pull request #11 from 777genius/chore/remove-tmp-dir |
| `e4e4d4f8af272d66aa34583c1f13b3f4adf589cc` | Merge kaspanet/master into sync/kaspanet-master-2026-01-25 |
| `6723b4f4a5e18531a40ad439400fb05d03fcbc88` | sync: merge kaspanet/master (2026-01-25) |
| `c895b013d2cd012cba815c38c48a13f9ac24b734` | sync: merge kaspanet/master (2026-02-14) |
| `da3bf6f254d701295273eeb4cc603026d043e606` | sync: merge kaspanet/master (2026-02-14) |
| `3306e991e83f1d175dbe660cc962546648321569` | chore: merge kaspanet master into qaspa master |

#### STORAGE (2)

| SHA | Commit subject |
|---|---|
| `e6a17c6b7d19a6cd6605f239ec2d6deb547c566a` | fix: Upgrade Rust to 1.85.0 to fix librocksdb-sys compatibility |
| `d535aa2c3fc2c001643d4c881ac97f9c6b7b30c6` | fix: Add clang and libclang-dev to Dockerfile for librocksdb-sys |

#### RPC_SDK (9)

| SHA | Commit subject |
|---|---|
| `67d2b34f33bf96f963864496525a0bbaab4f674f` | fix(ci): Add wasm32 runtime libraries for LLVM 15 |
| `4340b5d9384692dc0f675050f270201ec56caf95` | fix(ci): Add wasi-libc for wasm32 system headers |
| `989d1abe0f895cc5bad041d86fe94b281bf0583d` | fix(ci): Set WASI_SYSROOT for check-wasm32 job |
| `1a47df2d316e8ac56eaff9425e64b485415bd0e2` | fix(rpc/grpc): fix notification conversion syntax |
| `5bd5d88bc66761d547f36ed6a4f79b938bd70702` | fix(ci): wasm getrandom setup and stable test daemon ports |
| `0cb5910e31965143fc675f30d216f152c9f62a90` | fix(ci): enable wasm reference-types for wasm-pack weak-refs |
| `89c9d6782994bdd203b6777996291d09d8ecc2d1` | ci: streamline WASM32 build process and enhance error handling |
| `301abdb417cb26a2e1117110671bd5dc60f092df` | fix: avoid grpc port collisions in integration tests |
| `b987f557de628d37816c1055809f5ba6841de7f1` | rpc: fix params API usage after kaspanet merge |

#### MINING (2)

| SHA | Commit subject |
|---|---|
| `9d3af17904329c885c2ae0ac570b52428e841d14` | fix: remove invalid dereference on [u8; 32] in stratum miner |
| `4dbe563dc7d264cf3fa54eb68b955a2769902c86` | fix: keep miner-agent MSRV 1.85 compatible |


### 104.2. Acceptance для commit inventory

- [ ] Каждый upstream SHA из таблицы имеет patch-level review.
- [ ] Каждый Qaspa SHA имеет preservation/replacement decision.
- [ ] Merge commits reviewed with all parents; merge subject alone is insufficient.
- [ ] Commit subject triage corrected where patch content belongs to another category.
- [ ] Every security/correctness fix has a port/adapt decision or explicit skip rationale.
- [ ] Every Qaspa-side feature has a preserved, adapted, replaced or intentionally deferred decision.
- [ ] Commit-to-file mapping generated from full local Git diff and checked against this list.
- [ ] No implementation begins with unclassified consensus/PQ/security commits.


## 105. P0 consensus decision: upstream Toccata is a coherent protocol migration, not an optional folder

### 105.1. Why this needs a separate decision track

Patch-level review of upstream commits confirms that the newer upstream is not just the same Kaspa consensus with small security fixes. It includes a large Toccata/covenant/SeqCommit/SMT protocol evolution. Selected evidence:
- `af1b97244a98fc95583b8cbfc67df365ed6d93cd` — Toccata integration changes workspace, consensus, scripts, IBD, wallet/PSKT and RPC/WASM.
- `b8deb638dab0b60806e1c32b3b9d53f1b07a78a1` — sets upstream mainnet Toccata activation to DAA score `474_165_565`.
- `3d33ae16d413fef929f989e886a7df0fc3ff15c3` — covenant ID scheme and SeqCommit opcode.
- `65121fb058a6696786c9e7de152431773dbe4f84` — covenant fields in transactions, UTXOs, PSKT, RPC and JS bindings.
- `690cf0a94603280d650f7daf9a46be55d9c5040c` — multidimensional mass.
- `285fe070109d6e3ccd05046135bf401bb7cf5d64` — new txid calculation for transaction version 1.
- `fd6b386aa41e591c0d00e639e5f66ec00274fa24` — KIP-21 implementation.
- `d1e3761328c76efc63e25cd532c72914aae567e4` — lane/gas limits and mempool policies.
- `4e8f3135828d9c77146469424ba5a0801ea626e3` — unknown script version execution semantics.
- `f94053a097981276318663949be83fe9d32933de` — P2P protocol bump and Toccata IBD guard.

At the inspected Qaspa baseline, `Params` contains Qaspa's ML-DSA activation and Crescendo fields but does not expose the upstream Toccata activation model. Therefore, blindly copying current upstream params or selected Toccata files would be unsafe.

### 105.2. Required strategy

Create two linked but distinct tracks:

**Track A — generic maintenance/security**
- arithmetic safety;
- malformed input and resource bounds;
- coinbase rejection from mempool;
- Stratum input buffer hardening;
- bridge metrics cardinality;
- connection shutdown panic fix;
- wallet UTF-8 safety;
- dependency advisories;
- safe IBD transport improvements that do not change consensus semantics.

These should be ported/adapted unless Qaspa already has equivalent behavior.

**Track B — Toccata/consensus evolution**
- covenant IDs and bindings;
- SeqCommit;
- SMT state and UTXO commitments;
- transaction v1 and new txid semantics;
- multidimensional compute/transient/storage mass;
- versioned script resource meters;
- new script opcodes and covenant introspection;
- mempool lane/gas policy;
- IBD proof and protocol negotiation changes;
- pruning and DB metadata migrations;
- Toccata activation rules.

Track B must be treated as one coherent consensus migration study. Do not take isolated files from it and assume the result is valid.

### 105.3. Explicit options to compare

1. **Keep Qaspa on its current pre-Toccata consensus semantics**, porting generic security/correctness fixes only. This is the narrowest MVP route, but requires proving that upstream security fixes do not depend on Toccata types/flows and accepting a documented consensus divergence from upstream.
2. **Adapt the complete Toccata technical/consensus bundle to Qaspa**, with Qaspa-specific genesis/activation, ML-DSA integration, privacy restrictions and transaction mass. This is the closest full upstream sync but materially increases protocol scope and testing.
3. **Adopt only a compatible subset of Toccata infrastructure**, while keeping Toccata consensus rules disabled. This is allowed only where the code is genuinely behavior-neutral before activation and the old path remains tested.

Do not choose between these based on LOC. Compare exact code dependencies, consensus semantics, future maintenance cost and MVP safety. Prepare an owner decision brief after the dependency graph and tests are available.

### 105.4. Toccata feature dependency matrix

| Feature family | Related components | Risk | Required action |
|---|---|---|---|
| Covenant data model | tx, UTXO, PSKT, RPC, WASM | consensus + serialization | Review as a single bundle |
| Covenant ID / genesis binding | hashing, output population, wallet | funds authorization | Independent vectors and adversarial tests |
| SeqCommit | consensus, pruning, transaction validation | consensus/state | Do not port partially |
| SMT / UTXO state | stores, pruning, IBD, UTXO index | persisted state | DB and proof migration study |
| Tx v1 / txid v1 | hashing, RPC, wallet, signing | txid and sighash | Versioned vectors |
| Multidimensional mass | compute/transient/storage, mempool, wallet fees | PQ cost accounting | Reconcile with ML-DSA sizes and verification CPU |
| Versioned resource meters | script engine, activation params | script validity / DoS | Qaspa opcode/version mapping |
| Lane/gas mempool policy | mining/mempool | relay/admission behavior | Do not assume consensus validity == relay policy |
| IBD v10/chunking | protocol, proofs, pruning | network interoperability | Compatibility matrix and resume tests |
| Unknown script versions | txscript | consensus validity | Explicit Qaspa future-version policy |
| Activation | Params/network | chain split | Never copy upstream activation score |

### 105.5. Gate before choosing Track B

- [ ] Full Toccata commit dependency map generated.
- [ ] Qaspa script/opcode allocation compared.
- [ ] ML-DSA opcode and cost model mapped into versioned resource meters.
- [ ] Existing Qaspa mass formula mapped into compute/transient/storage dimensions.
- [ ] Qaspa txid/sighash vectors mapped to tx v0/v1 semantics.
- [ ] UTXO/coinbase fields and storage schema mapped.
- [ ] Qaspa network activation design documented.
- [ ] Fresh testnet vectors prove old/new activation boundary.
- [ ] Independent consensus reviewer signs off on the proposed path.

Until then, Track B remains REVIEW-REQUIRED. It is not silently skipped and not automatically activated.

## 106. Patch-level review register: selected upstream changes already inspected

The following selected patches have been opened and reviewed at patch level while expanding this plan. Their initial decisions are provisional and must be verified against current Qaspa code during implementation.

| Upstream commit | Observed patch behavior | Initial disposition |
|---|---|---|
| `2a47b2496b93160e91a064ad0cb1a9f40c8b12f2` | Arithmetic side-effect lint; checked conversions/subtractions in bridge and FD budgets; safer timestamp arithmetic; checked division in target conversion | PORT/ADAPT correctness; review every allow annotation |
| `eb0a856d4e1ef9d884c5997bc43408091f5a5632` | Explicit coinbase rejection in mempool | PORT/ADAPT P0 |
| `f2f87ff69af66403c35d56ad1492bb99bb6db3e2` | IBD headers split into 20 MiB chunks | ADAPT after Qaspa bounds/protocol review |
| `bb738ee0d789344234666e4497864a2086f0f4a2` | Removes stale spent-outpoint bookkeeping from mempool UTXO set | REVIEW/PORT; do not overstate as exploit |
| `7de0d4ac4013b2081f3c3c924109a8f2e7824432` | Bridge dashboard/load and bounded metrics cardinality | PORT/ADAPT |
| `3cef6adaf2c79cfa34704070a49fe10d712b5729` | Stratum unbounded input buffer memory exhaustion fix | P0 PORT/ADAPT |
| `f94053a097981276318663949be83fe9d32933de` | P2P version bump and Toccata IBD guards | Split generic protocol safety from Toccata consensus guards |
| `4e8f3135828d9c77146469424ba5a0801ea626e3` | Unknown script versions return a distinct accepted-without-execution result | REVIEW consensus-critical; do not port without Qaspa policy |
| `44ffdd25b86950b44540ffd5fef0d825dbf08586` | Consensus DB metadata version bump and workspace package version update | ADAPT only after comparing Qaspa DB version |
| `2ea8e9d171ef614c20568c8730993656d24818f2` | Low-I/O RocksDB preset with 1 GiB cache/memory-budget controls | SKIP-MVP unless benchmark justifies RAM cost |
| `b8deb638dab0b60806e1c32b3b9d53f1b07a78a1` | Mainnet Toccata activation at DAA 474,165,565 | DO NOT COPY; consensus policy decision |
| `285fe070109d6e3ccd05046135bf401bb7cf5d64` | Transaction v1 uses new txid preimage/hash scheme | REVIEW/ADAPT as a versioned consensus change |
| `690cf0a94603280d650f7daf9a46be55d9c5040c` | Introduces multidimensional mass model | REVIEW/ADAPT with Qaspa PQ costs |
| `fd6b386aa41e591c0d00e639e5f66ec00274fa24` | KIP-21/SMT implementation | REVIEW as a consensus/state bundle |
| `d6333234c67362cf719184106167dbf8cd021cdb` | Refactors pruning proof validation | PORT/ADAPT only with producer/consumer vectors |
| `8c10e8ad2b9c9597ab0637c3c7023745a0f08131` | UTXO index resync after UTXO download | PORT/ADAPT with index rebuild/restart tests |
| `3d33ae16d413fef929f989e886a7df0fc3ff15c3` | Covenant ID and SeqCommit opcode family | REVIEW as Toccata consensus bundle |
| `b32d832b555594a339e3f9da6385a033464e90e4` | Finalizes txscript limits and benchmark tuning; changes script limits in Toccata context | Do not copy limits without Qaspa PQ/resource analysis |

The commit title is not the evidence. The table records what was visible in the selected patch and what remains to be proven in Qaspa.

## 107. Qaspa-side preservation map: features that must not be lost

The full 197-commit Qaspa history contains several logical feature families. These are the minimum preservation buckets; the exact commit inventory is in section 104.

### 107.1. ML-DSA core and FFI
- `crypto/mldsa/**`;
- `crypto/mldsa-ffi/**`;
- `wallet/keys/src/keypair_mldsa.rs`;
- ML-DSA KAT/unit tests;
- FFI header and examples;
- parameter set and master derivation logic.

Decision: preserve primitive and FFI history. Reconcile with upstream crypto/dependency changes. Do not automatically preserve every experimental master/delegation UX path in MVP.

### 107.2. Txscript and consensus integration
- ML-DSA opcode and verification;
- signature operation accounting;
- script element size change;
- transaction mass changes;
- integration and E2E test fixtures.

Decision: preserve intended PQ spend semantics. Rework mass/cost limits if upstream Toccata multidimensional mass is adopted. Do not blindly keep old constants if they create DoS or throughput issues.

### 107.3. Stealth and wallet extensions
- stealth crypto crate;
- sender/receiver/ECDH/view tags;
- stealth account and UTXO handler;
- wallet scanning and progress;
- stealth transaction tests.

Decision: preserve source and history, but disable Schnorr-based stealth spend for PQ-protected first mainnet unless a separate PQ-safe construction passes independent review.

### 107.4. Wallet master/delegation
- ML-DSA master account;
- delegation metadata and signing;
- restore/fuzz corpus;
- wallet state migration tests.

Decision: preserve code. Determine whether it is needed for the simple PQ spend account. Do not confuse master anchor metadata with a spendable ML-DSA UTXO.

### 107.5. Network and testnet
- address alias/prefix experiments;
- devnet parameter overrides;
- miner agent;
- controller and Compose;
- network scripts.

Decision: preserve test tooling but ensure it cannot masquerade as mainnet qualification. Remove hard-coded test keys and public deployment assumptions.

### 107.6. Stratum and bridge
- bridge integration;
- miner agent Stratum support;
- Qaspa config/address adaptations.

Decision: preserve bridge work; separate test miner from production candidate. Port upstream bridge security fixes and qualify real hardware.

### 107.7. Services restored by PR #17
- explorer/API/indexer/socket/pool/faucet source snapshots;
- original upstream provenance bundles;
- component licenses and workflows.

Decision: preserve exact source/provenance. Audit actual service contracts after core RPC/network changes. Do not copy source from old local repos over the restored monorepo without diff/recovery review.

## 108. Exact upstream feature dependency questions that must be answered

For every upstream changeset with multiple related commits, answer:
1. Is this a bug fix or a new protocol feature?
2. Does it change consensus acceptance?
3. Does it alter transaction ID or sighash?
4. Does it add persisted fields or DB schema?
5. Does it require a new network protocol version?
6. Does it depend on Toccata activation?
7. Does it alter script resource pricing?
8. Does it alter wallet construction or only serialization?
9. Does it introduce a new RPC consumer?
10. Can it be safely ported before/without its related feature bundle?
11. What is the old Qaspa behavior?
12. What exact test proves the chosen behavior?

If any answer is unknown for a consensus/PQ/state change, decision remains REVIEW-REQUIRED.

## 109. Corrected migration scope: "full sync" versus "full feature activation"

The term **full sync** in this plan means:
- every one of the 172 upstream commits is accounted for;
- every upstream file change is reviewed;
- every necessary security/correctness/maintenance change is ported or adapted;
- every feature that is intentionally not adopted has a recorded rationale and future compatibility note;
- all 197 Qaspa-side commits are accounted for and necessary Qaspa behavior preserved.

It does **not** mean:
- activating all 172 commits' features;
- importing Toccata mainnet activation;
- enabling all covenant opcodes;
- adopting every experimental SDK/lowio/no_std feature;
- discarding Qaspa-side protocol changes;
- claiming parity merely because histories merge.

A commit marked SKIP-MVP still counts as reviewed and resolved. No commit may be silently ignored.

## 110. Additional ten adversarial checks after commit and patch review

1. **Ancestry check:** 172/197 compare counts are not subtracted to infer fork-only changes; merge parents are accounted separately.
2. **File cap check:** 300 returned file entries are not treated as complete; local Git diff remains mandatory.
3. **Toccata check:** no mainnet activation score is copied automatically.
4. **Covenant bundle check:** transaction, UTXO, PSKT, RPC, WASM and storage fields are treated coherently.
5. **Txid check:** transaction v1 hashing is versioned and cannot silently alter existing Qaspa transaction IDs.
6. **Mass check:** multidimensional compute/transient/storage accounting is reconciled with ML-DSA signature/key sizes and verify CPU.
7. **Script-version check:** unknown-version behavior is a consensus policy, not a generic parser cleanup.
8. **DB check:** metadata version changes are adapted to Qaspa schema and recovery.
9. **Qaspa preservation check:** ML-DSA, stealth, bridge, wallet, testnet and restored services have explicit decisions.
10. **MVP boundary check:** defer unsafe or nonessential product features without deleting their history or allowing them to bypass PQ policy.



## 111. Final ten-pass adversarial review after integrating PR #16 and full commit inventory

These passes review the new sections 86–110 and the complete document as a migration plan. They do not claim that every upstream patch has already been semantically reviewed or that runtime migration is complete.

| Pass | Adversarial question | Result / correction |
|---|---|---|
| 1. Evidence provenance | Are PR #16 findings mixed up with current HEAD or treated as merged? | PR #16 is closed unmerged and based on older core SHA; its claims are historical evidence. PR #20 provides the current-master audit refresh and a concrete API security fix. PR #17 service restoration is separately acknowledged as merged. |
| 2. Commit counts | Are 172 and 197 incorrectly treated as unique feature counts or subtracted? | Corrected: complete compare commit lists are 172 upstream and 197 Qaspa-side; both contain merge ancestry. No subtraction is used to infer Qaspa-side commits. |
| 3. File completeness | Is the 300-file Compare response treated as complete? | Explicitly rejected. Full local Git diff and per-commit parent analysis remain mandatory before implementation. |
| 4. Upstream feature semantics | Are all current upstream consensus changes assumed to be generic maintenance? | Toccata/covenant/SeqCommit/SMT/tx v1/multidimensional mass is separated as a coherent consensus migration track. |
| 5. Activation safety | Could upstream mainnet Toccata activation be copied to Qaspa? | Explicitly forbidden. Upstream DAA activation score is recorded only as evidence; Qaspa needs its own protocol decision. |
| 6. PQ monetary path | Does the plan still assume direct ML-DSA coinbase payout works? | No. The 150-byte vs ~1,316-byte conflict is a P0 design gate. Coinbase-to-CLI PQ spend must be proven end-to-end. |
| 7. Wallet correctness | Is a displayed ML-DSA master address mistaken for a spendable PQ wallet? | Corrected. Master/delegation account, normal PQ spend account, signer routing, fee/mass/dust, backup and restore are distinct tasks. |
| 8. Test validity | Could a smoke test, ignored test or missing binary yield false PASS? | Explicit no-skip test rules, strict peer/txid/UTXO assertions and actual CLI wallet use are specified. |
| 9. Mining/security | Is Stratum bridge treated as a pool or proof of 51% security? | Separated bridge, real ASIC qualification, pool accounting and hashpower risk. |
| 10. MVP scope | Does "full sync" accidentally force all Toccata/privacy/UI/pool features into launch? | Corrected: every commit is reviewed, but only required technical changes are activated; unsafe stealth and nonessential UI/pool features are deferred without deleting their history. |

### Final corrections made during these passes

- Clarified that the 172/197 inventories are commit histories, not a complete file-level semantic audit.
- Added the complete commit tables from the exact compare refs.
- Added the separate Toccata consensus decision track and its dependency bundle.
- Added the exact CLI signer/fee/mass/coinbase acceptance path.
- Added a strict no-false-PASS E2E plan.
- Added the local ignored `repos/` recovery sequence.
- Added security review of test-only keys, Docker socket and development credentials.
- Added quantitative kHeavyHash/hashpower go/no-go decision.
- Kept the document-only PR separate from runtime implementation and mainnet release.

### What is now sufficiently specified, and what still requires evidence

The migration **procedure** is specified in detail. The following are intentionally not guessed and must be produced during implementation/audit:
- complete local file-level diff beyond GitHub's 300-file preview (the exact tracked-blob tree delta is now available in `docs/plans/sync-inventory/`; local Git is still needed for textual diff, rename detection and semantic review);
- patch-level classification for all 172 upstream and 197 Qaspa-side commits;
- exact final NetworkType/NetworkId representation;
- selected ML-DSA parameter set;
- formal PQ coinbase output format;
- Toccata adoption strategy;
- recovery outcome for ignored local repositories;
- real ASIC qualification;
- independent cryptographic/consensus review.

These are not missing plan sections; they are technical decisions and source/test evidence that cannot be honestly fabricated in a document. The implementation must not cross the corresponding gates until they are resolved.


## 112. Pre-implementation decision briefs with recommended MVP defaults

This section turns the remaining open questions into bounded decisions. Recommendations are defaults for owner review, not silently approved protocol changes. The implementation team should not invent these decisions while resolving merge conflicts.

### DEC-01 — Qaspa chain identity

**Recommendation:** introduce an explicit Qaspa chain identity and address prefix, with a stable serialization representation and unique genesis. Do not represent Qaspa mainnet as Kaspa `NetworkType::Mainnet` plus a display-name override.

**Why:** current source maps Mainnet to Kaspa prefix, ports, DNS and genesis. A label-only change leaves cross-network ambiguity.

**Alternatives:**
- Dedicated Qaspa NetworkType variant: clearest semantics, but touches enum serialization and all consumers.
- Separate chain ID layered over generic network types: potentially less invasive, but must still be present in handshake, wallet, address and RPC contexts.

**Acceptance:** complete consumer map, explicit serialized ID, cross-network negative tests, all clients/services report same genesis and network.

### DEC-02 — ML-DSA parameter set

**Recommendation:** benchmark ML-DSA-65 and ML-DSA-44 before freeze; default to ML-DSA-65 if the measured block propagation, validation CPU, storage and fee model remain within agreed MVP limits. Use ML-DSA-44 only with an explicit category-2 risk/performance decision.

**Why:** ML-DSA-65 offers a higher NIST security category but increases key/signature sizes. The chain is explicitly positioned around PQ security, so the choice should not be made only to reduce transaction size.

**Required benchmark corpus:** actual signed transactions, 1/10/100/1000 PQ tx block mixes, multiple inputs, verify throughput, p50/p95 propagation, mempool memory, fee/mass and block capacity.

**Acceptance:** one parameter set fixed in script/address format and genesis manifest; no ambiguous mixed-level spend encoding.

### DEC-03 — PQ coinbase payout format

**Recommendation:** evaluate a canonical compact script-hash/commitment output whose revealed redeem/spend script enforces ML-DSA and binds the exact parameter set/script version. Prefer the smallest construction that can be proven with existing script primitives; do not introduce a master/delegation registry unless script-hash cannot meet the required recovery/rotation policy.

**Why:** direct ML-DSA script is about 1,316 bytes while current coinbase miner script limit is 150 bytes. Simply increasing the limit expands coinbase and resource surfaces.

**Alternatives:**
- direct expanded script: easiest conceptual spend, highest coinbase/resource impact;
- script hash of canonical PQ redeem script: compact coinbase, key/script revealed at spend; must verify existing P2SH semantics support ML-DSA;
- registered master/anchor: compact and supports rotation, but adds state, registration and revocation complexity.

**Acceptance:** mine real block to the selected output; maturity; CLI UTXO discovery; ML-DSA spend; multi-node confirmation; backup/restore and second spend. No faucet substitution.

### DEC-04 — Toccata and covenant migration

**Recommendation:** synchronize the upstream technical foundation and generic correctness fixes, but handle Toccata as a dedicated Qaspa consensus upgrade track. Preserve pre-Toccata behavior until the full feature bundle is reviewed; port the new code in a way that keeps Qaspa activation explicit and deterministic. Do not cherry-pick covenant/SeqCommit/SMT files piecemeal.

**Why:** current upstream mainnet has Toccata active and changes transaction fields, txid, mass, script resource meters, UTXO, pruning, IBD, wallet and RPC. Qaspa does not currently expose the same activation model. This is a protocol migration, not just maintenance.

**Acceptance:** complete feature dependency graph, pre/post activation vectors, Qaspa-specific activation policy, txid/sighash/mass vectors, storage migration and independent consensus review.

### DEC-05 — Stealth in first PQ mainnet

**Recommendation:** disable stealth output creation/spending in the first PQ-protected mainnet. Preserve source and test history. Re-enable only after a separately specified PQ-safe discovery and spend construction receives independent review.

**Why:** current ECDH and Schnorr spend are not PQ-safe and cannot coexist with a claim that all spendable funds are protected by ML-DSA.

**Acceptance for re-enable:** threat model, PQ key agreement, ML-DSA spend, metadata analysis, wallet recovery, performance benchmarks and multi-node tests.

### DEC-06 — Mining/pool scope

**Recommendation:** qualify the existing Stratum Bridge for solo mining first. Do not promise pooled proportional payouts until `repos/qaspa-pool` is recovered, reviewed and passes accounting/restart/payout tests.

**Why:** bridge, test miner agent and pool accounting are different systems. The local pool source may exist under ignored `repos/`; recover it before recreating anything.

**Acceptance:** actual ASIC/miner client -> bridge -> accepted Qaspa block -> PQ reward -> maturity -> CLI spend. Pool acceptance additionally requires durable share ledger, vardiff, stale/duplicate handling and payout reconciliation.

### DEC-07 — kHeavyHash security

**Recommendation:** retain kHeavyHash only if ASIC compatibility remains a hard requirement and the owner explicitly accepts the early hashpower concentration risk. No code or fair-launch policy can eliminate the 51% risk of a small network sharing the algorithm.

**Acceptance:** independent hashrate/attack-cost assessment, operator distribution plan, confirmation/exchange exposure policy and explicit launch go/no-go. If unacceptable, delay mainnet or design a separate PoW/merge-mining project.

### DEC-08 — Explorer scope

**Recommendation:** first release uses minimal read-only block/transaction/network status. Recover local explorer repositories first; do not recreate or copy GPL components without license review. Do not expose stealth scan metadata.

**Acceptance:** Qaspa network identity, reorg/resync, read-only API and privacy review.

### DEC-09 — Public testnet duration

**Recommendation:** no arbitrary multi-month public testnet requirement, but require a closed multi-node qualification and short controlled public observation before mainnet unless the owner explicitly accepts the residual risk.

**Acceptance:** private testnet monetary E2E, ASIC E2E, restart/IBD, independent review and documented risk acceptance. A smoke test cannot substitute.

### DEC-10 — Release policy

**Recommendation:** no mainnet release until every P0 gate passes and all remaining risks are explicitly accepted by the owner. A successful upstream merge or green compile is not release approval.

### 112.11. Preliminary scored options for the three highest-impact owner decisions

These are engineering estimates to make the choices comparable, not measurements or approved decisions. LOC includes implementation and focused regression tests, excludes broad refactors, and has at least ±50% uncertainty until all 141 overlaps and the remaining commit patches are reviewed. Reliability is the expected result only after the listed acceptance gates pass; confidence reflects current source evidence, not certainty.

| Decision / option | Estimated LOC | Complexity /10 | Reliability /10 after gates | Confidence /10 now | Trade-off |
|---|---:|---:|---:|---:|---|
| **DEC-01 A. Dedicated Qaspa NetworkType plus immutable chain ID** | 450–800 | 8 | 9 | 7 | Clear network semantics across ports, HRP, genesis, P2P handshake, wallet and RPC; broad consumer updates but least ambiguity |
| **DEC-01 B. Chain-ID overlay on generic Kaspa NetworkType** | 300–550 | 7 | 8 | 6 | Smaller initial diff, but every address/handshake/RPC/storage consumer must remember the extra chain ID; risk of silent fallback to generic Mainnet/Testnet |
| **DEC-01 C. Separate forked node/network implementation** | 1,200–2,500 | 10 | 7 | 4 | Strong isolation but duplicates upstream maintenance and raises long-term merge cost; not justified by current inventory |
| **DEC-02 A. ML-DSA-65 only** | 250–500 | 8 | 9 | 5 | Higher NIST category; larger witness and higher verify/storage/network cost. Needs measured block/mempool/ASIC-adjacent hardware budgets |
| **DEC-02 B. ML-DSA-44 only** | 200–400 | 7 | 8 | 5 | Smaller witness and lower resource cost; accepts category-2 security trade-off for a chain whose core value proposition is PQ security |
| **DEC-02 C. Dual ML-DSA-44/65 from Genesis** | 500–900 | 9 | 7 | 4 | More wallet/ScriptClass/address/fee/mass vectors and mixed-level policy; expands consensus surface without a demonstrated MVP need |
| **DEC-03 A. Compact key-hash commitment to canonical ML-DSA redeem script** | 450–900 | 8 | 8 | 6 | Fits the 150-byte coinbase output limit, but requires collision-free opcode/script version, class-aware 4,000-byte mempool cap, stealth-only policy update, typed signer and wallet restore E2E |
| **DEC-03 B. Direct expanded ML-DSA script in coinbase** | 150–300 | 7 | 5 | 4 | Simpler spend semantics but exceeds the current 150-byte coinbase miner-script limit and increases block/resource pressure; changing the limit is not yet justified |
| **DEC-03 C. Registered master/anchor state** | 1,000–1,800 | 10 | 7 | 4 | Supports rotation/revocation but adds persistent state, registration, RPC, indexing and recovery; unnecessary unless compact script-hash cannot satisfy key lifecycle requirements |

### Preliminary recommendation (not owner approval)

- **DEC-01:** prefer A, with the chain ID carried explicitly in handshake and serialized client/wallet context. B is acceptable only if a consumer audit proves no generic-network fallback remains.
- **DEC-02:** do not freeze until a reproducible ML-DSA-44/65 benchmark corpus is run on minimum supported hardware. If both fit the agreed CPU/propagation budget, prefer ML-DSA-65; otherwise the owner must explicitly accept ML-DSA-44's category trade-off. Do not launch dual-level consensus without a concrete compatibility need.
- **DEC-03:** keep A as the leading candidate, but do not freeze until the `0xc0`/`0xc4` opcode conflicts, 2,500-byte whole-scriptSig mempool cap, default stealth-only input/output policy, signer gap and coinbase-to-spend E2E are resolved. A is not currently relay-qualified.

These scores must be re-estimated after the implementation campaign completes the 369-commit semantic ledger and 141-path overlap review. Do not use the numbers as substitutes for owner approval, independent cryptographic review or measured test results.

## 113. Pre-implementation readiness gate

The plan is ready to guide implementation only after the following evidence is attached to the implementation kickoff:

| Required artifact | Responsible work package | Must exist before |
|---|---|---|
| Current Qaspa/upstream refs + verified recovery bundles | WP-00 | Any destructive/integration operation |
| Complete local file diff and parent graph | WP-01 | Finalizing change classification |
| 172/197 commit decision ledger, corrected by patch review | WP-01 | Consensus/security port |
| Qaspa network identity design and consumer map | WP-03 | Network code changes |
| Toccata dependency map and adoption decision | WP-05 | Consensus integration |
| ML-DSA parameter decision | WP-06 | PQ output format freeze |
| PQ coinbase format spec | WP-06/WP-11 | Genesis freeze |
| Wallet signer/fee/mass call graph | WP-10 | CLI PQ spend implementation |
| Stealth MVP disable/re-enable policy | WP-10 | Mainnet wallet feature gate |
| kHeavyHash attack-cost/launch decision | WP-11 | Mainnet go/no-go |
| Local ignored repos recovery report | WP-12 | Pool/explorer scope decision |
| Strict no-skip monetary E2E design | WP-13 | Calling E2E gate PASS |
| CI coverage/gap plan | WP-13 | Final PR ready-for-review |
| Independent consensus/PQ review plan | WP-14 | Merge-ready |
| Owner-approved residual risk register | WP-14 | Mainnet release |

### Readiness rule

- If an artifact is missing, the related phase remains not-ready.
- Other independent phases continue.
- Do not convert an unknown into an assumed default.
- The implementation kickoff should begin with WP-00/WP-01 and the decision briefs, not a blind merge.
- The owner should only be asked to approve bounded choices after the technical evidence is assembled.



## 114. Final ten-pass review of decision briefs and implementation readiness

1. **No silent owner decisions:** every protocol choice is presented as a recommendation with alternatives and acceptance evidence; none is silently treated as approved.
2. **Network identity:** recommended chain identity is independent of Kaspa and includes serialization and all clients, not merely a string/prefix change.
3. **PQ parameter choice:** ML-DSA-44/65 is not guessed; performance/security tradeoff is tied to measured corpus and protocol freeze.
4. **Coinbase payout:** no direct oversized script assumption; compact commitment is only a candidate until script semantics and end-to-end spend are proven.
5. **Toccata:** generic security fixes are separated from the coherent consensus feature bundle; no Toccata activation is copied.
6. **Stealth:** unsafe Schnorr spend is excluded from PQ-protected MVP without deleting the future implementation.
7. **Mining:** bridge, ASIC, pool and hashpower risk are separate acceptance decisions; no implied production pool.
8. **Local repositories:** ignored `repos/` is a recovery target, not assumed absent or recreated over.
9. **Testing:** strict no-skip coinbase-to-CLI-to-CLI spend and restore is the monetary gate; smoke, ignored/skipped and image-build-only jobs cannot pass it.
10. **Scope:** the plan remains one migration campaign with no requirement to implement future privacy, Flutter, pool accounting or all covenant product features.

### Result

The document now gives:
- exact commit inventories for both compared histories;
- source-backed MVP blockers;
- explicit consensus/Toccata strategy options;
- bounded recommended defaults for unresolved protocol decisions;
- exact artifacts required before each phase;
- clear conditions under which implementation may safely proceed.

No runtime code or protocol decision has been changed by this documentation PR.


## 115. Complete recursive Git-tree file inventory — replaces the capped Compare file list

### 115.1. Exact refs and integrity

The earlier plan correctly identified that GitHub Compare's `files` array is capped at 300 entries. That limitation has now been bypassed for path inventory by fetching the complete recursive Git trees for the exact common base and both heads.

| Tree | Repository | Commit | Tracked blobs | API truncated |
|---|---|---|---:|---|
| Common base | `kaspanet/rusty-kaspa` | `3be6630fea6eccc87c906b632f3cd1ec2152907a` | 1,212 | false |
| Upstream head | `kaspanet/rusty-kaspa` | `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` | 1,349 | false |
| Qaspa head | `qaspa-org/qaspa` | `d32b0316c63b20b87f9bd3341f498c777317cc72` | 3,459 | false |

Comparison uses only Git tree entries with `type=blob`; directories are excluded. Each path is compared by blob SHA against the common-base tree. This yields a complete tracked-file path/status inventory for these refs.

### 115.2. Exact results

<badge color="success">Complete tree path inventory</badge>

| Delta | Added | Modified | Deleted | Total changed paths |
|---|---:|---:|---:|---:|
| Upstream vs common base | 168 | 470 | 31 | **669** |
| Qaspa vs common base | 2,247 | 228 | 0 | **2,475** |
| Same path changed on both sides | — | — | — | **141** |

The 141 same-path set contains:
- 139 paths modified by both upstream and Qaspa;
- 2 paths deleted upstream but modified by Qaspa:
  - `indexes/utxoindex/src/core/api/mod.rs`;
  - `indexes/utxoindex/src/stores/indexed_utxos.rs`.

This is a much more accurate conflict-risk queue than the previous rough 36-path estimate. It is a **same-path overlap set**, not a count of textual merge conflicts. Some paths may merge cleanly; others may have semantic/API/consensus incompatibilities even if the textual diff is small.

### 115.3. Complete manifests committed with this plan

The following machine-readable manifests are included in this PR:

- `docs/plans/sync-inventory/README.md` — refs, methodology, counts and limitations.
- `docs/plans/sync-inventory/upstream-changed-paths.tsv` — all 669 upstream changed paths with status and base/head blob SHAs.
- `docs/plans/sync-inventory/qaspa-changed-paths.tsv` — all 2,475 Qaspa changed paths, including restored services, with status and base/head blob SHAs.
- `docs/plans/sync-inventory/overlap-paths.tsv` — all 141 same-path overlaps, both side statuses and three blob SHAs.

These are immutable snapshot manifests for the exact refs above. Rebuild them if either head moves. The manifest includes tracked generated files if present; classify generated/vendor/cache artifacts separately rather than assuming all entries are hand-written source.

### 115.4. Overlap distribution by top-level component

| Top-level path | Same-path overlaps |
|---|---:|
| wallet | 39 |
| rpc | 28 |
| consensus | 15 |
| crypto | 11 |
| indexes | 7 |
| testing | 7 |
| mining | 5 |
| docker | 4 |
| notify | 4 |
| wasm | 4 |
| cli | 3 |
| kaspad | 2 |
| rothschild | 2 |
| .cargo | 1 |
| .github | 1 |
| Cargo.lock | 1 |
| Cargo.toml | 1 |
| check | 1 |
| clippy.toml | 1 |
| components | 1 |
| database | 1 |
| math | 1 |
| protocol | 1 |
| **Total** | **141** |

### 115.5. Migration priority for the 141 overlap set

Use the manifest as the authoritative path list. Initial order:

1. **P0 consensus/script/network:** `consensus/**`, `crypto/txscript/**`, `crypto/addresses/**`, `indexes/utxoindex/**`, `mining/**`, `protocol/**`. Compare exact types, serialization, script rules, UTXO/mempool semantics and consensus activation.
2. **P0 wallet/PQ:** `wallet/core/**`, `wallet/keys/**`, `wallet/native/**`, `cli/**`. Protect ML-DSA account/signing, wallet persistence, fee/mass and backup/restore while taking upstream wallet fixes.
3. **P1 RPC/client compatibility:** `rpc/**`, `wasm/**`, `notify/**`, `components/**`, `rothschild/**`. Keep wire/API compatibility and adapt new fields deliberately.
4. **P1 build/release/tooling:** `Cargo.toml`, `Cargo.lock`, `check`, `clippy.toml`, `.cargo/**`, `.github/**`, `docker/**`. Reconcile toolchain/dependency/security changes without erasing Qaspa-specific features.
5. **P2 test-only and benchmark files:** inspect whether tests/benchmarks encode changed protocol semantics; retain Qaspa-specific regression coverage.

### 115.6. Required per-path review record

For each row in `overlap-paths.tsv`, implementation ledger must record:
- upstream blob SHA and Qaspa blob SHA;
- full textual diff from common base on both sides;
- relevant upstream commit(s) and Qaspa commit(s);
- semantic behavior change;
- consensus/wire/storage/wallet/security classification;
- decision: PORT / ADAPT / KEEP-QASPA / REPLACE / SKIP-MVP / REVIEW-REQUIRED;
- exact tests proving the selected behavior;
- reviewer and evidence links.

Do not infer the responsible commit from path alone: one path may have multiple commits on each side. Use per-commit file lists and all merge parents to map commits to paths.

### 115.7. Corrected confidence statement

The path inventory is now complete for tracked blobs at the specified refs. Remaining uncertainty is no longer "we don't know which files changed"; it is the harder work:
- textual diff and semantic review for all 669 upstream path changes;
- preservation/replacement review for all 2,475 Qaspa path changes;
- detailed reconciliation of the 141 same-path overlaps;
- rename detection and cross-path API/dependency interactions;
- current-source revalidation if either branch advances.

This materially increases confidence in the *scope inventory*, but it does not yet prove that a migration implementation is conflict-free or consensus-safe.


### 115.8. Qaspa-side change distribution

The 2,475 Qaspa changed paths are not all core Rust changes. The tree delta is heavily affected by restored and retained product work:

| Top-level path | Changed tracked files |
|---|---:|
| services | 1,447 |
| wallet | 465 |
| testnet | 304 |
| docs | 54 |
| crypto | 45 |
| rpc | 38 |
| consensus | 19 |
| cli | 17 |
| testing | 12 |
| indexes | 10 |
| notify | 10 |
| wasm | 9 |
| .github | 8 |
| mining | 5 |
| docker | 4 |
| tests | 2 |
| components | 2 |
| kaspad | 2 |
| rothschild | 2 |
| remaining root/tooling paths | 20 |

This distribution matters for scope:
- The 1,447 `services/**` files include the service restoration from PR #17 and must not be accidentally replaced by a core upstream sync.
- The 465 `wallet/**` paths include Flutter and Rust wallet work; the MVP can defer Flutter runtime work but must preserve its source/history and isolate its API compatibility.
- The 304 `testnet/**` paths include orchestration and devnet tooling; these are not proof of production network readiness.
- The 45 `crypto/**` and 19 `consensus/**` paths are small by count but high-risk by semantics. File count is not a proxy for consensus importance.

The complete Qaspa path set is in `qaspa-changed-paths.tsv`; do not reduce preservation review to the top-level counts.

### 115.9. Inventory completeness versus semantic completion

The three recursive tree responses are complete for the stated refs and were not truncated. Therefore the following are now complete:
- tracked blob counts at base/upstream/Qaspa heads;
- added/modified/deleted path sets on both sides;
- exact same-path overlap set;
- old/new blob SHA for each path.

The following are still work products for the implementation campaign, not implied by tree inventory:
- textual unified diffs for every path;
- rename/copy detection;
- mapping every path to every introducing commit (including merge parents);
- classification of generated, vendored, fixture and build artifacts;
- API/behavioral dependency graph across different paths;
- semantic decision and regression evidence for each change.

Do not describe the 141-path overlap list as "141 merge conflicts"; it is the complete same-path reconciliation queue. Conversely, do not assume the other 528 upstream paths outside that overlap are independent: cross-path type, API, serialization, activation and dependency changes still require review.


## 116. Deep review of the two highest-risk UTXO-index path divergences

The complete overlap manifest exposed two paths that upstream deletes while Qaspa modifies. A direct source comparison shows this is a real module/API/storage evolution, not a cosmetic rename.

### 116.1. `indexes/utxoindex/src/core/api/mod.rs` → upstream `indexes/utxoindex/src/core/api.rs`

Qaspa at `d32b0316` exposes:
- `get_utxos_by_script_public_keys`;
- `get_balance_by_script_public_keys`;
- `get_all_outpoints`;
- `get_utxos_by_script_version(version, cursor_key, limit)`;
- `get_utxo_index_tips`;
- `is_synced`, `update`, `resync`.

Upstream at `68cf8a51` reorganizes the module and exposes, in addition:
- `get_utxos_from_script_public_keys_by_daa_score_page(...)`;
- `get_utxos_by_covenant_ids_page(...)`;
- `UtxoPageCursor`;
- `CovenantUtxoPageCursor`;
- `OrderedUtxoEntriesPage`;
- `OrderedCovenantUtxoEntriesPage`.

It no longer exposes Qaspa's `get_utxos_by_script_version` API in this trait. This matters because Qaspa exposes a script-version query in its UTXO-index API. However, the native wallet scanner inspected in `wallet/core/src/utxo/scan.rs` calls `get_utxos_by_addresses`; this source inspection does not establish that the core CLI PQ wallet depends on `get_utxos_by_script_version`. The upstream pagination APIs are not drop-in replacements: DAA-score range/cursor and covenant ID filtering have different semantics.

**Required ADAPT design:**
1. Keep the upstream paginated DAA-score API for scalable UTXO discovery, and retain the address-based RPC path used by the current native wallet scanner.
2. Preserve a Qaspa-compatible script-version query only if the repository-wide consumer inventory proves current RPC, service, explorer or external SDK callers depend on it; do not describe it as a core CLI PQ wallet dependency without a call-site.
3. Do not remove the script-version API until all current external service/RPC/SDK consumers are inventoried and migrated. The core native wallet scanner currently uses address-based UTXO retrieval; its PQ account integration still needs its own end-to-end proof.
4. Keep covenant ID pagination only if the Toccata/covenant bundle is adopted; do not expose a partial covenant API against a pre-Toccata consensus.
5. Add RPC/SDK compatibility tests for page ordering, cursor resume, duplicate-free continuation, empty filters and limit/budget semantics.

### 116.2. `indexes/utxoindex/src/stores/indexed_utxos.rs` → upstream `indexes/utxoindex/src/stores.rs` + store modules

Qaspa has a monolithic `indexed_utxos.rs` implementation with:
- script-public-key buckets;
- transaction-outpoint keys;
- full-access keys;
- reader/writer traits;
- `DbUtxoSetByScriptPublicKeyStore`;
- persisted index state and key serialization.

Upstream has split the storage implementation into separate modules, including:
- `stores/covenant_ids.rs`;
- `stores/db_metadata.rs`;
- `stores/script_public_keys.rs`;
- `stores/store_manager.rs`;
- `stores/supply.rs`;
- `stores/tips.rs`.

Upstream `UtxoIndex::new` also adds a `covenant_index` feature flag and conditionally calls `migrate_covenant_index()`. This means the new store structure introduces an explicit index migration path, not merely a source-file move.

### 116.3. Required storage compatibility analysis

Before adopting the upstream UTXO index:
- compare every persisted key prefix and encoded key layout;
- compare value serialization, version markers and metadata;
- compare script bucket encoding and outpoint ordering;
- identify whether existing Qaspa DBs can be opened without rewrite;
- identify whether a one-time resync is required and whether it is safe/acceptable;
- preserve Qaspa script-version query semantics only if the consumer inventory finds current RPC/service/SDK dependencies; keep the native wallet's address-based UTXO retrieval path working;
- gate covenant index creation on the selected consensus mode;
- prove interrupted migration can resume or fail closed without corrupting the existing DB;
- prove rollback behavior: new DB writes must not make an old binary silently misread the store.

### 116.4. Required regression/E2E cases

1. Open an existing Qaspa UTXO index database created before the sync.
2. Verify circulating supply, tips and script-public-key balances.
3. If the script-version query remains supported, compare its complete result and ordering against the pre-sync behavior as an API compatibility test.
4. Query the same set using DAA-score pagination; verify no omission/duplication across cursor boundaries.
5. Restart during or after resync and verify deterministic recovery.
6. Apply add/remove UTXO diffs across a reorg and verify all indexes agree.
7. If covenant support is enabled, migrate covenant index from a legacy DB and verify all covenant-ID pages.
8. If covenant support is deferred, ensure no partially initialized covenant index or new covenant RPC leaks into the MVP.
9. Verify restored services/indexer consumers still receive the expected UTXO update notifications.
10. Verify the native PQ wallet discovers a matured coinbase output through its actual address-based UTXO retrieval path and spends it after the index migration.

**Disposition:** `ADAPT`, not blind file replacement. These two paths are P0/P1 depending on whether the UTXO index is enabled for the CLI MVP. The native PQ wallet's UTXO discovery must be proven through its address-based RPC path; script-version API compatibility is P1 only if current external consumers are found.


## 117. Deep source comparison: Qaspa mass model, upstream Toccata mass model and network identity

This section records exact source-level differences from the same-path files at the audited refs. It supersedes any earlier implication that the mass model can be carried forward by changing one coefficient.

### 117.1. NetworkType is still not Qaspa-specific on either side

Both Qaspa `consensus/core/src/network.rs` at `d32b0316` and upstream at `68cf8a51` define the same four `NetworkType` variants:
- `Mainnet`;
- `Testnet`;
- `Devnet`;
- `Simnet`.

Both map Mainnet to `Prefix::Mainnet`, use the same default RPC/Borsh/JSON-RPC port family, and both NetworkId parsing errors expect the `kaspa` prefix. Neither source defines `NetworkType::Qaspa`.

Qaspa additionally maps `Prefix::StealthMainnet` to `NetworkType::Mainnet` and `Prefix::StealthTestnet` to `NetworkType::Testnet`; upstream's corresponding match maps only the ordinary prefixes. That Qaspa-specific alias behavior must be preserved or deliberately redesigned; it must not be mistaken for an independent Qaspa chain identity.

**Implication:** the independent Qaspa NetworkType/NetworkId/prefix work is a new protocol/API design, not a change already present in current upstream. Do not solve it by inheriting upstream's four-variant enum unchanged or by changing only the address HRP.

### 117.2. Params are structurally divergent

Qaspa `consensus/core/src/config/params.rs` has:
- `mldsa_master_activation` in OverrideParams and Params;
- `mldsa_master_enabled()`;
- ML-DSA activation always enabled in the current network parameter presets;
- `mass_per_script_pub_key_byte = 2`;
- `max_block_mass = 2,000,000`;
- comments explaining the ML-DSA public-key size/throughput rationale;
- `coinbase_payload_script_public_key_max_len = 150`.

Upstream `params.rs` has:
- `toccata_activation` and corresponding validation;
- no Qaspa ML-DSA master activation field;
- `mass_per_script_pub_key_byte = 10` in the inspected mainnet preset;
- a different block-mass-limits model rather than Qaspa's direct `max_block_mass` field;
- the same inspected `coinbase_payload_script_public_key_max_len = 150`.

**Implication:** copying upstream Params wholesale would erase Qaspa's ML-DSA activation and its selected mass coefficients, while retaining upstream activation semantics that are not automatically valid for Qaspa. Conversely, keeping the Qaspa struct unchanged would omit upstream Toccata activation and resource-limit model. This requires an explicit merged parameter schema and a per-field decision ledger.

### 117.3. Qaspa mass model versus upstream

Qaspa `consensus/core/src/mass/mod.rs` at the inspected ref:
- defines `NonContextualMasses { compute_mass, transient_mass }`;
- defines `ContextualMasses { storage_mass }`;
- combines them through `Mass = (NonContextualMasses, ContextualMasses)`;
- `MassCalculator::new` accepts `mass_per_tx_byte`, `mass_per_script_pub_key_byte`, `mass_per_sig_op`, and `storage_mass_parameter`;
- has a dedicated `test_mldsa_transaction_mass` test using a 1,316-byte script and a 2,424-byte signature script;
- that test asserts a compute-mass upper bound and derives a theoretical transaction-per-block estimate using Qaspa's 2,000,000 max block mass.

Upstream `mass/mod.rs`:
- retains compute, transient and storage concepts but adds `BlockMassLimits`, `BlockLaneLimits`, `MassCofactors` and a richer `Mass` aggregation;
- adds covenant-aware UTXO plurality (`utxo_plurality(spk, has_covenant_id)`);
- has script-mass calculation integrated into compute mass;
- changes `MassCalculator::new` parameters and no longer accepts Qaspa's explicit `mass_per_sig_op` argument in the same way;
- includes resource pricing/limit semantics that are connected to Toccata.

The two models are not equivalent. A mechanical merge can:
- drop or misprice ML-DSA signature work;
- change compute/transient/storage admission outcomes;
- underprice signature verification or allow resource exhaustion;
- change per-block capacity assumptions;
- mismatch wallet fee estimation and mempool policy;
- break covenant/UTXO plurality assumptions.

### 117.4. Required merged mass model

Before adopting upstream mass:
1. Define the Qaspa PQ script/signature cost in upstream's resource-meter model, including ML-DSA verify CPU and serialized size.
2. Define whether Qaspa retains a distinct signature-op cost, maps it to script compute cost, or introduces a versioned PQ cost component. Do not simply delete `mass_per_sig_op`.
3. Map Qaspa compute/transient/storage semantics to upstream `Mass`, `MassCofactors`, block mass limits and lane limits.
4. Prove block template selection, mempool admission, consensus validation and wallet fee estimation use compatible costs.
5. Preserve or replace the Qaspa ML-DSA mass benchmark with measured release-build benchmarks, not only a synthetic theoretical ratio.
6. Test mixed blocks containing PQ and legacy transactions if legacy spend types remain valid for any non-PQ/test-only funds.
7. Test maximum-size scripts/signatures, malformed signatures, multiple inputs, multiple outputs, high sig-op counts, transient pressure and storage-heavy UTXOs.
8. Add golden vectors for each mass dimension and compare all nodes on the same transactions.
9. Prove fee/dust/change estimation is conservative relative to the actual serialized signed transaction.
10. Record the exact mass/activation model in the genesis manifest.

### 117.5. Coinbase size remains an independent P0 issue

Both inspected Qaspa and upstream parameter files retain the 150-byte coinbase miner script limit. Qaspa's ML-DSA mass test uses a 1,316-byte public-key script, but a passing mass calculation does not prove the script fits the coinbase payload.

Do not confuse:
- transaction script element limits;
- transaction mass limits;
- coinbase miner script payload limit;
- P2P message/block size;
- wallet fee/dust estimates.

They are separate constraints and require separate tests. The compact PQ payout design in section 91 remains mandatory.

### 117.6. Acceptance criteria for consensus/params/mass merge

- Every Params field has an explicit Qaspa/upstream/proposed value and source.
- Every new/removed field has a migration/serialization/activation decision.
- Qaspa ML-DSA activation behavior is preserved or deliberately replaced by a documented from-genesis policy.
- Upstream Toccata activation is not copied from Kaspa.
- The final mass model has deterministic cross-node vectors and resource benchmarks.
- Coinbase PQ payout is accepted by coinbase serialization and is spendable after maturity.
- CLI estimates are conservative and accepted by mempool.
- Old/new activation boundary and DB restart/resync tests pass.

**Disposition:** `ADAPT` as a coordinated consensus change. The Qaspa ML-DSA mass test is valuable existing evidence to preserve, but it is not a substitute for integrating PQ costs into the upstream resource-meter/block-lane model.


## 118. Confirmed P0 Stratum Bridge remote-memory hardening gap

A direct comparison of the exact current source files found a concrete upstream security fix that is not present in Qaspa's corresponding file.

### Source evidence

- Qaspa: `bridge/src/stratum_listener.rs`, blob `e8cc9f033d46e464f39a44899e6f5843a3933f88`, 902 lines at `d32b0316`.
- Upstream: `bridge/src/stratum_listener.rs`, blob `3990a49c5094a9fca9ed274f1c314a89eeb5b01a`, 935 lines at `68cf8a51`.
- Related upstream commit: `3cef6adaf2c79cfa34704070a49fe10d712b5729` — Stratum input buffer bound against remote memory exhaustion.

Upstream adds:
- `MAX_STRATUM_LINE_BYTES: usize = 64 * 1024`;
- `append_line_data()`, which uses `saturating_add` to reject an append that would exceed the cap without modifying the buffer;
- disconnect/log behavior when an incomplete Stratum line exceeds the limit.

In the inspected Qaspa `spawn_client_listener`, incoming data is appended directly with `line_buffer.push_str(...)` and then split on newline. No equivalent maximum incomplete-line bound was found in that path. A remote Stratum peer can therefore grow an incomplete line buffer without sending a newline, subject to connection timeout/lifecycle constraints.

### Required port

1. Port/adapt the upstream 64 KiB cap and append helper.
2. Ensure cap applies to the incomplete line across fragmented TCP reads, not only a single read chunk.
3. Reject/disconnect before allocating or appending beyond the cap.
4. Preserve valid ASIC JSON-RPC message framing and legitimate maximum payloads.
5. Add tests for exactly-at-limit, one-byte-over-limit, multi-chunk accumulation, missing newline, embedded NUL filtering, invalid UTF-8 behavior and reconnect after disconnect.
6. Add a regression test that proves the buffer length never exceeds the configured maximum.
7. Run the tests against the Qaspa bridge build, not only upstream bridge code.
8. Verify the change does not alter share/job/block semantics or Qaspa payout handling.

**Disposition: P0 PORT/ADAPT.** This is a concrete security maintenance item and should be in the first generic upstream hardening batch. It does not require adopting Toccata consensus.


## 119. Confirmed P0 coinbase-to-mempool invariant gap

A direct comparison of the exact upstream and Qaspa mempool admission source confirms the upstream coinbase rejection is not present in Qaspa's corresponding function.

### Source evidence

- Qaspa: `mining/src/mempool/validate_and_insert_transaction.rs`, blob `a8337b87abf8ecacc47e46196aa8412f9f1dbc9a`, 248 lines at `d32b0316`.
- Upstream: same path, blob `d286938c637aaf67e0be0775a5dfa68b5f607340`, 264 lines at `68cf8a51`.
- Upstream commit: `eb0a856d4e1ef9d884c5997bc43408091f5a5632` — explicitly reject coinbase transactions from mempool.

Upstream has an early admission guard:
```rust
if transaction.tx.is_coinbase() {
    return Err(RuleError::RejectCoinbase(transaction_id));
}
```

No equivalent coinbase check was found in the inspected Qaspa `validate_and_insert_transaction.rs`. This is a concrete behavior delta, not merely a commit-title inference.

### Required port and validation

1. Port/adapt an explicit coinbase rejection at the mempool admission boundary.
2. Preserve valid coinbase inclusion in block context; the rule must not reject a coinbase when validating a candidate block.
3. Add a test that submits a validly serialized coinbase transaction directly to mempool and asserts the exact rejection class.
4. Add a control test that accepts a correctly constructed coinbase in a block.
5. Add tests for malformed coinbase-like transactions and non-coinbase transactions to prevent overbroad matching.
6. Verify RPC submit, P2P transaction relay and local miner/mempool entry points all converge on the same admission guard.
7. Verify reorg handling does not accidentally reinsert a coinbase into mempool.
8. Preserve Qaspa's PQ payout format work: coinbase output construction remains block-only, and coinbase maturity/spending semantics are unchanged.

**Disposition: P0 PORT/ADAPT.** This generic correctness/security invariant is independent of Toccata activation and should be in the first upstream hardening batch.


## 120. Per-commit implementation review ledger

The tree manifests answer "which tracked files changed". The commit inventory answers "which commits exist". To connect those two views during implementation, this PR also adds:

`docs/plans/sync-inventory/commit-review-ledger.tsv`

### 120.1. Contents

- 172 upstream commits from the verified compare range;
- 197 Qaspa-side commits from the verified compare range;
- 369 rows total plus header;
- commit SHA, author date, merge marker, all parent SHAs, preliminary subject category and full subject;
- explicit initial values:
  - `review_status=NOT_REVIEWED`;
  - `disposition=UNDECIDED`;
  - `tests_evidence=NOT_LINKED`;
  - `reviewer=UNASSIGNED`.

The ledger deliberately does not pre-fill a PORT/KEEP/SKIP decision from the commit title. A commit may span multiple subsystems and merge commits must be reviewed with all parents.

### 120.2. Required update protocol

For each row:
1. Open the exact commit patch and every parent relevant to the change.
2. Map its changed files to the tree manifests.
3. Identify behavior/API/consensus/storage/wallet/security changes.
4. Inspect associated tests and whether they actually run.
5. Set `review_status=REVIEWED` only after patch-level inspection.
6. Set one disposition: `PORT`, `ADAPT`, `KEEP_QASPA`, `REPLACE`, `SKIP_MVP`, or `REVIEW_REQUIRED`.
7. Record rationale and evidence links in the detailed implementation decision log.
8. Link the tests that prove the chosen behavior.
9. For merge commits, inspect every parent and avoid double-counting commits already represented in the upstream list.
10. Do not close a work package while any P0/P1 row in its dependency set remains `NOT_REVIEWED` or `UNDECIDED`.

### 120.3. Why two ledgers are necessary

- File ledger catches path-level overlap and preserved Qaspa-side files.
- Commit ledger catches changes that were later renamed, reverted, merged or spread across multiple paths.
- Semantic work package ledger catches cross-path behavior that neither commit nor file list can prove.

All three are required for high-confidence synchronization. The new TSV is an execution ledger template, not a claim that 369 patches have already received semantic review.


## 121. Confirmed bridge arithmetic-safety deltas in two Qaspa files

Patch review identified a broad upstream arithmetic-safety policy. Direct source comparison now confirms two concrete unchecked arithmetic paths remain in Qaspa's bridge.

### 121.1. Bitmain extranonce length

- Qaspa `bridge/src/default_client.rs`, blob `7d75645d7eb223d4047dd992b2ce8d82519109d2`:
  - line 125: `8 - (extranonce.len() / 2)`;
  - line 356: same unchecked subtraction.
- Upstream `bridge/src/default_client.rs`, blob `d96f78babc1a4ccc9ace60bd522c10d65d7006c2`:
  - both locations use `8usize.checked_sub(...).ok_or(...)?`.

If the extranonce exceeds the expected 8-byte nonce budget, the Qaspa arithmetic can underflow/panic depending on build mode instead of returning a controlled protocol error.

### 121.2. In-process node file-descriptor budget

- Qaspa `bridge/src/inprocess_node.rs`, blob `d8eb51b280934fae5e7e714aa6e0e807b9829f30`:
  - line 18 subtracts `rpc_max_clients`, `inbound_limit` and `outbound_target` from the descriptor limit using unchecked casts/subtractions.
- Upstream `bridge/src/inprocess_node.rs`, blob `6feba461e9eac80aa78fb464ce9d992cffcb34e9`:
  - uses `i32::try_from` for each conversion;
  - chains `checked_sub`;
  - rejects a non-positive remaining budget with `ensure!`.

This protects against truncating oversized CLI values and underflow/exhaustion of the process descriptor budget.

### 121.3. Required adaptation

1. Port checked extranonce subtraction at both subscribe/notification sites.
2. Reject malformed/oversized extranonce configuration before sending a Stratum response.
3. Port checked integer conversions for all descriptor-budget inputs.
4. Port checked subtraction and the positive-budget guard.
5. Add tests at exact boundaries, one beyond the boundary, and for values exceeding `i32::MAX`.
6. Verify the normal ASIC extranonce formats still produce the same response bytes.
7. Verify in-process node startup succeeds with valid budgets and fails cleanly with exhausted/invalid budgets.
8. Review adjacent arithmetic in bridge difficulty conversion, timestamp deltas, retry counters, metrics and share accounting under the upstream arithmetic-safety policy.

**Disposition: P0/P1 PORT/ADAPT.** These are concrete correctness and availability fixes in the mining bridge and should be included in the first generic upstream hardening batch. They do not require any Toccata consensus adoption.


## 122. First upstream hardening batch — executable order

The confirmed source deltas in sections 118–121 should be handled before the larger Toccata/consensus decision track. They are generic maintenance/security work and do not require changing Qaspa genesis or enabling new consensus rules.

### Batch H1 — Mining/network boundary hardening

1. **Stratum incomplete-line cap:** add upstream's 64 KiB cap and bounded append helper; disconnect before the buffer can grow beyond the cap.
2. **Bitmain extranonce bounds:** replace unchecked `8 - len/2` at both subscribe/notification sites with checked subtraction and a controlled protocol error.
3. **In-process FD budget:** checked integer conversions, checked subtraction and positive remaining-budget validation.
4. **Bridge metrics cardinality:** port the bounded labels/metrics behavior from upstream `7de0d4a` after confirming Qaspa dashboard labels and instance semantics.
5. **Bridge protocol regression suite:** fragmented frames, oversized line, invalid JSON, oversized extranonce, reconnect, stale job, duplicate share and clean disconnect.

Exit: malformed remote input cannot grow unbounded memory or panic the bridge; normal ASIC protocol behavior remains unchanged.

### Batch H2 — Mempool and transaction admission

1. **Coinbase rejection:** add explicit mempool admission guard and exact error.
2. **Spent-outpoint bookkeeping:** review upstream `bb738ee` and adapt the index cleanup if Qaspa has the same stale bookkeeping.
3. **Reorg regression:** verify spent/unspent outpoint state after block connect/disconnect and no coinbase re-entry into mempool.
4. **P2P/RPC convergence:** ensure every transaction ingress reaches the same admission validation.

Exit: coinbase is accepted in block context only, never mempool; UTXO/mempool state remains symmetric through reorg.

### Batch H3 — Core arithmetic and resource budgets

1. Enable arithmetic side-effect lint at a warning stage or use an equivalent targeted audit; do not bulk-add `allow` attributes.
2. Audit checked arithmetic in DAA, difficulty/target, mass, subsidy/reward, fee, timestamp, script length, sig-op, file descriptors, retry counters and Stratum share conversion.
3. Port upstream correctness fixes where they do not depend on Toccata types.
4. Every intentional unchecked operation needs a local bounded-range proof and boundary tests.
5. Run fuzz/property tests on integer boundaries and malformed inputs.

Exit: no unexplained unchecked arithmetic remains in money/consensus/mining/security boundaries; all local allowances have documented invariants.

### Batch H4 — Wallet and dependency maintenance

1. Port the upstream wallet UTF-8 safety fix.
2. Review dependency advisories and lockfile changes by crate; do not replace the entire Qaspa lockfile blindly.
3. Add Qaspa SECURITY.md disclosure instructions and supported-version policy.
4. Verify ML-DSA dependency versions, FFI behavior and KAT vectors are preserved.
5. Re-run wallet restore, key parsing and serialization tests.

Exit: security fixes integrated without changing the Qaspa PQ key format or wallet data compatibility.

### Integration/PR discipline

- Keep this as one Qaspa repository integration PR for the sync campaign, with logical commits and a clear evidence index; do not create one PR per file/package.
- Keep the current plan PR documentation-only and separate from runtime implementation.
- Do not merge the runtime integration PR until all required checks and independent review are complete.
- If the consensus/Toccata bundle is too large to qualify safely in the same change, keep it behind an explicit later phase/activation decision, not a second untracked parallel implementation.
- CI queue time is not a blocker; wait for the normal result and continue independent review/test preparation.


## 123. Confirmed Stratum Bridge Prometheus cardinality gap

Direct source comparison of `bridge/src/prom.rs` confirms another upstream hardening change is missing in Qaspa.

### Source evidence

- Qaspa blob: `2233902e3f013883f5121e6bc4f8e61e26f9e2b6`, 1,555 lines at `d32b0316`.
- Upstream blob: `5e330d601051beebdc601cec66f18971b9506a51`, 1,751 lines at `68cf8a51`.
- Upstream commit: `7de0d4ac4013b2081f3c3c924109a8f2e7824432`.

Qaspa `record_block_found` adds unique per-block `nonce`, `bluescore`, `timestamp` and `hash` values as Prometheus gauge labels and sets the series. In the inspected Qaspa function, no corresponding history eviction is performed. The labels are naturally unique per block, so the gauge can accumulate time series over the lifetime of a public bridge.

Upstream adds:
- `BLOCK_GAUGE_HISTORY_LIMIT = 512`;
- a retained history of block-gauge label sets;
- `remember_block_gauge_labels()`, which removes the oldest series when the history exceeds the bound;
- stable worker label handling to avoid empty/populated label churn.

### Required adaptation

1. Port the bounded block-gauge history/eviction behavior.
2. Keep the cap explicit and configurable only if there is a demonstrated operational need; do not make it unbounded.
3. Ensure eviction removes the exact Prometheus label set and does not remove a newer duplicate.
4. Test repeated block events beyond the limit and assert active series remain bounded.
5. Test multiple bridge instances and worker label stability.
6. Test metrics scrape under sustained block activity and verify dashboard behavior remains available.
7. Review the worker activity HashMap lifecycle and other label sources for independent cardinality growth; the block-gauge cap does not automatically bound every metric.

**Disposition: P0/P1 PORT/ADAPT.** This is a concrete availability/observability hardening fix for a public mining bridge and belongs in the first generic bridge security batch.


## 124. Inventory artifact integrity checks

The five machine-readable inventory artifacts were fetched back from the PR branch and structurally checked after creation.

| Artifact | Data rows | Total lines including header | Validation |
|---|---:|---:|---|
| `upstream-changed-paths.tsv` | 669 | 670 | all rows have the same four columns |
| `qaspa-changed-paths.tsv` | 2,475 | 2,476 | all rows have the same four columns |
| `overlap-paths.tsv` | 141 | 142 | all rows have the same six columns |
| `commit-review-ledger.tsv` | 369 | 370 | all rows have the same twelve columns |
| `README.md` | — | 29 | describes refs, methodology and limits |

Commit ledger breakdown:
- upstream: 172 rows;
- Qaspa: 197 rows;
- merge commits: 56;
- every row starts `review_status=NOT_REVIEWED`, `disposition=UNDECIDED`, `tests_evidence=NOT_LINKED`, `reviewer=UNASSIGNED`.

The explicit NOT_REVIEWED state is intentional: it prevents the existence of an inventory from being mistaken for a completed patch review. No commit has been marked semantically reviewed by generating the TSV.

Overlap status pair validation:
- `MODIFIED/MODIFIED`: 139;
- `DELETED/MODIFIED`: 2.

These checks validate artifact structure and row counts. They do not prove the source code itself compiles or that any migration patch is correct.


## 125. Clarification of upstream mempool outpoint-index cleanup

A direct Qaspa source inspection confirms the exact scope of upstream commit `bb738ee0d789344234666e4497864a2086f0f4a2`.

### Qaspa source evidence

- `mining/src/mempool/model/transactions_pool.rs`, blob `9677295389995e774914031babf62b703321920b`, stores `MempoolUtxoSet`.
- `mining/src/mempool/model/utxo_set.rs`, blob `3a82487fbd0cd9e650cfa1c8fe77df261176a513`, defines `pool_unspent_outputs: UtxoCollection`.
- `pool_unspent_outputs` is populated/removed during add/remove but is not read by the inspected implementation; double-spend and owner lookup use `outpoint_owner_id`.

The upstream commit's final patch removes the unused `pool_unspent_outputs` field entirely and renames the remaining index to `MempoolOutpointSpenders`. Its commit message explicitly notes that the stale outpoint removal was currently write-only and had no observable runtime effect.

### Correct disposition

- Do not describe this as a demonstrated live double-spend vulnerability.
- Do not spend effort porting a correction to a write-only structure as if it fixes consensus admission.
- Adapt the cleanup if the current Qaspa tree still has no readers of `pool_unspent_outputs`.
- Preserve `outpoint_owner_id` behavior and all double-spend/reorg semantics.
- If Qaspa has an untracked/local consumer or planned feature that reads this collection, recover and inspect that code before deleting the field.
- Add a focused test for parent-child mempool transactions and removal/revalidation to ensure the active spender index remains symmetric.

**Disposition: REVIEW/ADAPT, low immediate runtime urgency, useful maintenance cleanup.** This is an example of why commit titles and patch summaries must be checked against actual consumers before assigning security priority.


## 126. Confirmed checked-division delta in Stratum difficulty-to-target conversion

A direct comparison of `bridge/src/hasher.rs` shows two Qaspa division expressions that upstream changed to checked division with a fallback.

### Source evidence

- Qaspa blob: `11e304e6fbe1c4c6e2663e1cbd2475b1a7ee96d4`, 585 lines.
- Upstream blob: `7f61afe0cf2a5f94fc70a67f0f8b81523a9072ab`, 613 lines.
- Related upstream arithmetic-safety commit: `2a47b2496b93160e91a064ad0cb1a9f40c8b12f2`.

Qaspa uses direct division in:
- `diff_to_target_alternative`: `max_target_big * 1_000_000 / difficulty_big`;
- `diff_to_target_standard`: `max_target * 1e18 / diff_big`.

Both functions return early for `diff <= 0.0`, but a small positive difficulty can still truncate to zero when scaled to an integer:
- `diff * 1_000_000` can convert to zero for sufficiently small positive `diff`;
- `diff * 1e18` can also convert to zero for sufficiently small positive `diff`.

Upstream uses `checked_div` in both locations and falls back to the maximum target when the denominator is zero. The integer Stratum-specific conversion separately returns early for `stratum_diff == 0`.

### Required adaptation

1. Port checked division and a documented fallback policy to both floating-difficulty conversion paths.
2. Ensure the fallback is exactly the intended maximum target, not zero and not a panic.
3. Add tests for:
   - negative and zero difficulty;
   - smallest positive normal/subnormal values accepted by the public API;
   - positive values that scale to zero at 1e6 and 1e18 precision;
   - ordinary fractional difficulty;
   - very large difficulty and conversion saturation;
   - `stratum_diff == 0` and `stratum_diff == 1`.
4. Verify target monotonicity for valid positive difficulty values.
5. Verify ASIC-facing serialization remains unchanged for ordinary supported difficulty values.
6. Fuzz float-to-integer conversion boundaries and NaN/infinity behavior; explicitly reject or normalize non-finite inputs before conversion.

**Disposition: P1 PORT/ADAPT.** This is a bounded arithmetic hardening fix. It does not alter Qaspa consensus rules, but it can affect Stratum target calculation and should be included in the bridge hardening batch.


## 127. Final adversarial review of the latest source-confirmed additions

| Check | Challenge | Result |
|---|---|---|
| 1. UTXO consumer accuracy | Does the native wallet actually call the script-version UTXO API? | Corrected: inspected scanner calls address-based RPC. Script-version API is preserved only if external consumer inventory proves a dependency. |
| 2. Network identity | Does either current NetworkType enum already define Qaspa? | No. Both have four generic variants; Qaspa stealth-prefix aliases are not an independent chain identity. |
| 3. Coinbase bound | Does a passing ML-DSA mass test prove coinbase payload accepts the script? | No. The 150-byte coinbase payload bound is separate and remains P0. |
| 4. Stratum line cap | Is the Qaspa listener already bounded elsewhere in the inspected line-buffer path? | No equivalent cap was found; upstream's 64 KiB helper and disconnect behavior are concrete. |
| 5. Coinbase mempool | Is the upstream guard present in Qaspa's inspected admission function? | No. The exact source diff confirms upstream early rejection and no matching Qaspa guard in that function. |
| 6. Bridge arithmetic | Are the checked conversions/subtractions present in Qaspa's two compared files? | No. Both extranonce calculations and the FD budget are unchecked in Qaspa; upstream uses checked operations. |
| 7. Prometheus cardinality | Does Qaspa evict old per-block gauge series? | No eviction was found in the inspected recorder; upstream caps retained block gauge labels at 512. |
| 8. Target division | Can a positive float difficulty scale to a zero BigUint denominator? | Yes, at sufficiently small positive values; upstream uses checked division and max-target fallback. |
| 9. Mempool cleanup priority | Is the old write-only UTXO collection a demonstrated runtime exploit? | No. Upstream removes unused bookkeeping; the plan explicitly classifies it as low-urgency maintenance. |
| 10. Scope integrity | Did any of these findings cause runtime code, genesis or consensus parameters to change in this PR? | No. This remains a documentation/inventory Draft PR. |

### Final result of this review

The latest source-confirmed findings are tied to exact Qaspa/upstream blob SHAs and concrete acceptance tests. The UTXO scanner claim was corrected after direct call-path inspection. Security impact is distinguished from maintenance cleanup. No unsupported claim of implementation, test PASS or mainnet readiness is introduced.


## 128. Source-line evidence index for confirmed high-priority deltas

The exact blob SHAs are recorded in sections 116–126. This index adds line-level navigation for reviewers. Line numbers refer to the exact baseline refs stated in each section and will shift if the files change.

| Finding | Qaspa source evidence | Upstream source evidence | Confirmed behavior |
|---|---|---|---|
| Stratum line buffer | `bridge/src/stratum_listener.rs:470` — direct `line_buffer.push_str` | `bridge/src/stratum_listener.rs:17–25, 493–496` — 64 KiB cap/helper | No equivalent line cap in the inspected Qaspa append path |
| Coinbase mempool | `mining/src/mempool/validate_and_insert_transaction.rs:19–25` — calls unacceptance/validation without a coinbase-specific guard; helper at :114–121 checks only accepted-tx status | same path :24–29 — `is_coinbase()` then `RejectCoinbase` | Explicit guard missing in Qaspa's inspected admission function |
| Prometheus block gauge | `bridge/src/prom.rs:590–605` — per-block nonce/blue-score/timestamp/hash labels and gauge set | `bridge/src/prom.rs:723–760` — retained label history and eviction; cap declared at :30 | Qaspa's per-block series are not evicted in the inspected recorder |
| Bitmain extranonce | `bridge/src/default_client.rs:125, 356` — unchecked subtraction | same file :125, 362 — checked_sub with controlled error | Invalid overlong extranonce is not handled safely in Qaspa |
| File descriptor budget | `bridge/src/inprocess_node.rs:18` — casts/subtractions | same file :17–23 — try_from and checked_sub | Oversized inputs/underflow are not checked in Qaspa |
| Difficulty target division | `bridge/src/hasher.rs:74` and :177 — direct BigUint division | same file :77–79 and :191–193 — checked_div and max-target fallback | Small positive float can scale to zero denominator; upstream fallback is bounded |
| Network identity | `consensus/core/src/network.rs:34–80` — four generic variants and Qaspa stealth-prefix alias | same file :39 onward — same four generic variants, no Qaspa variant | Neither side currently defines a distinct Qaspa NetworkType |
| Qaspa params | `consensus/core/src/config/params.rs:193–224, 570–612` — ML-DSA activation, Qaspa mass and 150-byte coinbase limit | same file :234–243, 613–627 — upstream fields and different mass coefficients | Params require deliberate reconciliation, not wholesale replacement |
| Qaspa mass | `consensus/core/src/mass/mod.rs:226–263, 693–777` — explicit signature-op mass and ML-DSA test | same file :204–252, 336–368 — block/lane limits and mass cofactors; no same constructor sig-op argument | The mass models are not drop-in equivalents |

### 128.1. Evidence interpretation

- A source-line match proves what is present in that exact file, not necessarily every call path in the entire repository.
- For the mempool coinbase case, the finding is scoped to the inspected pre-validation admission function and its unacceptance helper. The required regression test must exercise all RPC/P2P/local admission entry points.
- For Stratum and metrics, the finding is scoped to the exact recorder/listener functions inspected. The implementation must also inspect timeouts, disconnect behavior, metric registration and worker lifecycle.
- For target conversion, preserve the exact arithmetic and fallback semantics; do not copy upstream max-target fallback without testing NaN, infinities, subnormals and ASIC-facing behavior.
- The line evidence is a navigation aid; reviewers must read surrounding functions and callers before accepting a patch.

### 128.2. Evidence status

These findings are **source-confirmed deltas**, not runtime exploit demonstrations. The plan correctly classifies the required work as P0/P1 hardening and requires targeted tests before calling it fixed. No source patch has yet been applied by this documentation PR.


## 129. Confirmed native wallet mass and signer limitations — exact source evidence

This section strengthens the wallet findings using the actual native wallet files rather than relying only on the separate MVP audit.

### 129.1. Fixed Schnorr signature-size assumption in wallet mass calculator

Source:
- `wallet/core/src/tx/mass.rs`, blob `973537330d4a1a3dcae1609214f4e35921637b2e`, Qaspa `d32b0316`.

Confirmed code:
- `SIGNATURE_SIZE = 1 + 64 + 1` at line 16: one push opcode + 64-byte signature + one sighash byte.
- `is_transaction_output_dust()` adds a fixed `148` bytes to output size at line 85; its comments explain this is a typical P2PK input estimate.
- `STANDARD_OUTPUT_SIZE_PLUS_INPUT_SIZE` also adds 148 bytes at line 112.
- `calc_compute_mass_for_signature()` multiplies the fixed `SIGNATURE_SIZE` by `mass_per_tx_byte` and minimum signatures at line 273.
- `calc_signature_compute_mass_for_inputs()` uses the same fixed size for every input at line 277.
- Unsigned transaction mass adds this estimated signature cost to the serialized unsigned transaction at lines 285–287.

**Impact:** the current wallet's unsigned mass and dust/coin-selection assumptions are Schnorr/P2PK-shaped. A 2,420-byte ML-DSA signature script cannot be represented by the fixed 66-byte signature estimate. The Qaspa consensus test correctly includes a 2,424-byte ML-DSA signature script in the signed transaction, but that does not make the wallet's unsigned estimate PQ-aware.

Required adaptation:
1. Replace one global signature-size constant with a signer/output-script-aware size estimate.
2. Include actual pushdata framing and selected ML-DSA parameter set.
3. Derive input script size from the UTXO script type and signer, not from a default 64-byte signature.
4. Make dust and coin selection use the spend cost of the actual output type.
5. Prove estimated mass is never below actual signed mass for supported transaction types.
6. Add boundary tests for one/multiple inputs, ML-DSA-44/65 candidates, change outputs and mixed input sets.
7. Keep legacy estimator only for legacy spend types; do not silently apply it to PQ outputs.

### 129.2. Native wallet signer is Schnorr-oriented

Source:
- `wallet/core/src/tx/generator/signer.rs`, blob `7d1a15d5b819a443f776f988b8b8af78ae7b63e6`.

Confirmed:
- imports `kaspa_consensus_core::sign::sign_with_multiple_v2` at line 7;
- invokes it in the signer paths at lines 76 and 113;
- imports BIP32 `PrivateKey`.

This is not a generic ML-DSA signer dispatch. The CLI must select an ML-DSA signer for a PQ UTXO and fail closed if the correct key or implementation is unavailable. Adding a separate ML-DSA keypair type alone does not integrate the transaction generator.

### 129.3. CLI account flow is not a normal PQ spend account

Source:
- `cli/src/modules/account.rs`, blob `38b8ea5f4fef98f7430593770dc9269b61e1a8cb`.

Confirmed:
- account creation defaults to `BIP32_ACCOUNT_KIND` at line 51;
- a separate `MLDSA_MASTER_ACCOUNT_KIND` branch calls `create_mldsa_master` at lines 71–72;
- import mnemonic help only advertises BIP32/legacy/multisig at lines 178 and 246;
- account create help lists BIP32, legacy, multisig and stealth at line 369, not a normal ML-DSA spend account.

**Impact:** the existence of an ML-DSA master account creation path is not proof of a standard spendable ML-DSA account that can create, restore, receive, estimate and send.

Required:
- define a first-class PQ spend account kind;
- implement its storage/import/export and backup/restore;
- make account selection explicit in CLI;
- connect its signer and address/UTXO discovery to the normal transaction generator;
- reject legacy signer fallback for PQ outputs.

### 129.4. Existing ML-DSA E2E has false-pass and funding issues

Source:
- `crypto/txscript/tests/mldsa_transactions_e2e.rs`, blob `b21d74d4c7e2d85a01cc2060600675702fef56d4`, 600 lines.

Confirmed:
- tests are marked `#[ignore]` at lines 386, 518 and 534;
- main funding test returns normally after printing "Skipping test..." if `./target/release/kaspad` is missing at lines 390–393;
- it then attempts to mine coinbase blocks directly to an ML-DSA address at line 417;
- the current coinbase script payload limit remains 150 bytes while the direct ML-DSA public-key script is 1,316 bytes;
- propagation test also returns normally if kaspad is missing at lines 540–543;
- after submission it sleeps three seconds, prints "(in mempool)" when a peer query returns none, and still prints a final success message without asserting peer receipt at lines 577–594.

**Required correction:** convert missing binary to a hard failure in CI; use a valid PQ coinbase payout format; assert exact transaction/UTXO visibility on every peer with bounded retry; assert block confirmation, recipient balance and wallet restore. The test must not print a success message after failed propagation.

### 129.5. Updated wallet E2E critical path

1. Add a first-class ML-DSA spend account and deterministic backup/restore.
2. Add script-aware address and UTXO discovery.
3. Add ML-DSA signer dispatch and explicit no-downgrade errors.
4. Make unsigned size/mass/dust estimate aware of the selected signer and output script.
5. Mine an actual PQ-compatible coinbase reward.
6. Wait for maturity and confirm UTXO in the real wallet.
7. Estimate fee and build the transaction.
8. Sign with ML-DSA and assert actual serialized size/mass is within the estimate.
9. Submit through the real CLI to node A.
10. Assert exact txid/UTXO propagation and confirmation on nodes B/C.
11. Restore wallet to a clean profile and spend again.
12. Prove Schnorr signer rejection for a PQ output.

**Disposition:** P0. This is the minimum usable monetary wallet path for the first PQ mainnet; a cryptographic primitive test or custom helper wallet is not sufficient.


## 130. Cross-validation of commit and file manifests against GitHub source refs

The inventory files were not only checked for row counts. Their contents were cross-validated against fresh GitHub compare/tree-derived source data for the exact refs in the README.

### 130.1. Commit ledger set equality

Fresh Compare API responses returned:
- upstream: 172 commits, ahead_by 172;
- Qaspa: 197 commits, ahead_by 197.

The 369-row `commit-review-ledger.tsv` was parsed and compared by full SHA:
- upstream ledger SHA set: 172 unique; missing 0; extra 0;
- Qaspa ledger SHA set: 197 unique; missing 0; extra 0;
- every row contains parent SHA data;
- 56 rows have more than one parent and are therefore merge commits by parent topology.

**Result:** commit ledger exactly matches both compare commit sets for the selected refs. Review status remains NOT_REVIEWED; set equality is inventory validation, not semantic review.

### 130.2. File manifest set equality

The path manifests were parsed and reconciled:
- upstream paths: 669 unique;
- Qaspa paths: 2,475 unique;
- overlap manifest: 141 unique;
- computed intersection of upstream and Qaspa path sets: 141;
- overlap path list equals the computed intersection exactly;
- all 141 overlap status pairs match the corresponding source manifest rows.

**Result:** the overlap manifest has no missing, extra or status-mismatched paths relative to the two complete path lists.

### 130.3. Evidence level

This validates:
- full SHA coverage of the compare commit sets;
- exact tracked path coverage at the three recursive tree refs;
- exact same-path intersection;
- manifest status consistency.

It does not validate semantic correctness of all 372 current commit rows or all 3,144 path changes. Those remain patch/call-graph/test review work. The inventory itself is now internally consistent and source-ref complete.


## 131. Important correction: upstream wallet mass and signer are also Schnorr-shaped

The source comparison of the same wallet files at the selected upstream head found that the fixed-size assumption is not a Qaspa-side regression.

### Upstream source evidence

- Upstream `wallet/core/src/tx/mass.rs`, blob `0893a0c4e2a8073276d56bb5370d906761933c10`:
  - still defines `SIGNATURE_SIZE = 1 + 64 + 1`;
  - still adds 148 bytes for the typical P2PK input in dust/standard-output size estimates;
  - uses this fixed signature size in unsigned signature mass estimation.
- Upstream `wallet/core/src/tx/generator/signer.rs`, blob `e24ef653d537dc22a45bba40e74384abd8fca531`:
  - still imports `sign_with_multiple_v2`;
  - its generic signer derives 32-byte private keys and invokes the Schnorr signing path.

### Consequence for synchronization

Do not assume that porting upstream wallet code fixes Qaspa's PQ wallet. The current upstream wallet itself is not a generic ML-DSA spend implementation. The migration must:
1. preserve useful upstream wallet/storage/API improvements;
2. keep Qaspa ML-DSA key/crypto integration;
3. add a script-aware PQ signer and spend account as a Qaspa adaptation;
4. replace the shared fixed signature/dust estimator with signer/output-aware calculation;
5. ensure the resulting wallet implementation does not regress upstream legacy signing for legacy/test-only funds.

This is an explicit example of a change that should be ADAPT, not REPLACE-WITH-UPSTREAM: the upstream code is newer, but its current wallet signature assumptions do not satisfy Qaspa's PQ MVP requirement.


### 86.2. PR #16 historical audit status

At the latest live refresh (2026-12-04):
- PR #16 is **closed without merge**;
- final PR #16 head is `a535d40038549b3af47c46744119a5cceae037d8`;
- its audit document is 736 lines at that ref;
- PR #16 base remains `e671e73775ea1a82fd066b29a162589edf77770a`, before PR #17 service restoration;
- PR #17 is merged at `d32b0316c63b20b87f9bd3341f498c777317cc72`, current Qaspa master.

PR #16's findings remain historical source evidence, not merged code or a current-master audit. Its later security findings were carried into the current-master-based PR #20. Do not treat closing PR #16 as resolving any issue.

**Baseline rule:** PR #16's audit base predates PR #17. Revalidate every source claim against the exact implementation baseline before porting; use current blob SHAs and line evidence, not old line numbers.

### 86.3. PR #20 current-master API security follow-up

PR #20 is an open, non-Draft PR based on Qaspa master `d32b0316`. It carries the audit forward and adds a concrete fix for API client-IP/rate-limit spoofing:
- replaces go-chi v5.1.0 `middleware.RealIP` usage;
- the first proposed upgrade to v5.3.0 was found insufficient because `ClientIPFromXFF` remained vulnerable through v5.3.2 (GHSA-j6qf-3m9c-vwj3 / CVE-2026-114437);
- the PR was updated to go-chi v5.5.0, which includes the v5.4.0 direct-peer validation fix;
- default behavior uses the TCP peer; XFF is accepted only with configured trusted proxy CIDRs;
- regression tests cover direct spoofed headers, valid trusted proxy chains and an untrusted direct peer attempting to spoof a trusted hop.

At the latest refresh (2026-12-05), PR #20 HEAD is `e5f8ea54ed847f064bc3376fa57770e11f41a0ae`; it has 75 changed files and 322 commits. It includes the API IP-spoofing fix, trusted-proxy CIDR validation, rate-limiter IP-churn hardening, readiness/reconnect handling, API Testcontainers E2E, devnet/indexer/API/Explorer E2E, test harness hardening, Explorer cleanup, ML-DSA secret-lifetime hardening, daemon UTXO-notification test stabilization, bounded RPC cursor deserialization, BIP32 equality correction, delegation watcher lifecycle fixes, and WASM sighash mapping correction. The latest addition fixes `OpTxOutputAmount`/`OpTxOutputSpk` invalid-index diagnostics to report output count and adds a 3-input/2-output regression test. The branch also tests active Kaspad gRPC request cancellation with a bufconn server. Exact-head workflows are all queued: Full-Stack E2E `47519983176`, Explorer `47519983245`, API `47519983174`, Services Python `47519983183`, and root Tests `47519983263` (8 jobs); no PASS is claimed. No independent review has been submitted. The full-stack harness requires healthy seed/peer nodes and controller, three running miner containers, connected DB/Kaspad readiness and strict fresh block/DAA/indexer progress. Browser coverage includes live Socket.IO block updates and block → coinbase transaction → payout address navigation, but not the PQ invoice/coinbase maturity/spend or reorg path. The API registers Kaspad-backed routes based on successful client construction rather than transient connectivity; the testnet controller exposes health and its miner request contract is corrected. The Go API Makefile E2E target is repaired and deduplicated. Miner cleanup matches the controller's actual `qaspa_miner_e2e_miner_` container-name prefix, with a CI source-contract assertion. Trusted proxy CIDRs are parsed before DB startup and by `httpserver.NewServer`; invalid configuration now returns an actionable error instead of triggering Chi middleware's startup panic. The bounded rate-limiter map no longer evicts active visitor state under source-IP churn; new IPs share a bounded overflow limiter until idle cleanup frees a slot. The Testcontainers API E2E now skips during `-short` unit tests and runs only through the explicit `make test-e2e` target. The RPC cursor fix bounds allocation to the canonical 46–10,046-byte UTXO key and adds six serializer/request-decoder regression tests; live wRPC malformed-frame E2E and the wider dynamic-length decoder audit remain open. The BIP32 `ct_eq` bug is fixed by comparing `other.to_bytes()` and testing different private keys with equal metadata. The delegation expiry watcher now uses `Weak<Wallet>` to avoid a wallet↔watcher strong-reference cycle and `saturating_add` with boundary tests to prevent DAA warning-window overflow. This is a bounded services-security/E2E work package, not proof of production API or mainnet readiness.



### 86.4. P1 RPC cursor allocation bound

The current Qaspa script-version UTXO cursor deserializer reads an untrusted `u32 key_len` and allocates `vec![0; key_len]` before validating the length. The wRPC server's 128 MiB frame limit does not prevent a short frame from declaring a multi-gigabyte cursor allocation. The UTXO index key format bounds a valid cursor to 46–10,046 bytes: 46 bytes of fixed fields plus a script public key of 0–10,000 bytes.

PR #20 implements the pre-allocation 46–10,046-byte bound and validates the embedded script length against the actual key payload. Six unit tests cover `u32::MAX`, above-maximum length, embedded-length mismatch, truncated data, valid minimum/maximum keys, and malformed cursor rejection through the public `GetUtxosByScriptVersionRequest` decoder. These changes are pending Rust CI on PR #20 HEAD `e5f8ea54ed847f064bc3376fa57770e11f41a0ae`. A live wRPC malformed-frame integration test proving the remote request fails in a bounded way, plus the wider dynamic-length decoder audit, remain required before closing this P1 finding. The six bounded serializer/request-decoder tests are present on this HEAD; root Rust workflow `47519983263` is queued, so this is implemented-but-unverified, not closed. See reconciliation addendum §§25 and 31 for source evidence and acceptance criteria.


### 86.5. Pool adapter is not mainnet/PQ qualified

The restored pool's Qaspa adapter still maps generic network names to Kaspa HRPs (`kaspa:`, `kaspatest:`, `kaspadev:`), checks node readiness using only `getServerInfo().isSynced`, and performs only prefix/length validation for regular addresses. Its payout path conditionally starts the legacy stealth payout processor. It does not yet prove unique Qaspa chain identity, strict network-bound address validation or ML-DSA invoice spending.

Keep pooled payouts disabled/deferred for the independent Qaspa PQ mainnet until the adapter verifies immutable chain identity/genesis, fully decodes network-specific addresses and completes the approved ML-DSA invoice → payout → maturity → spend → reorg/restore E2E. If MVP uses solo mining through Stratum Bridge, keep the pool out of MVP scope and make no pool-payout claim. See reconciliation addendum §26.


### 86.6. Confirmed BIP32 extended-private-key equality defect

Qaspa master `d32b0316` has a concrete correctness bug in `wallet/bip32/src/xprivate_key.rs:142–150`: `ct_eq(&self, other)` initializes both temporary key byte buffers from `self.to_bytes()`, so the private-key byte comparison always compares `self` to itself. Upstream commit `c7d73f25` corrects the second buffer to `other.to_bytes()`.

Disposition: the bounded fix and regression tests are now present in PR #20 HEAD `e5f8ea54ed847f064bc3376fa57770e11f41a0ae`: `ct_eq` compares `other.to_bytes()` and tests different private keys with matching derivation metadata. Root Rust workflow `47519983263` remains queued; treat as implemented-but-unverified until it passes. See reconciliation addendum §§27 and 31.


### 86.7. Wallet mass, PSKT and generic signer are not PQ spend-qualified

The Qaspa wallet mass calculator still assumes a 66-byte Schnorr signature and a 148-byte P2PK spend input for dust estimation; these values do not model an ML-DSA-44 witness or its verification cost. The upstream calculator adds multidimensional compute/transient/storage mass but still retains a generic 66-byte signature estimate, so it is not a drop-in PQ solution. PSKT conversion remains sigop-count-only and the upstream v1 compute-budget PSKT path is explicitly TODO. Qaspa's generic signer adds partial stealth signing but still uses \`sign_with_multiple_v2\` (Schnorr); the ML-DSA master account/delegation flow is not a normal PQ transaction spend account.

Before Genesis v1 wallet qualification, require a typed script-class-aware ML-DSA signer with no Schnorr fallback, UTXO discovery for the compact key-hash class, script-class-specific mass/dust/fee parity with consensus, PSKT v0/v1 round-trip where supported, and coinbase/test-funding → maturity → spend → peer confirmation → restore/reorg E2E. Exact source evidence is in reconciliation addendum §33 and \`sync-inventory/non-overlap-source-review.tsv\`.


### 86.8. wRPC server bind/listen failure must propagate into readiness

Qaspa's \`rpc/wrpc/server/src/service.rs\` starts the listener in a detached task. Bind/listen errors are logged, but the \`AsyncService::start\` future continues waiting for shutdown and does not receive the listener failure. The supervisor can therefore treat wRPC as running while no socket is bound. Upstream currently panics on these errors, which exposes failure but is not a suitable typed lifecycle contract.

Before production use, return or publish a typed serve result, propagate bind/listen failure into service readiness and shutdown, and test port-in-use, invalid bind address, unexpected listener termination and graceful shutdown. Keep this separate from the P1 unbounded RPC cursor allocation bound in §86.4.


### 86.9. ML-DSA secret-lifetime hardening is partial

PR #20 removes implicit Clone from crypto/wallet ML-DSA keypairs and MasterSeed, uses \`Zeroizing\` for key-generation seed buffers and enables the ML-DSA crate's \`zeroize\` feature. Keep this hardening, but do not claim secret storage is qualified: \`SecretKey\`, \`MlDsaKeypair\` and \`MasterSeed\` still expose generic Serde (and optional Borsh) serialization. Trace every serialization call site and prove an authenticated encrypted storage envelope, tamper rejection, backup/restore and no plaintext logging/export path before mainnet. See reconciliation addendum §35.


### 86.10. Genesis pruning-point guard and UTXO/SMT sync distinctions

Qaspa's \`get_pruning_point_anticone_and_trusted_data()\` lacks the upstream early rejection when the local pruning point is genesis. Port the explicit guard before anticone/depth calculation and test genesis, insufficient-depth and normal non-genesis paths.

The upstream UTXO \`ScriptPublicKeyBucket\` preallocation commit only reserves the existing 8-byte script-length prefix in the Vec capacity; Qaspa already stores that prefix. It is a small allocation optimization, not a fix for the unbounded \`RpcScriptVersionCursor\` allocation in §86.4.

The upstream SMT IBD blue-score correction and bounded pruning work belong to the future KIP21/SeqCommit SMT-store package; Qaspa does not currently contain that streaming-import subsystem. The DAA-paginated UTXO API is a separate feature and must not be adopted until its 1120/1121 protobuf collision with Qaspa's ML-DSA delegation messages is resolved.

### 86.11. PQ key-hash invoice mempool policy is blocked by two independent checks

The compact ML-DSA-44 key-hash invoice spend has a 3,739-byte complete scriptSig. The generic VM permits it because each pushed element is below 2,500 bytes and the complete script is below 10,000 bytes, but `mining/src/mempool/check_transaction_standard.rs` separately caps the entire input `signature_script` at 2,500 bytes. A class-aware 4,000-byte exception may be considered for the new PQ class after its script/opcode format is frozen; do not raise the global per-element VM limit or grant the exception to legacy classes.

There is a second independent relay blocker: Qaspa mempool config defaults `stealth_only_inputs` and `stealth_only_outputs` to true. The current input/output standardness checks therefore reject a non-Stealth PQ key-hash invoice output and reject spending its UTXO even if the size cap is changed. Define an explicit PQ-safe policy that admits only the approved PQ class while preserving the intended rejection of legacy classical classes. This depends on the owner decision between strict-PQ-only and mixed cryptography; do not silently disable the existing stealth-only policy. See reconciliation addendum §11 and PR #20 audit §24.
### 86.12. Toccata script limits and block-version changes are one consensus fork package

Upstream Toccata changes pre/post script limits from 10,000-byte scripts / 520-byte elements / 201 opcodes to 1,000,000 / 1,000,000 / 1,000,000 after activation, and couples those limits to EngineFlags, ScriptBuilder behavior, script-unit pricing, mempool/standardness, block version 1→2, P2P/IBD, wallet sizing and consensus activation. Qaspa currently has its own 10,000-byte complete-script bound, 2,500-byte push-element bound, 201-op limit, ML-DSA sigop mass and separate mempool whole-scriptSig policy. Do not cherry-pick the upstream constants or enable the larger limits independently; design a Qaspa-specific versioned activation, resource/DoS benchmark and old/new replay/peer vectors. See reconciliation addendum §§11 and 41.
### 86.13. API node-readiness and route-registration lifecycle

The Go API's Kaspad client is constructed asynchronously. Mempool/hashrate routes must be registered when the optional client is successfully constructed, not only when its transport is already connected; `/health` alone should reflect transient readiness. PR #20 changes this behavior and corrects the testnet-controller miner request/node-ID/health contracts. Require an E2E that starts the API before the node is ready, proves node-backed routes exist (503 rather than 404), then proves they recover after node connection/reconnect without restarting the API. The Python Socket.IO browser test is not proof of the separate Go Socket.IO handler. See reconciliation addendum §44.

### PR #20 — paused implementation/change intake

PR [#20](https://github.com/qaspa-org/qaspa/pull/20) is intentionally Draft/paused while its broad implementation diff is classified against upstream. Treat it as a separate Qaspa change source, not as an upstream commit set. Its consensus/P2P/RPC/mining/wallet changes are candidate inputs to the corresponding sync packages; API/security and restored Explorer/service work may belong in separate focused PRs. The reconciliation addendum §18 defines the required commit/path-level intake ledger, provisional package routing, dependency order and evidence gates. Do not merge PR #20 as a single bundle or count its CI as sync qualification.


## 17. First bounded upstream synchronization trial

The first implementation trial is [PR #23 — spin 0.9.9 + hashes package archive](https://github.com/qaspa-org/qaspa/pull/23). It adapts two source-reviewed upstream changes from the pinned upstream history:
- `91888a4a25ddeb941124ceaa05d7357fe72fe3d5`: spin 0.9.8 → 0.9.9;
- `24854ef83998a6da29f4012fb6d2a8e225685702`: include `src/**/*.asm` so the Windows MSVC Keccak assembly source is present in the published `kaspa-hashes` crate.

The slice deliberately excludes upstream release version metadata, Toccata activation/mempool mass policy, and unrelated packaging changes. It is isolated from consensus/network identity and does not alter ML-DSA or wallet behavior. PR #23 is qualified at source `5042da0801103d57ec78c2809a6f781d53f27ace` with completed Ubuntu/Windows package/archive verification and root Rust checks; it remains Draft for maintainer review and is not merged or released. Current exact-source evidence and runtime limitations are recorded in [VALIDATION](./sync-inventory/VALIDATION.md); the initial Windows package-list failure is historical evidence, not a current PASS.


### Repeatable inventory refresh and review preservation

The repository now includes `scripts/upstream-sync/refresh_inventory.py` and the `Upstream Sync Inventory` workflow. The tool:
- verifies that the pinned common base is an ancestor of both source refs;
- derives upstream commits and Qaspa-side commits separately (excluding already-imported upstream ancestry from the Qaspa count);
- records every merge commit with its full parent list;
- rebuilds tracked-blob deltas and path overlaps;
- carries recorded review decisions forward by commit SHA/path and marks every new commit/overlap as `REVIEW_REQUIRED`;
- fails CI if commit rows are missing/stale, any decision lacks evidence, or the tracked path manifests differ from Git trees.

It never merges, cherry-picks, pushes, or changes the ledger. The inventory output is uploaded as a CI artifact. The pinned CI snapshot currently validates 372 commit rows (172 upstream, 200 Qaspa-side). Any future upstream update must refresh refs deliberately and review all new rows before implementation.
