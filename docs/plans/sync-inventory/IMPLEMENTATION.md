# Порядок реализации синхронизации Qaspa

Рабочий runbook для исполнителя и его агентов. Вход — [START_HERE](./START_HERE.md),
source/evidence — [VALIDATION](./VALIDATION.md), решения по продукту/протоколу —
[DECISIONS](./DECISIONS.md), команды — [TEST_COMMANDS](./TEST_COMMANDS.md).
**Это план будущей реализации. Карточка и существующая команда не означают PASS.**

Актуальные refs: Qaspa `625fba6976268fe26ec49806ab3f97ab8fdecd85`, upstream
`68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1`, common base
`3be6630fea6eccc87c906b632f3cd1ec2152907a`. Перед работой сверить живой master и
изменения после этих refs. Canonical ledger содержит 397 строк: 172 upstream и
225 Qaspa-side. Не начинать аудит неизменившихся строк заново; исторические
source/runtime proofs на `66aef64f…` сохраняют свой исходный scope и не становятся
проверкой нового integration tree.

Принятое направление продукта задают [QASPA_MVP](../../product/QASPA_MVP.md),
[product decisions](../../product/DECISION_REGISTER.md) и
[B→A compatibility](../../product/UPGRADE_COMPATIBILITY.md): сначала полный
transparent strict-PQ **B**, затем совместимый invoice-only **A** с receiver
unlinkability. B включает wallet/recovery, настоящие mining rewards, сеть,
физический ASIC, explorer/operator services и release rehearsal. CLI-only и
software-miner devnet — промежуточные milestones, не замена полного B. A остаётся
в полном продуктовом scope; ни B, ни A не обещают скрытие amounts, sender, graph или network.
Accepted direction не означает frozen bytes/parameters, qualification или
разрешение публичного запуска. Sync `DEC-01…10` и product `D01…D19` — разные
пространства решений; crosswalk находится в [DECISIONS](./DECISIONS.md).

## 1. Источники, карта и статусы

[implementation-map.tsv](./implementation-map.tsv) содержит ровно 172 upstream
SHA и сохраняет их canonical decisions: 11 PORT, 44 ADAPT, 23 REJECT, 94 DEFER.
Это маршрут исполнения поверх [commit ledger](./commit-review-ledger.tsv),
а не второй набор решений. Открывай строку по полному SHA и читай вместе source
`disposition`, `tests_evidence`, package action, trigger и acceptance.

- `PORT/ADAPT` не означает обязательный повторный patch: эквивалент мог уже попасть
  в Qaspa или PR #20; `retain/no replay` требует подтверждения присутствия.
- `DEFER` имеет названный пакет и событие возврата. Сначала выполнить entry
  prerequisites/contract; после кода — acceptance. Нельзя требовать незапущенный
  будущий E2E как условие начала написания этого же кода.
- `REJECT` исключает прямой replay указанного patch. Если появляется отсутствовавший
  consumer, вернуться к evidence и явно пересмотреть применимость; полезный fix
  для этого consumer не теряется.
- Merge-коммиты распадаются на source constituents. Не cherry-pick исторический
  merge целиком и не считать второй раз его already-imported ancestors.
- Дополнительно остаются 225 Qaspa-side строк, preservation contract, полный
  overlap/one-sided path review по актуальным manifests, dependency matrix и
  PR #20 intake. 172-row map их не заменяет.

### Поля execution map

| Поле | Как использовать |
|---|---|
| `sha`, `decision` | Точный upstream commit и неизменённая canonical категория |
| `package_id`, `handling` | Основная карточка и implement / retain / exclude / conditional |
| `prerequisites`, `unlock_condition` | Входные contracts/artifacts и конкретный trigger; это не требование QUALIFIED всех siblings |
| `type`, `owner_decision_ids` | Основной вид зависимости; NONE означает отсутствие ссылки на DEC-01…10, конкретный local contract остаётся в unlock_condition; DEC ID читается с его freeze/activation стадией |
| `acceptance_gate` | Что должно быть проверено после реализации |
| `scope_note`, `secondary_routes` | Обязательная декомпозиция mixed patches; JSON routes нельзя игнорировать |
| `source_review_status` | Метод source review, не runtime PASS |
| `source_evidence_sha256`, `source_disposition_sha256` | SHA256 точного UTF-8 значения соответствующего decoded TSV поля, без trim/normalization |
| `subject` | Навигация по Git history, не замена patch/evidence |

Главный `handling` не покрывает автоматически все hunks mixed commit. Для
14 таких строк читай `secondary_routes`: selected fix может идти сейчас,
activation/SMT slice — позже, foreign metadata — исключаться в том же patch.
Source hashes делают routing явно устаревшим при изменении canonical disposition
или evidence. Они не кодируют выполнение tests.
`owner_decision` может обозначать явно названного владельца локального contract
(например wallet-maintainer policy для optional non-SIGHASH_ALL), а не новое
согласование пользователя. Existing conservative defaults сохраняются; обычные
engineering choices выполняются по правилам DECISIONS §1.

Новые work packages уточняют старые §70–73/112–113/122. Канонические TSV и текущие
refs имеют приоритет над историческими числами и ранними предложениями действий.
Технические решения принимает исполнитель по совместимости и evidence; owner
choice требуется для публичного контракта/scope/activation по DECISIONS, а не
для каждого исправления, теста или dependency patch.

Статус implementation записывать отдельно от source decision:
`PLANNED → IN_PROGRESS → IMPLEMENTED → QUALIFIED`, либо `RETAIN_VERIFIED` /
`EXCLUDED` / `WAITING_FOR_NAMED_CONTRACT`. Смена статуса не меняет `decision` в ledger.
Для результата нужны source/base SHA, integration commit, фактические проверки,
артефакты и ограничения. `QUALIFIED` относится только к перечисленным scenarios.

### Граница полного поручения на синхронизацию

Для поручения «вся согласованная синхронизация по PR #18» фиксируется upstream
pin из §1 и все **55 PORT/ADAPT rows** execution map: **34 implement и 21 retain**.
Для mixed patch входят только выбранные primary/secondary implement/retain slices;
retain требует доказательства эквивалента в целевом integration tree. Merge и
его constituents учитываются один раз. Это не требование 55 новых коммитов/PR.
225 Qaspa-side rows задают preservation и intake; они не назначают самостоятельную
реализацию всех Qaspa/product направлений.

- **Полнота:** очередь 0–5 ниже задаёт старт. После неё закрыть оставшиеся выбранные
  routes всех 55 rows. Название WP не назначает всю широкую карточку: обязательны
  конкретные disposition/scope_note, выбранные routes и относящиеся к ним acceptance.
- **Исключения:** 23 REJECT, 94 DEFER и conditional/exclude subroutes не включаются
  автоматически. Выполненный prerequisite/trigger сам по себе не расширяет
  поручение. Зафиксированный scope/decision нельзя самовольно сузить или перевести
  незаконченный selected slice в DEFER/REJECT ради завершения цели.
- **Сопутствующие правки:** допускаются минимальные изменения существующих callers,
  типов, errors, dependency edges или fixtures, необходимые для выбранного slice,
  сохранения его контракта и обязательной проверки integration tree. В том же PR
  указать связь с конкретным slice и проверкой. Использовать текущую архитектуру
  и тестовую инфраструктуру; обычные совместимые engineering choices решать локально.
  Прямо выбранные API/transport, dependency, config и build-info изменения входят
  в работу по своим точным routes и acceptance.
- **Без попутного расширения:** общая чистка warnings/кода, dependency update вне
  выбранной матрицы, wholesale lockfile replacement,
  новый notification/RPC/test framework, observability platform, новые универсальные
  abstractions/configuration и поддержка гипотетических consumers не входят в поручение.
  Независимое улучшение записать в существующих заметках/PR и продолжать selected work.
- **Продукт отдельно:** новые genesis/Chain ID/PQ output/encoding, P0 corpus/freeze,
  activation/economic upgrades, новый wallet/recovery/UI, deployment services и
  physical-ASIC campaign относятся к отдельно назначенным product packages.
  Их описания здесь — requirements/consumer context. Не создавать второй продукт
  ради sync-карточки; при действительно отсутствующем внешнем contract назвать
  требуемый вход, продолжать независимые slices и сохранять незаконченный статус.
- **Уже выбранная maintenance:** bb738ee0 входит в эти 55 rows только как narrow
  write-only bookkeeping adaptation после проверки consumers и сохранности spender
  index. Это не основание переписывать mempool или объявлять доказанную уязвимость.
  TOTAL SPM 34b6c3fe остаётся DEFER; mixed arithmetic/guards не разрешают общий
  lint replay, mass/activation/IBD protocol changes или чужую release metadata.
  Слова optional/cleanup не отменяют назначенный implement route, включая
  c6819f3b. Если исходная предпосылка противоречит текущим consumers, зафиксировать
  source evidence и оставить строку открытой до явного решения об изменении scope;
  не удалять нужное состояние и не исключать назначенную работу молча.

**Готовность всего поручения:** для всех 55 rows выбранные implement slices
реализованы и проверены либо доказан уже присутствующий эквивалент; retain bindings
подтверждены; implementation/evidence ссылки обновлены; обязательные проверки
окончательного integration source и фактического test-merge успешны. Необработанный
selected slice или WAITING_FOR_NAMED_CONTRACT не является выполненной работой.
Будущие gates широких WP и полный B→A этим результатом не закрываются.

## 2. Начальная очередь полного объёма синхронизации

Это конкретный старт, а не предложение исполнителю заново придумать backlog.
Для полного поручения после этой очереди продолжить остальные выбранные routes
по [границе scope](#граница-полного-поручения-на-синхронизацию).
Каждый пакет может состоять из нескольких логических коммитов в **одной основной
integration ветке/PR**. Перед replay сверить master и paused PR #20: готовый
эквивалент интегрировать один раз с сохранением provenance и регрессий.

| Очередь | Пакет и source | Что сделать | Выход |
|---|---|---|---|
| 0 | WP-00/01 | Recovery, refs, полный inventory; baseline fixtures и новый delta | Воспроизводимый исходный state, exact source/evidence |
| 1 | WP-02: PR #23, `91888a4a`, `24854ef8` | Сохранить проверенный spin/MASM slice; сверить его фактический diff и parent с integration baseline | Package archive + Windows/Linux и root checks на integration SHA |
| 2 | WP-10.A: `c7d73f25`, `3563f06b`, `580fa8b5`, `cfafeb4c` | xprv equality, native/WASM sighash, request types и совместимый JSON slice | Focused regression + сохранённые клиентские контракты |
| 3 | WP-11.A: `3cef6ada`, `d7f9b159`, `a07d8b38`, `78fc1c16`, `7de0d4ac`, `2a47b249` | Bounded Stratum input/lifecycle/metrics и selected arithmetic, без общего activation/lint replay | Обычный miner protocol, детерминированные bounds/lifecycle assertions |
| 4 | WP-07 + WP-11.B: `eb0a856d`, `778b21e2`, `bb738ee0` | Coinbase admission invariant, defensive index subset и selected narrow write-only maintenance | RPC/P2P ingress parity, active-spender/reorg invariants |
| 5 | WP-05.BASELINE: `d2901794`, `1fe3697b`, `530402be`, `ecb9b1f5`, `da2a3d13` | Узкие guard/shutdown/notification/error/test corrections по точному ledger; для частично имеющегося `530402be` проверить только residual delta | Целевые тесты, unchanged baseline hashes/rewards/PQ behavior |

Исторический package slice PR #23 квалифицирован на зафиксированных в его evidence
SHA; это не автоматическое разрешение merge и не перенос PASS на обновлённый
integration tree. После merge актуального master нужны его exact-head/root и
Linux/Windows package checks. Компиляционное исправление ML-DSA fixture уже есть
в master `625fba69`; не переносить его повторно. Этот fixture остаётся ignored
и не закрывает monetary product E2E.

Назначенные product lanes параллельно с очередью 1–5 начинают independent P0
inspection/shared contracts, P1 wallet/storage, P2 identity/mining и service fixtures
по конкретным входам H0–H3 ниже. Sync-only исполнитель поставляет назначенные slices
и потребляет эти contracts; ему не назначается весь product scope автоматически.
Очередь maintenance не является общим барьером для этих работ.
DEC-01/02/03 product input contracts, signed PQ corpus и полный WP-13 harness
готовят отдельно назначенные product lanes. Sync выполняет baseline fixtures и
consumer checks своих selected slices. Решение по Toccata не нужно для independent
maintenance; его применимость к runtime baseline решается отдельно от B→A.
SECURITY.md/advisory/dependency изменения выполняются по выбранным rows WP-02,
без автоматического обновления остальных crates или всей широкой карточки;
уже имеющиеся UTF-8 fixes повторно не переносить.

## 3. Порядок полного выполнения

| Этап | Начало | Результат и следующий переход |
|---|---|---|
| Baseline | WP-00/01, buildable workspace, P0-01/H0 | Source/recovery, known baseline fixtures, bounded maintenance и independent product work |
| Identity/PQ contract | Consumer map и accepted product direction, P0/H1 | Settled candidate fields для разработки; measured/reviewed freeze перед публичным ABI/genesis |
| Основной денежный путь B | WP-03.IDENTITY, WP-06.PQ_SPEND, WP-07/08, WP-10.B, WP-11.C | Covered payout H2 → real reward H3 → maturity → pay/change → receive/spend → restart/restore/spend H4 |
| Storage/transport | WP-04/09 contracts, версии и recovery | Fresh/resumed IBD, restart/reorg, old/new peer/schema matrix |
| Coherent upgrade при выборе | DEC-04 + общий tx/VM/mass/state/wire contract | WP-06/08/09/04 + WP-10.E/F/G совместно квалифицированы до activation |
| Обязательные B services/network | H3/H4 fixtures, P2/P3 и WP-12.A | Node→indexer→Postgres→API/socket→browser H5, operator recovery, actual ASIC |
| Полная B приёмка | Все applicable B gates и measured contracts готовы | WP-13/14, exact qualified candidate, затем опубликованный тот же B artifact set H6 |
| Совместимый A | P4 потребляет B inventory/recovery, H6 actual released artifacts | Invoice-only receiver unlinkability, populated upgrade/recovery и unchanged B node/core services H7 |
| Дополнительные продукты | Отдельно выбранные pool/public faucet/Flutter | Их собственные live/recovery gates; сохранённый source не означает inclusion или readiness |

Общие interfaces согласовать до зависимых format changes. Код, tests и adapters
можно писать параллельно по контракту. Не превращать co-requisites для активации
в циклический граф запретов начала работы. Optional LowIo/UA/analytics/ZK/Flutter
не блокируют части продукта, которые их не используют. Минимальные
explorer/operator services уже включены в полный B; новые V2/accepting-block
utility endpoints остаются conditional. Toccata и иные consensus upgrades не
становятся скрытым prerequisite первого A.

### Связь source work packages с product lanes и H0–H7

31 карточка WP и 172 source routes ниже сохраняют source decisions. Product plan
содержит свои 49 существующих пакетов: таблица связывает их, не создаёт второй
backlog или PR на каждый handoff. Полные входы/выходы:
[TEAM_EXECUTION](../../product/TEAM_EXECUTION.md) и
[DELIVERY_HANDOFFS](../../product/details/DELIVERY_HANDOFFS.md).

| Handoff / lanes | Existing product packages и выход | Кто потребляет в sync runbook |
|---|---|---|
| H0 — C/integration | P0-01: actual SHA/tree/profile, PR #18/#19/#20 intake, collision/version map | WP-00/01 и все lanes; unrelated upstream DEFER не блокирует P0 |
| H1 — C с W/N/S review | P0 + P1-01…03: один candidate contract/corpus, identity/output/preimage/context/resources, явные provisional значения | WP-03/06/08/10/11/12 реализуют settled slices; release freeze позднее после измерений/review |
| H2 — W | P1-04: persist/verify covering backup/reserve/expose/restore, writer boundary | WP-10.B send/change; WP-11.C получает covered reward destination; позднее A использует тот же inventory |
| H3 — N | P2-01…03: реальный PQ reward, amount/outpoint/acceptance, maturity condition и exact fixture/node | WP-10.B/13 и WP-12.A; не ждать всех P2 cases, полного wallet restore или физического ASIC |
| H4 — W+C+N | P1-08: reward→mature→pay/change→receive/spend→restart→restore/spend | WP-13; S получает один общий набор денежных fixtures, N расширяет DAG/network cases |
| H5 — N+S с W | P3-01…05: acceptance authority, exact amounts/keys, cursor/coverage/checkpoint/reorg | WP-12.A API/socket/browser; не придумывать отдельное значение paid или второй набор wallet fixtures |
| H6 — integration с C/W/N/S | P0-15 + P2 + P3-06…08: qualified candidate, затем разрешённый опубликованный тот же B artifact set | WP-14 сохраняет binaries/config/contract/corpus/data/backups; A тестирует фактически released B |
| H7 — W с N/S | P4 + P3-09: populated upgrade, recovery/late payment, unchanged B node/core services и privacy review | WP-13/14 закрывают A; необходимость нового consensus/relay/genesis/asset/sweep/reindex возвращает дизайн на пересмотр |

C отвечает за общий byte/semantic contract; W — wallet/recovery; N — mining/network;
S — services/release. Integration responsibility может нести одна из этих lanes:
это не требование пятого человека и не назначение конкретных людей. Один исполнитель
владеет shared file/contract в момент правки, остальные передают review/fixture slice.
Перед выдачей работы запиши в существующей задаче/PR: результат, WP и связанные P IDs,
одного владельца реализации, входной contract, shared paths, consumer/handoff и
критерии приёмки. Для одного общего результата используются одна реализация и её
применимые evidence, на которые ссылаются оба ID; отдельно назначенные review/tests
не создают второго владельца кода или второй бюджет. Sync-only поручение закрывает
назначенные source slices и их регрессии/передачу; владелец соответствующей product lane
закрывает общий продуктовый gate после интеграции. Неготовый вход другого владельца
фиксируется явно, независимые slices продолжаются. Полный B не объявляется готовым
по завершении только sync-среза, а полный WP-13 product campaign назначается явно.
Receipt handoff фиксирует producer/consumer, source и contract revision, полученное
поведение, evidence либо `NOT RUN`, недостающий вход и изменившиеся gates. Обычные
совместимые engineering choices не требуют повторного owner approval; материальные
изменения accepted scope/security/money/public release оформляются конкретно.

## 4. Общие пакеты

### WP-00

**Защитить исходное состояние.** Сверить branch/worktree и незакоммиченные данные;
сохранить точные refs, Git objects и recovery instructions. Восстановить baseline
в отдельной disposable директории и сравнить tracked tree. Не удалять пользовательские
datadir, volumes, restored services или историю. Для будущей DB migration отдельно
подготовить проверенный data backup/recovery: Git bundle его не заменяет.

### WP-01

**Использовать готовый аудит.** Выполнить команду START_HERE; ожидаемые 172+225=397
ledger rows, полный overlap/one-sided set из актуальных manifests и 0 unreviewed.
Сверить runtime baseline, полный source ledger и
execution map. Разложить свежий master/PR #20 delta по commits/paths/duplicates;
не переносить paused PR как один пакет. Сохранить source proof для retained fixes.
При новом upstream update повторно проверять новые источники/consumers; механизм
refresh сохраняет решения по неизменившимся SHA, но не переносит runtime PASS.

### WP-02

**Workspace, dependency и packaging.** Начать с qualified PR #23. Для остальных
crates применять [dependency matrix](./dependency-refresh-review.tsv): выбранные
patches, feature/MSRV/native/WASM/FFI matrix, `cargo metadata/tree` до/после,
актуальный advisory context. Не заменять Qaspa lockfile целиком и не приносить
Risc0/chacha consumer ради формального совпадения upstream lock.

Tonic/prost/workflow/TLS согласовать с WP-10.E; compression/concurrency с DB/P2P.
Проект объявляет Rust 1.88, поэтому более высокий MSRV — явно проверяемая часть
контракта, а не следствие того, что CI использовал новый stable. Проверить все
заявленные targets и feature combinations. Для package gate использовать настоящий
Cargo archive с обычной verification, byte identity MASM и Windows MSVC build.
SECURITY.md адаптировать под Qaspa disclosure policy без чужих reward promises.

### WP-07

**UTXO и mempool invariant.** WP-11.B владеет отдельными admission/bookkeeping
patches, WP-08 — единицами mass/fee/policy. Зафиксировать block-context coinbase,
maturity, active-spender ownership, orphan/dependency, duplicate transaction и
reorg behavior. Для каждого ingress RPC/P2P используется одна проверка admission.
Не называть удаление write-only `pool_unspent_outputs` исправлением доказанного
double spend; сохранить реально используемый spender index.

Вход: legacy WP-05 fixtures; новый tx class требует WP-06/DEC-02/03 contract.
Приёмка: block acceptance не сломан guard'ом mempool; parent/child removal,
revalidation/reorg и fee/budget accounting согласованы. Проверки `mining` и
`rpc-integration` в TEST_COMMANDS дополняются новыми точными assertions.

## 5. Consensus, database, P2P: технические карточки

Ниже конкретные source paths, действия и acceptance. Короткие source SHA
однозначно разрешаются полными SHA из implementation-map и canonical ledger.
Команды с пометкой existing проверены по исходникам как доступные targets;
будущие assertions нужно реализовать и выполнить. Они не объявлены уже пройденными.

### WP-03.IDENTITY

**Explicit chain identity and network contract**

- **Existing paths:** `consensus/core/src/network.rs`, `consensus/core/src/config/genesis.rs`, `consensus/core/src/config/params.rs`, `protocol/p2p/src/handshake.rs`, `protocol/p2p/src/convert/model/version.rs`, `protocol/flows/src/flow_context.rs`, `kaspad/src/args.rs`; coordinated address/wallet/RPC/service consumers belong to WP-10–12.
- **Implement:** inventory enum/Serde/Borsh/protobuf/address-prefix/port/DNS/genesis consumers. Implement the accepted immutable 32-byte Chain ID plus genesis fingerprint and a fresh independent no-premine B genesis. A dedicated enum or an overlay is an internal representation choice, not an alternative to that identity. Bind signing/replay context, peer handshake, database namespace and operator configuration to it; expected identity comes from trusted configuration, not automatic trust in a remote RPC response. Allocate exact identifiers/bytes only through the shared P0 contract.
- **Prerequisites/decisions:** WP-00/01 and P0/H1; DEC-01 maps to product D02/D07. Exact serialized identity and PQ output contract must settle before their public format/genesis freeze. D07 economic/difficulty parameters, D17 PoW/confirmation risk and D18 workload/hardware/bandwidth remain explicit closure items; they do not block independent identity fixtures. Preserve inherited economics for baseline regression, not as approved new B launch values.
- **Existing command, not run here:** `cargo test -p kaspa-consensus-core --locked network_id`; source contains `test_network_id_parse_roundtrip` and `test_network_id_parse`. This tests current representations, not a new chain identity.
- **New acceptance scenarios:** all node/client/service identity round trips; wrong genesis/Chain ID rejection, address mismatch, trusted-versus-observed identity, old supporting-profile config compatibility, separate DB namespace, cross-network signer refusal, network-specific port/DNS verification. Record exact expected IDs and network overrides; no generic Mainnet display-name substitution and no legacy UTXO migration into the new genesis.
- **Product boundary:** required B contract under [P0](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md) and [P2](../../product/phases/PHASE_2_MINING_NETWORK.md). Upstream TN10/TN12 genesis/schedules/seeders remain excluded according to their source dispositions; released B identity stays unchanged in first A.

### WP-05.BASELINE

**preserve DAG, DAA, rewards and legacy state**

- **Paths:** `consensus/src/processes/{difficulty,window,coinbase}.rs`, `consensus/core/src/config/params.rs`, `consensus/src/pipeline/header_processor/`, `consensus/src/pipeline/virtual_processor/`, `testing/integration/src/consensus_integration_tests.rs`, `testing/integration/src/consensus_pipeline_tests.rs`. Independent first-queue fixes also use `consensus/src/processes/pruning_proof/mod.rs`, `components/connectionmanager/src/lib.rs`, `testing/integration/src/daemon_integration_tests.rs`, `crypto/txscript/src/opcodes/mod.rs` and `math/src/uint.rs`.
- **Implement:** attach immutable legacy fixture hashes; capture selected-chain/UTXO/reward results; adapt only selected DAG/DAA/retention correctness deltas; make arithmetic bounds explicit; preserve BPS, subsidy/emission, maturity and PQ semantics in the baseline fixture profile. New B launch parameters remain product D07 inputs rather than inherited defaults. Previously present upstream work is retain/no replay.
- **Prerequisites/decisions:** WP-01 and buildable WP-02. DEC-01 for network-specific expectations; DEC-07 only for a launch decision if keeping kHeavyHash. Any changed DAA/economic rule needs an explicit recorded protocol choice.
- **Existing commands, not run here:** `cargo test -p kaspa-consensus --locked`; targeted integration filters `cargo test -p kaspa-testing-integration --locked difficulty_test`, `median_time_test`, `selected_chain_test`, `pruning_test`, `staging_consensus_test` (one invocation per filter). Named targets exist in source.
- **New acceptance scenarios:** old/new differential vectors; deterministic DAG ordering/DAA/PMT at boundaries; reorg and pruning-point state equality; coinbase block acceptance versus mempool rejection; overflow boundaries and resource bounds; PQ spend path unchanged. For the first queue, add focused genesis-pruning-point guard, closed shutdown-wakeup, correct output-count error and right-shift regressions at those actual paths. Readiness/notification warmup from `530402be` is partly present in master `625fba69`: compare its remaining cleanup against current source and test only the applicable residual delta, without replaying the whole patch. `cargo test -p kaspa-math --locked test_u128` is the existing math target; the broader consensus/txscript/integration commands need their new assertions, not only successful discovery.
- **MVP:** implement baseline fixtures and applicable ledger-selected correctness fixes now; green compile alone does not close the state/reorg gate.

### WP-06.PQ_SPEND

**Qaspa node-side PQ output/VM/consensus eligibility: отдельный пакет от Toccata.**

- **Исходники:** `crypto/mldsa/src/params.rs`, `crypto/txscript/src/{lib.rs,opcodes/mod.rs,script_builder.rs,script_class.rs,standard.rs}`, `consensus/core/src/hashing/`, `consensus/src/processes/transaction_validator/`, `consensus/src/processes/coinbase.rs`, `mining/src/mempool/{config.rs,check_transaction_standard.rs}`, `mining/src/block_template/`. Это Qaspa-specific работа, поэтому отсутствие отдельного upstream SHA не исключает её из плана.
- **Принятый contract direction:** [P0/D03–D06](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md) задаёт один compact ordinary/change/reward output и distinct versioned Qaspa verifier/template, chain-bound signing preimage, фиксированный nonempty context и квалифицированный hedged signer. Generic unrestricted ScriptHash сам по себе не обеспечивает этот контракт. Compact standard Bech32m — выбранное направление; digest construction/length, exact address/opcode/version/context bytes, RNG/API и resource constants ещё нужно зафиксировать и проверить. Общие выходы P0 — **planned** `docs/protocol/PQ_PAYMENT_V1.md` и `testing/fixtures/pq_payment_v1.json`; сейчас это не готовые normative artifacts и не вторая спецификация в этой карточке.
- **Suite:** квалифицировать условно принятый ML-DSA-44. ML-DSA-65 — optional researched alternative, если 44 не удовлетворит принятой security/resource цели; переход требует явного решения о материальном изменении. Сравнительный corpus допустим, но два production suites не являются обязательным scope.
- **Реализовать:** verifier dispatch, canonical output/witness builder, class detection и coinbase/template payout. Для нового public B применять strict-PQ eligibility на creation, spend, reward и block-consensus boundaries, включая unsupported monetary versions; одного mempool guard недостаточно. Сохранить historical ledger decision `4e8f3135`, source/serialized compatibility и legacy behavior в явно названных supporting/development profiles, без classical monetary fallback или переноса legacy UTXO в свежий B genesis. Раздельно ограничить class/version-aware VM element, полный script, relay scriptSig, mass/compute и block budget; согласовать единый contract с WP-10.B и WP-08.
- **Фактическая граница baseline:** `check_mldsa_signature` принимает signature 2,420 bytes, public key 1,312 bytes и `MlDsaLevel::Level2`. Для optional Level3/ML-DSA-65 params задают 3,309/1,952 bytes: signature+sighash=3,310 не помещается в текущий 2,500-byte push-element limit VM/ScriptBuilder; full signature+key reveal содержит минимум 5,261 raw bytes до framing/opcodes. Whole-scriptSig relay cap также 2,500. Это анализ альтернативы 65, не размер выбранного B witness; candidate 3,739/4,000 для 44 тоже не frozen constants. Одного wallet switch или глобального поднятия cap недостаточно.
- **Начать сейчас:** selected-44 corpus и размеры candidate witnesses, opcode/class registry, сохранённые baseline vectors, typed prototype и node/wallet harness. Для settled candidate slices не ждать готового WP-13 или полного P0 release freeze. DEC-04 нужен только для действительно выбранных Toccata/SMT/ZK rules; B→A сам по себе не выбирает эту runtime базу.
- **Приёмка:** existing Level2 и supporting-profile legacy golden vectors сохранены; selected compact contract проверен при настоящем transaction/block/reward admission; unsupported classes/versions и неверный suite/witness отвергаются на соответствующей consensus boundary; builder/VM/node/wallet согласны по bytes, size и mass. Full B monetary readiness требует WP-13 с WP-10.B/WP-11.C и independent cryptographic review. Первый A переиспользует released B output/signer/consensus/relay без нового opcode или скрытого upgrade.
- **Существующие targets:** `txscript`, `core`, `mining`, `wallet-integration`, `rpc-integration` в TEST_COMMANDS. Новый ordinary PQ output/VM corpus и production monetary tests ещё нужно реализовать; ignored ML-DSA fixture их не заменяет.

### WP-06.TXV1_VM

**versioned transaction, covenant, script and activation contract**

- **Core paths:** `consensus/core/src/{tx.rs,header.rs}`, `consensus/core/src/hashing/{tx.rs,sighash.rs}`, `consensus/core/src/config/params.rs`, `consensus/src/processes/transaction_validator/`, `crypto/txscript/src/{lib.rs,data_stack.rs,opcodes/mod.rs,script_builder.rs,standard.rs}`. Upstream adds/changes versioned Serde and metering paths; use the exact per-commit path manifest, not a broad directory overwrite.
- **Representative source bundles:** `e2b77bb8`, `3d33ae16`, `285fe070`, `66c91ce1`, `d0c5196a`, `93b641be`, `a692d578`, `337df1c7`, `4cf828f9`, `c5cd6be3`, `42282a2f`, `bac62c25`; KIP16/ZK and verifier follow-ups stay conditional on the full selected VM design. `af1b9724` is a decomposed 357-path merge, not a ready-to-replay package.
- **Implement:** freeze transaction/header/script versions and activation lookup context; define canonical txid/sighash/coinbase encodings and explicitly scoped supporting-profile v0 compatibility; enforce the selected public B strict-PQ monetary eligibility rather than inheriting unknown-version acceptance; reconcile opcode allocation with Qaspa ML-DSA including the actual `0xa7` collision and later `0xc0`/`0xc4` version allocation; adapt covenant fields only with matching wire/storage/client schemas; preserve mandatory PQ checks, error behavior and no classical fallback. Do not copy script-limit increases, signature standardness changes or public VM APIs independently.
- **Prerequisites/decisions:** WP-03.IDENTITY, WP-05.BASELINE and a reviewed feature dependency specification. DEC-04 chooses adoption/defer and Qaspa activation policy; DEC-02/03 settle PQ parameter/output/signature assumptions before encoding freeze. WP-08, WP-09 and WP-04 plus RPC/wallet codecs are co-requisites for activation, not circular prerequisites to drafting their code/tests.
- **Existing commands, not run here:** `cargo test -p kaspa-consensus-core --locked`; `cargo test -p kaspa-txscript --locked`; `cargo run -p kaspa-txscript --example kip-10 --locked`. Current tests do not establish acceptance of absent covenant/ZK functionality, and ignored ML-DSA tests must not be counted as executed.
- **New acceptance scenarios:** independent old/new txid and sighash goldens including coinbase; below/at/above activation and mismatched mempool/block POV; wrong opcode/script version, corrupt/wrong-level ML-DSA and no fallback; canonical full/optional protobuf/Borsh/JSON/WASM/PSKT round trips; independent verifier parsing/pricing review if KIP16 is selected.
- **MVP/revisit:** remain DEFER if DEC-04 selects a later upgrade; otherwise implement the complete coordinated bundle. Post-Toccata cleanup commits may remove compatibility paths only after Qaspa's own transition is qualified, never merely because upstream removed them.

### WP-08.MASS_POLICY

**PQ-calibrated resources, admission and selection**

- **Paths:** `consensus/core/src/mass/mod.rs`, `consensus/core/src/tx.rs`, `crypto/txscript/src/`, `consensus/src/processes/transaction_validator/`, `mining/src/mempool/`, `mining/src/block_template/`, `wallet/core/src/tx/`; use the source manifest for actual selector files.
- **Bundles:** `690cf0a9`, `a97d238f`, `2eca0d00`, `d312fd6a`, `d1e37613`, `53cb0f3e`, `ab4c51af`, `ee018ee6`, `04b0d135`, `1cad10c6`, `d3bf1778`, `f1370755`, `b32d832b`, `67686482`, `02dcf442`. Numeric upstream limits are not Qaspa decisions.
- **Implement:** separate consensus integer resource bounds from policy normalization; decide legacy SigopCount versus versioned ComputeCommit encoding; implement checked budget/accounting paths; keep admission, RBF, orphan retention, block selection and wallet fees in consistent units; measure signed Qaspa PQ payloads instead of transplanting upstream ZK/Schnorr prices or relay fee floors.
- **Prerequisites/decisions:** WP-05 baseline and WP-06.PQ_SPEND selected B PQ resource contract, or WP-06.TXV1_VM for selected Toccata rules; DEC-02/03 resource corpus and DEC-04 if adopting Toccata policy. Product D18 target workload/hardware/bandwidth is an input to candidate measurement design. Implementers calibrate resource/fee bounds from evidence within that accepted target and freeze them through P0-15; a new owner choice is needed only for a material departure, not routine compatible calibration. Neither the target nor numerical values are silently inferred from upstream.
- **Existing commands, not run here:** `cargo test -p kaspa-consensus-core --locked`; `cargo nextest run --workspace` is existing root CI, but has ignored/skipped scenarios and is not a PQ mass benchmark.
- **New acceptance scenarios:** actual signed selected-44 corpus and mixed input counts; measure 65 only if that optional alternative is researched; per-dimension/per-lane boundaries; zero/overflow and invalid cofactors; selection rollback/rejection accounting; pre/post activation and delayed mempool boundaries; RPC/P2P ingress parity; wallet-generated fee/mass equals node validation; benchmark minimum supported hardware and process memory.
- **Product boundary:** preserve current legacy policy in its supporting profiles; public B requires the accepted strict-PQ output/spend/reward contract and measured resources. Multidimensional/lane/gas changes remain conditional with the selected Toccata baseline; neither first A compatibility nor rejected upstream numerical policy silently enables them.

### WP-09.SEQCOMMIT_SMT

**persistent commitment state**

- **Upstream-only package paths:** `consensus/seq-commit/`, `crypto/smt/`, `consensus/smt-store/`; integration in `consensus/src/model/stores/smt_metadata.rs`, virtual/pruning processors and `protocol/flows/src/ibd/`. Qaspa baseline lacks the coherent package.
- **Bundles:** `fd6b386a`, `e17d2a6e`, `9fd35342`, `08d41eb5`, `97415b68`, `7a582973`, `72f814ed`, `a92c4f9f`, `16526b41`.
- **Implement:** domain-separated lane/context/activity hashes and validated root-bound caches; explicit deterministic duplicate update semantics; versioned fork/pruning stores; correct promotion/tombstone/resplit behavior; atomically coordinate consensus/state writes and cache visibility; persist import stability state and recovery rules. Include cumulative fixes, not just initial KIP21.
- **Prerequisites/decisions:** DEC-04 selected lane/state/activation design, WP-06 transaction contexts, WP-09.SCHEMA codecs and WP-04.P2P_IBD transport contract. These may be implemented in coordinated logical commits; activation waits for all gates.
- **Existing acceptance code:** upstream `consensus/smt-store/tests/integration.rs` has real fresh-DB export/import tests; `e17d2a6e` seed2/4/5 cases only export/recompute within the same store. No command against a missing Qaspa SMT crate is presented as runnable now.
- **New acceptance scenarios:** independent golden/differential oracle; seeded promotion/resplit through actual fresh-store import; root/readback/next-block equality; validated cache isolation; failed WriteBatch/cache and real process restart; pruning/reorg during export; interruption/restart cleanup; explicit exported-root equality after multi-node IBD. Repeating a hash calculation or comparing only DAA/pruning point is insufficient.
- **MVP:** conditional Toccata track; absence of a Qaspa consumer remains an explicit reason to defer isolated SMT/ZK fixes.

### WP-09.SCHEMA

**explicit database migration and recovery**

- **Paths:** `consensus/core/src/tx/serde_impl.rs` and `utxo/pre_toccata.rs` are upstream inputs; existing Qaspa stores include `consensus/src/model/stores/{utxo_diffs,virtual_state,utxo_set}.rs`, `database/src/{access,item,key}.rs`, `database/src/db/conn_builder.rs`; daemon metadata/DB epoch handlers are included via the exact path manifest.
- **Bundles:** `477027df`, `5ff8c8c6`, `aea66c80`, `44ffdd25`, `a92c4f9f`, with the KIP21 metadata format changes in `72f814ed`.
- **Implement:** write Qaspa-specific old-format fixtures for existing compact UTXOs and PQ state; choose explicit format tags/versioned keys and strict corruption errors; define migration transactionality, reader/writer locking, live/legacy precedence and startup recovery; make DB epoch/version guards reject unsupported upgrades and old-reader misinterpretation. Keep WAL identity/naming and Qaspa prefixes deliberate.
- **Prerequisites/decisions:** frozen affected transaction/state schemas, recovery bundle, DEC-04 activation/migration policy. `aea66c80` changes upstream DB epoch 6→7 but its foreign network schedule remains rejected; do not copy epoch numbers as a migration design.
- **Existing commands, not run here:** `cargo test -p kaspa-database --locked`; `cargo test -p kaspa-consensus --locked`. Upstream planted-legacy DB fixtures are inputs, not proof for Qaspa's different layout.
- **New acceptance scenarios:** old DB open/convert/restart, live+legacy coexistence, truncated/corrupt nested values, duplicate logical keys, mixed readers/writers, WAL recovery, disk-full/write failure at each conversion boundary, migration restart and supported rollback/rebuild rules. The upstream CachedDbItem fallback performs put then delete as separate operations and can migrate on constructor read; strengthen/qualify this explicitly.
- **MVP:** keep current schema unless a selected feature needs a migration. Post-activation rollback is a protocol compatibility decision, not merely replacing the binary.

### WP-04.P2P_IBD

**negotiated header/proof/state transport**

- **Existing paths:** `protocol/p2p/proto/{messages,p2p}.proto`, `protocol/p2p/src/{handshake.rs,convert/header.rs,convert/messages.rs,core/payload_type.rs}`, `protocol/flows/src/{flow_context.rs,lib.rs,ibd/flow.rs}`, current `v7/` and `v8/` flows. Upstream adds `v10/`, `v11/`, `ibd/{proof,trusted_data}.rs`.
- **Bundles:** `f94053a0`, `059d61ec`, `c338d495`, `f2f87ff6`, with SeqCommit pruning/state streaming inputs `16526b41` and `fd6b386a`.
- **Implement:** specify Qaspa version negotiation and message tags; retain baseline protocol-9/compressed and legacy-peer contracts until a deliberate transition; adapt compressed parent/header conversion with hash parity; define body/full-block serving behavior; implement bounded proof/trusted-data chunks, cancellation and backpressure with explicit cumulative memory/encoded-size limits; preserve PQ transaction/header identity and activation checks.
- **Prerequisites/decisions:** DEC-01 identity, DEC-04 activation plan, WP-06 header and WP-09 state/migration contracts. MSRV/dependency changes route through WP-02. Never import upstream TN12 version normalization.
- **Existing commands, not run here:** `cargo test -p kaspa-p2p-lib --locked`; `cargo test -p kaspa-p2p-flows --locked`; current library includes `echo::tests::test_handshake` (source path `protocol/p2p/src/echo.rs`). These do not prove future v10/v11 compatibility.
- **New acceptance scenarios:** legacy/current/new peer matrix, deterministic compressed-header round trip and hash equality, disconnect/reconnect, bounded malformed-message rejection, fresh/resumed IBD, clock-skew activation cutoff, pruning-point drift, no-progress timeout and cancellation, concurrent pruning, process RSS under slow consumers, root/UTXO equality after sync. Treat upstream 20 MiB as a sender target permitting an oversized single entry, not a hard frame cap; 1 GiB encoded proof size is not a process-memory limit.
- **MVP:** qualify existing transport for the chosen Qaspa identity and PQ spend. New protocols/chunking remain conditional; never increment only the protocol number or delete reachable old-peer paths prematurely.

### WP-04.UA_POLICY

**optional user-agent admission**

- **Paths:** `kaspad/src/args.rs`, `consensus/core/src/config/mod.rs`, `protocol/flows/src/{flow_context.rs,user_agent_rule.rs}`, `protocol/p2p/src/convert/{messages.rs,model/version.rs}`, crate/workspace manifests. The rule module is absent at Qaspa baseline.
- **Source:** `7b1e18cc`. Implement only after choosing configuration behavior: strict CLI/env validation versus runtime lossy parsing, allow/reject precedence, name/version normalization and UTF-8 truncation. Keep resource cost bounded.
- **Prerequisites/decision:** WP-03 identity and WP-02 MSRV/dependency compatibility; an explicit operator-policy choice, not a fictitious additional DEC-01–10. Upstream raises MSRV to 1.91, while Qaspa declares 1.88.
- **Existing baseline command:** `cargo test -p kaspa-p2p-flows --locked` (no UA-rule coverage exists in baseline).
- **New acceptance:** config round trips/failure policy; parser and precedence tests plus real inbound/outbound handshake compatibility, prerelease/build version handling, Unicode boundary and bounded cost.
- **MVP:** optional. Leave disabled/deferred without blocking core sync; implementing it does not require activating Toccata.

### WP-09.LOWIO

**optional measured RocksDB profile**

- **Paths:** `database/src/db/rocksdb_preset.rs`, `consensus/src/consensus/factory.rs`, `kaspad/src/{args,daemon}.rs`; source `2ea8e9d1`.
- **Implement:** adapt LowIo as an opt-in preset, preserve the existing default, forward budget/cache settings to metadata, active/staging consensus, index and migration opens; retain Qaspa WAL naming/codecs. Specify an aggregate process budget.
- **Prerequisites/decision:** known supported hardware and measured aggregate budget; ordinary engineering/operator choice, no required new product DEC. Depends on the selected database/storage matrix, not on Toccata activation itself.
- **Existing command:** `cargo test -p kaspa-database --locked test_preset_from_str` (parsing only).
- **New acceptance:** benchmark active+staging+index RSS/IO, block/cache budgets, sync/pruning throughput and restart/durability on minimum hardware. Upstream's capped memtable and separate block-cache allocations are per DB; no pre-existing measured 1 GiB process bound may be claimed.
- **MVP:** optional after measurement; source review or successful parsing does not enable it by default.

### WP-09.UTXO_INDEX

**versioned rebuild and pagination storage contract**

- **Paths:** `indexes/core/src/indexed_utxos.rs`, `indexes/utxoindex/src/{index.rs,update_container.rs,stores/indexed_utxos.rs,stores/store_manager.rs}`, upstream `stores/db_metadata.rs`, `database/src/{access,key,registry}.rs`, `kaspad/src/daemon.rs`; coordinate V2 RPC/WASM adapters with WP-10.
- **Bundles:** `7cc22fea`, `af6ff23a`; `4863866f` is an optional explorer acceptance-grouping consumer, not a consensus prerequisite.
- **Implement:** specify Qaspa SPK/PQ key layout and separate schema version; introduce an eight-byte DAA sort key only with deliberate rebuild/recovery; preserve V1 endpoints; define cursor/address ordering, duplicate addresses and reorg consistency; keep memory settings across reopen. Covenant index follows frozen covenant semantics, not the generic DAA index alone.
- **Prerequisites/decisions:** WP-09.SCHEMA, consumer contract from WP-10/12; DEC-04 for the covenant variant and DEC-08 for optional new explorer query scope, distinct from the minimal explorer already required for B. User approval/destructive rebuild policy must be explicit; don't silently reuse upstream `--yes` deletion behavior.
- **Existing commands:** `cargo test -p kaspa-utxoindex --locked`; `cargo test -p kaspa-testing-integration --locked test_utxo_index_view_tag_query` (current Qaspa behavior only).
- **New acceptance:** Qaspa old-index fixtures→rebuild, interruption/restart/rollback, empty/populated indexes, lock/memory parity, old API preservation, PQ/SPK variants, paginated multirange ordering and inclusive cursor, duplicate addresses, concurrent reorg and documented across-page consistency. Upstream changes index keys and rebuilds; its two/three-field fixtures do not prove in-place decoding of Qaspa old values.
- **MVP:** retain current index/API unless the agreed consumer needs V2; optional accepting-block explorer queries must not become a core launch dependency.

### WP-05.REWARD_CONTEXT

**internal context with stable public consumers**

- **Paths:** `components/consensusmanager/src/session.rs`, `consensus/core/src/api/mod.rs`, `consensus/src/consensus/mod.rs`, `rpc/service/src/service.rs`; source `36126503` and related reward-accounting inputs.
- **Implement:** specify unknown/out-of-retention Err versus known-unmerged None; replace internal color lookups only after merge-context reward accounting is equivalent; retain existing Qaspa public block-color/RPC consumers or supply an explicitly versioned adapter. The source commit removes an internal helper, not public RPC method IDs.
- **Prerequisites/decisions:** WP-05 baseline reward/reorg fixtures and WP-10 consumer map; DEC-03 applies only if changing PQ reward output semantics, not to this helper refactor itself.
- **Existing commands:** targeted consensus integration and RPC tests from their actual source modules; no nonexistent new reward-test executable is promised.
- **New acceptance:** retained/unknown/unmerged, selected-chain and blue/red merges, reorg and pruning retention, exact reward parity and unchanged RPC response/error contracts.
- **MVP:** can remain deferred while current consumers work; perform the replacement before deleting the helper, not as an isolated API cleanup.

### WP-06.ZK

**optional verifier contract and dependent script-builder SDK**

- **Upstream-only paths:** `crypto/txscript/src/zk_precompiles/{groth16,risc0}/`, `crypto/txscript/zk-sdk/`, `crypto/txscript/benches/{pricing,zk_precompiles}.rs`, `wasm/examples/nodejs/javascript/zkproof/`, plus `wasm/src/lib.rs` exports. Qaspa baseline lacks the selected verifier/SDK bundle.
- **Sources:** `10a4af3b`, `b97d1089`, `f1d1a1ae`, `72f814ed`, `a8951cd4`, `a41a333b`, `68bd2e91`. The SDK changes are downstream output of this contract, not independent wallet features.
- **Implement:** specify proof systems/tags, accepted field/point/receipt encodings, verifier/image/journal binding, meter charging and activation; integrate only the matching cumulative dependency set and reviewed parsing follow-ups. Then expose matching native/WASM script builders, including a deliberate dynamic-image-ID contract. Keep SDK receipt conversion and consensus verification distinct: `68bd2e91` moves SDK construction toward Groth16 while preserving the legacy native STARK consensus path; do not silently remove it or equate a successful SDK build with proof acceptance.
- **Prerequisites/decisions:** DEC-04 explicitly selects whether ZK belongs to the protocol upgrade; WP-06.TXV1_VM opcode/activation contract, WP-08 calibrated costs and WP-02 native/WASM dependency/toolchain matrix. Independent cryptographic review is an acceptance condition. Previously rejected standalone fixes for absent consumers must be reconsidered once a consumer is introduced.
- **Existing acceptance code:** upstream `crypto/txscript/zk-sdk/tests/r0_script_builder.rs` and verifier unit/fixture tests are source inputs. No command against these absent Qaspa crates is represented as currently executable. Existing `cargo test -p kaspa-txscript --locked` checks the current VM baseline only.
- **New acceptance scenarios:** independent valid/rejected proof vectors, exact field width and input arity, trailing-byte rejection, context/image/journal binding, meter accounting before variable decode, native/Node/browser parity, static/dynamic image builder equivalence to the selected verifier contract, legacy tag/path compatibility where retained and resource measurements on minimum hardware. These are defensive acceptance scenarios, not an instruction to reproduce third-party exploits.
- **MVP:** optional conditional track; defer with a named revisit trigger unless the owner selects the full verifier/activation/pricing bundle. It does not block a qualified PQ reward/spend MVP that does not use these proof systems.

## 6. Wallet, RPC, mining и services: технические карточки

### WP-10.A

**Independent wallet and client maintenance**

**Action:** PORT/ADAPT selected hunks after PR20 duplicate check.

**Sources:** `c7d73f25883123e3f7ba8a7c8a3d45380a230e84`, `3563f06ba48428de831e7b9d6b0d09beee89afd1`, `580fa8b5d5a66b55db368cd47781784b8b631222`, `cfafeb4c093fa37a303f1b9f19c58f986b870ce3`.

**Files:** `wallet/bip32/src/xprivate_key.rs`, `consensus/core/src/hashing/sighash_type.rs`, `rpc/core/src/wasm/message.rs`, `rpc/core/src/model/message.rs`, `consensus/client/src/serializable/numeric.rs`, `consensus/client/src/serializable/string.rs`, `consensus/client/src/transaction.rs`, `consensus/core/src/hashing/wasm.rs`.

**Implementation:**

- Fix xprv comparison to compare the other private key, retaining constant-time comparison and temporary-buffer clearing.
- Preserve all six exact native/WASM sighash mappings; intake an already-reviewed PR20 equivalent instead of duplicating it.
- Make TypeScript mempool request booleans match the existing mandatory Rust deserializer and update callers.
- Specify an intentional legacy JSON compatibility direction for Qaspa's existing mass field. Do not blindly rename it to upstream storageMass or introduce tx-v1 compute_budget.

**Dependencies:** WP00/01 exact refs and PR20 intake; WP03 network labels preserved; WP02 only if dependency changes are actually needed.

**Contract choices:**

- Which external JSON shapes must remain supported? Keep existing canonical output unless the API contract explicitly changes.

**Existing command IDs:** `bip32`, `rpc-unit`, `client-unit`, `wasm-existing`, `sdk-build`, `core-wasm-existing`. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- Equal keys compare equal; different keys with identical derivation metadata compare unequal.
- Six sighash values round-trip identically across Rust and WASM.
- Missing required booleans fail in the documented way; generated types require the same input.
- Numeric/string old JSON, absent optional fields and canonical output round-trip without changing transaction identity or Qaspa mass semantics.

**Exit:** Focused regression logs plus old/new caller compatibility, no protocol activation, no duplicate PR20 patch.

### WP-10.B

**Native PQ spending account, covered-key inventory, durable send and recovery**

**Action:** ADAPT the Qaspa-specific B monetary foundation; A later reuses it.

**Sources:** Current QASPA MLDSA/master/delegation/storage sources; the upstream generic wallet signer does not provide this account. This card consumes [P1](../../product/phases/PHASE_1_PQ_WALLET.md), [WALLET_RECOVERY](../../product/details/WALLET_RECOVERY.md) and H2/H4; it does not duplicate their backlog or define a second storage framework.

**Files:** `wallet/core/src/account/variants/mldsa_master.rs`, `wallet/core/src/account/kind.rs`, `wallet/core/src/storage/interface.rs`, `wallet/core/src/storage/keydata/data.rs`, `wallet/core/src/storage/local/{wallet,payload,cache,interface}.rs`, `wallet/core/src/tx/generator/{signer,pending,generator,mod}.rs`, `wallet/core/src/tx/mass.rs`, `wallet/core/src/utxo/scan.rs`, `wallet/core/src/rpc.rs`, `wallet/keys/src/keypair_mldsa.rs`, `cli/src/modules/account.rs`, `cli/src/modules/send.rs`. Ordinary payment keys are a distinct typed authority, not automatically the existing master/delegation account.

**Implementation:**

- Implement the shared compact-output/selected-44 signer contract, dispatching from consumed output and account type; an absent signer/key fails before submission. Carry actual class-aware framing, signature sizes, integer amount/mass/fee and change construction through coin selection and node validation.
- Reuse existing encrypted storage for a bounded inventory of independent random receive/change/reward keys, with one active profile writer and an authoritative payload/cache round trip. Persist key material and allocation state at the real durable flush/atomic-replace boundary before exposing a destination. An in-memory cache mutation or a queued save is not that boundary.
- Verify an independently retained backup covers the exact immutable key set and account/chain/suite/output interpretation before fresh allocation. Export/readback-or-import verification and the user's custody acknowledgement are distinct facts. Consume an already covered batch without demanding a new manual backup for every payment; a configured mining destination may be reused without generating a fresh key per block.
- On exhaustion or missing coverage, stop new-key operations while preserving existing funds, monitoring and recovery. For stale or uncertain restored journals, retain and scan all keys, including unpaid/zero-balance keys, and retire uncertain fresh allocation; chain silence does not prove a key was never exposed. An old seed/backup cannot recover independently random keys created later. Keep funds-key recovery, outgoing/invoice metadata and historical coverage evidence separate.
- Persist the outgoing operation before RPC: final signed bytes, the contract's txid/full-hash distinction, selected inputs/change, intent/profile/session/revision and possibly-submitted state. Timeout is not confirmed failure; reconcile or rebroadcast the identical bytes without automatic hedged re-signing, new inputs, fee bump or refund. Fence late async results and serialize cancel against the first submission attempt; do not hold the state-writer boundary during network waits.
- Bind one supported client send workflow to that same durable operation before submission, including concurrent first confirmation and a lost preparation response. Preparation alone does not broadcast. Resume saved operations after restart or a lost client handle; a deliberately separate payment requires its own action with related uncertainty disclosed. Keep preparation internal to ordinary send, without another manual step or client journal. First B excludes wallet RBF/fee-bump replacement and on-chain abandon; inherited node RBF admission is preserved. The owner-directed client clarification is [PR #28 at 70eda007](https://github.com/qaspa-org/qaspa/blob/70eda007e093b63418a0c9293527e5e73ea203ed/docs/product/details/WALLET_RECOVERY.md#52-scoped-handles-without-eternal-retry-logs), Draft when linked; consume its reviewed document revision once through the existing product intake, not as merged code or runtime evidence.
- Preserve generic Schnorr/BIP32 signing/restore and master/delegation payload compatibility in their named supporting profiles. They neither qualify the new ordinary PQ account nor permit classical monetary fallback in accepted strict-PQ public B. The direct-node wallet must start and recover without requiring explorer availability.

**Dependencies:** WP-03 identity/trusted network profile; WP-06.PQ_SPEND shared output/suite/preimage; WP-07 maturity; WP-08 mass/fee; recoverable UTXO discovery. P1-04/H2 storage/backup prototypes can start with synthetic test keys before funding. N consumes a covered payout destination to produce H3; only the later funded H4/restore qualification depends on that result, avoiding a wallet/mining cycle.

**Contract boundaries:** Accepted B-first/A-later and strict-PQ direction are already inputs. Freeze exact schema/bytes/context and supported platform/recovery behavior through P0/P1; record only material departures as new decisions. A uses the same B inventory, allocation and outgoing-send foundation, adding invoice behavior under P4. No new HD scheme, database/key server, backup cloud or distributed writer coordination is implied.

**Existing command IDs:** `wallet-unit`, `wallet-integration`, `pskt-native`, `rpc-integration`. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- Persist/export/verified-backup/import into a clean profile preserves the exact keys, public identity, spend authority and chain/suite binding, including payload/cache serialization.
- Every fresh receive/change/reward allocation is both durable and covered; crash/restart, stale snapshot, exhausted batch and failed verification cannot silently reuse an uncertain destination or lose retained keys.
- Every supported PQ input uses the selected signer; unsupported classes or missing keys fail explicitly. Actual signed multi-input size/mass/fee agrees with node admission and covered change selection.
- Concurrent first confirmation, lost preparation/send replies, delayed callback, profile switch and cancellation leave one recoverable outgoing operation; retry retains the original signed bytes and cannot silently create a different payment. A lost client handle with an intact wallet journal is recovered through saved operations; a genuinely missing journal retains the product recovery limitation. Qualify the selected real CLI/API entry point, not button disabling alone.
- H3 reward reaches maturity, is discovered by the real CLI, pays with change, is received/spent, and survives restart/clean restore/another spend on independent nodes. Missing explorer must not prevent the direct-node path.

**Exit:** H2 operation/coverage proof and H4/WP-13 production wallet/CLI money path plus failure/recovery cases. Primitive, master-account, helper-wallet and mock tests are supporting evidence; none substitutes for the funded production path.

### WP-10.C

**Master/delegation and wallet lifecycle preservation**

**Action:** KEEP_QASPA plus narrow corrections from separate intake.

**Sources:** `03ae4a17a4f9952cb7f00f25fb75dd31ce24ea6d`, `fb315c7df9d1f3a43b161dffd614b448ae761775`, PR20 current head must be refreshed.

**Files:** `wallet/core/src/wallet/mod.rs`, `wallet/core/src/account/variants/mldsa_master.rs`, `wallet/core/src/account/variants/stealth.rs`, `wallet/core/src/tests/account_mldsa_master.rs`, `wallet/core/src/tests/mldsa_master_payload.rs`, `wallet/core/src/tests/delegation_unit.rs`, `testing/integration/src/airgap_mldsa.rs`.

**Implementation:**

- Retain versioned delegation/master payloads and notification semantics during upstream wallet API changes.
- Review and isolate the paused PR20 watcher weak-reference/shutdown, arithmetic, key-lifetime and reload corrections before integration.
- Maintain explicit online/offline derivation policy and account/network binding through restore, revoke and reconnect. Coordinate profile writer/session boundaries with WP-10.B while preserving master/delegation as distinct authority; this source-preservation card does not make those accounts ordinary public B payment accounts.

**Dependencies:** WP02 crypto dependency compatibility; WP03 identity; WP06 key/anchor/delegation contract.

**Contract choices:**

- Offline auto-derivation and expiry/renewal behavior require a documented policy; do not infer consent from an existing helper.

**Existing command IDs:** `wallet-unit`, `wallet-integration`. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- Watcher stops on lock/close, is restartable and does not retain the wallet after shutdown.
- Payload old/new fixtures round-trip with precise version rejection and no partial mutation on error.
- Revocation, repeated apply and account/network mismatch leave consistent persisted and published state.
- Failure paths drop owned secret buffers according to the reviewed ownership contract; source checks do not certify all external crypto copies.

**Exit:** Current-head lifecycle tests, persisted-record compatibility and independent crypto review for changed security assumptions.

### WP-10.D

**Optional Flutter bridge and backup integration**

**Action:** ADAPT; preserve UI source for a separately selected product. Flutter is outside the accepted default B/A scope and does not block it.

**Sources:** `0f37a8159085fcb2d13d4375c780e008b56ee2f4`, `d14f1ec3a31b8f746352c5cf819c7f1281b681e3`.

**Files:** `wallet/flutter/packages/core/wallet_rust_bridge/lib/src/wallet_bridge.dart`, `wallet/flutter/packages/core/wallet_rust_bridge/lib/src/native/wallet_bridge_native.dart`, `wallet/flutter/packages/core/wallet_rust_bridge/lib/src/web/wallet_bridge_web.dart`, `wallet/flutter/packages/core/wallet_data/lib/src/repositories/wallet_repository_impl.dart`, `wallet/flutter/packages/features/onboarding/onboarding_domain/lib/src/usecases/create_wallet_usecase.dart`, `wallet/flutter/packages/features/onboarding/onboarding_presentation/lib/src/stores/onboarding_store.dart`, `wallet/flutter/apps/mobile/lib/src/app_module.dart`.

**Implementation:**

- Implement the selected platform bridge and explicit lifecycle initialization through the existing repository/usecase boundary.
- Bind the exact backup mnemonic displayed/verified by onboarding to wallet creation; eliminate independent regeneration inside createWallet.
- Use integer amount parsing/rounding rules shared with Rust; bind async results/events to the selected account and network.
- Use the authoritative address parser and wire lock/pause/close callbacks; keep generated/cache artifact hygiene.

**Dependencies:** WP-10.B production wallet API; WP-10.C lifecycle; explicitly selected supported UI platforms if Flutter work is commissioned.

**Contract choices:**

- Preserve the accepted full B scope and later A. CLI is the initial wallet surface; adding specific Flutter platforms is a separate scope decision, not a choice to remove B network/ASIC/services gates. Preserve the UI source and future bridge/recovery gates without claiming readiness.

**Existing command IDs:** `flutter-existing`, `flutter-app`. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- Real bridge create/backup/clean restore yields identical address/account identity.
- No second mnemonic is generated after backup verification; errors preserve a recoverable state.
- Amount strings convert exactly at supported precision and overflow boundaries.
- Late events from the previous account/network cannot update the active account; lock/pause/close disconnect subscriptions and protect secrets.

**Exit:** New real-bridge integration tests on every claimed platform plus a clean-profile restore scenario; mock/module tests are supporting evidence only.

### WP-10.E

**RPC compatibility and transport migration**

**Action:** ADAPT compatibility slices; DEFER coordinated ABI/TLS until its matrix passes.

**Sources:** `4969c6c31bec6a1a31e17c2e8a43532e17834240`, `b8146b472d9fc40dbc8d20a548427884e1972d1e`, `4edcbbccb449f84832afb1ca157904b35f37d006`, `f643baf49ce7e35c30f22e1f29c7f10774fb1c34`.

**Files:** `rpc/core/src/model/optional/block.rs`, `rpc/core/src/model/optional/header.rs`, `rpc/core/src/model/optional/tx.rs`, `rpc/grpc/core/proto/messages.proto`, `rpc/grpc/core/proto/rpc.proto`, `rpc/grpc/core/src/convert/message.rs`, `rpc/wrpc/client/src/client.rs`, `rpc/wrpc/client/src/resolver.rs`, `rpc/wrpc/server/src/service.rs`, `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml`, `wasm/build-release`.

**Implementation:**

- Maintain a Qaspa method/tag/version registry before modifying gRPC/wRPC/JSON/Borsh schemas.
- Retain explicit optional-model version rejection; reject the unversioned-deserialization cleanup f643baf4.
- Split transport/tonic/prost/serde and workflow/WASM/TLS migration into reviewable commits with one documented feature matrix, preserving existing caps and Qaspa extensions.
- Regenerate service/client protocol bindings only from the agreed schema and preserve the Qaspa getrandom/WASM setup.

**Dependencies:** WP02 exact dependency/feature graph and supported MSRV; WP03 network/version contract; WP09 storage fields where surfaced.

**Contract choices:**

- Define and test the supported native/Windows/Node/browser matrix and TLS root/provider choices, preserving existing behavior by default. A changed public compatibility promise requires the corresponding product contract; ordinary compatible dependency choices do not need a new owner gate.

**Existing command IDs:** `rpc-unit`, `rpc-integration`, `sdk-build`, `wasm-existing`, `api`, `indexer`. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- Old-client/new-server and new-client/old-server serialize known versions consistently and reject unknown versions intentionally.
- All required TLS provider/root/feature combinations start without provider conflicts and reconnect/close cleanly.
- Generated Go/Python/TypeScript consumers retain Qaspa custom fields, addresses and notifications.
- No silently dropped optional covenant/PQ fields or incorrect casing/null/default semantics.

**Exit:** Versioned fixture corpus plus native/Windows/Node/browser runtime matrix and all consumer adapters at one integration SHA.

### WP-10.F

**Deferred covenant/PSKT/WASM transaction surfaces**

**Action:** DEFER with coherent consensus/serialization bundle.

**Sources:** `3d33ae16d413fef929f989e886a7df0fc3ff15c3`, `65121fb058a6696786c9e7de152431773dbe4f84`, `596f37c2f724efddec0943fc3f1992662d0ece4a`, `c11f7a610065ae138d31c58994f69c4b0cfc4516`, `ae36a9419fa8d8ab08f054c811ba427ec557a9c9`, `c53a83bf4829d430d5179fd02f6d756dab782028`, `bbadf5e5717042ad30634f389505a3e2f8b6902a`, `9fdbaf1b1886fb5742783d2da73c36239bd6f272`, `cbb0fdb1a729922afdfa1b1729340d81efa3abe3`, `5e2fd7bd14bb9783e9ead229e89eddf9df35834c`, `c1d8189303cd9cacbb39ef326ac4aa23a5971a70`, `2aec19dbbb9579474a2338192c0294197266eab5`, `12db0f35d4bba48cf9962f59cc27d5adb5ae6324`, `9bd6581b9c25cb0940856d136924b1c644e4042e`.

**Files:** `consensus/client/src/transaction.rs`, `rpc/core/src/model/verbosity.rs`, `rpc/core/src/model/optional/tx.rs`, `rpc/core/src/convert/tx.rs`, `wallet/core/src/tx/generator/mod.rs`, `wallet/core/src/tx/payment.rs`, `wallet/pskt/src/pskt.rs`, `wallet/pskt/src/bundle.rs`, `cli/src/modules/pskb.rs`, `crypto/txscript/src/wasm/opcodes.rs`.

**Implementation:**

- Only after tx-v1/covenant contracts are approved, propagate bindings through both converter directions, payment, generator, PSKT and WASM.
- Repair the reviewed RpcTransactionOutputVerbosity v2 writer/reader mismatch before exposing the bundle.
- Define mutable binding/transaction identity lifecycle, no-partial-mutation errors and explicit script-builder version/flag defaults.
- Treat non-SIGHASH_ALL PSKB signing as an independent opt-in policy decision; keep the current conservative default unless approved.

**Dependencies:** WP04/05 Toccata/VM activation decision; WP06 Qaspa opcode/PQ signing contract; WP08 versioned mass/fee; WP09 UTXO/storage schema; WP-10.E versioned consumer contracts.

**Contract choices:**

- Adopt or continue deferring the coherent covenant/tx-v1 surface.
- Any alternative signing mode requires reviewed user-visible commitment semantics, not a hidden compatibility flag.

**Existing command IDs:** `pskt-native`, `wasm-existing`, `client-unit`, `rpc-unit`, `rpc-integration`. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- Legacy v0 hashes and encodings remain byte-compatible.
- Absent/null/present covenant fields survive native/JSON/Borsh/gRPC/wRPC/WASM/PSKT round-trips.
- Malformed transitions leave the original object unchanged, and mutable output edits cannot leave a stale cached transaction identity.
- Signer policy is explicit and PQ output paths do not use upstream Schnorr-only load-generation assumptions.

**Exit:** Cumulative protocol/client/wallet corpus passes after all prerequisites; no isolated opcode or SDK patch may advertise an unimplemented consensus feature.

### WP-10.G

**Deferred query APIs and index consumers**

**Action:** DEFER dependent APIs; selected reward API is ADAPT.

**Sources:** `7cc22feadb36cbb9678bffed5896aebe1a30b14d`, `af6ff23a0b3e8271407da3203ce4017dd188d7ec`, `2787953efb84d58f5cdda282953e60bea7da253b`, `895766fd6e882e5ebf1ede74f9de610d616afa14`, `770e3e9d4fd29e56869646193308bf39aeeac3e2`, `36126503b812a5ea2e1a673cd3beea111a715e35`, `4863866fce8439d0305b410fc4d802e7261d54d0`.

**Files:** `indexes/utxoindex/src/stores/indexed_utxos.rs`, `indexes/utxoindex/src/update_container.rs`, `indexes/core/src/indexed_utxos.rs`, `rpc/core/src/api/ops.rs`, `rpc/core/src/model/message.rs`, `rpc/grpc/core/proto/messages.proto`, `rpc/service/src/service.rs`, `testing/integration/src/rpc_tests.rs`, `wallet/core/src/utxo/sync.rs`, `wallet/core/src/events.rs`, `wallet/core/src/wasm/notify.rs`.

**Implementation:**

- Take pagination as a storage/schema/rebuild plus API package, with Qaspa script-version/PQ variants preserved and V1 retained.
- Specify cursor order, duplicate-address semantics, inclusive next cursor and consistency under reorg before implementation.
- Add reward info with noncolliding IDs and the agreed consensus merge context; retain legacy block-color consumers until replacement is verified.
- Add lane-proof/SMT progress only with actual KIP21 state; add accepting-block grouping only when an identified explorer consumer needs that contract.

**Dependencies:** WP09 approved index schema, WAL/rebuild/rollback and cursor contract; WP04/05 SeqCommit/SMT for proof/progress; Consensus merge-context contract for reward query; WP-10.E wire registry.

**Contract choices:**

- Select required MVP consumers for pagination/reward/acceptance grouping; optional API utility is not a consensus requirement.
- Choose across-page snapshot versus documented best-effort consistency and client restart behavior.

**Existing command IDs:** `rpc-unit`, `rpc-integration`, `indexer`, `explorer-unit`. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- New index reconstructs Qaspa values losslessly; interrupted rebuild and restart recover without deleting consensus or wallet data.
- Static pagination has no missing/duplicate rows; duplicate-address/reorg behavior matches the written contract.
- Unknown, pruned, known-unmerged, blue/red and selected-parent reward states return the agreed distinct results.
- Older nodes without SMT log lines remain valid wallet-sync consumers.

**Exit:** Storage owner signs off the schema/recovery corpus, RPC owner validates wire compatibility, and the actual consumer confirms behavior.

### WP-11.A

**Independent Stratum resource and lifecycle hardening**

**Action:** PORT/ADAPT narrow upstream constituents; no monolithic merge replay.

**Sources:** `3cef6adaf2c79cfa34704070a49fe10d712b5729`, `d7f9b1590ca68c95ebe9f7242b822ecdf867de7e`, `a07d8b38d45f38a02a1f35f601e874358f6c7846`, `78fc1c16d9ae99f7ae788c52a6f88ef7ebc0c03d`, `7de0d4ac4013b2081f3c3c924109a8f2e7824432`, `2a47b2496b93160e91a064ad0cb1a9f40c8b12f2`, `0ae28f939e61994a11eb8eb6dd775255e2924afb`, `34b6c3fe93edc765cd40af01d4a6c30dc7c55cad`.

**Files:** `bridge/src/stratum_listener.rs`, `bridge/src/stratum_context.rs`, `bridge/src/client_handler.rs`, `bridge/src/default_client.rs`, `bridge/src/share_handler.rs`, `bridge/src/prom.rs`, `bridge/src/hasher.rs`, `bridge/src/inprocess_node.rs`, `bridge/src/tests.rs`, `bridge/static/js/dashboard.js`.

**Implementation:**

- Bound line accumulation before append and cleanly terminate out-of-contract sessions while preserving legitimate fragmented miner traffic.
- Apply checked target/difficulty arithmetic from the narrow reviewed slice, retaining supported-miner target semantics.
- Add the checked extranonce-size handling at both Bitmain subscribe/update response sites in `default_client.rs`; retain normal response encoding and return a controlled error for invalid configuration.
- In `inprocess_node.rs`, check FD-limit conversions, subtraction and the positive remaining budget before node startup; preserve ordinary configured-node behavior.
- Combine authenticated worker session initialization, stable label assignment and non-creating VarDiff lookups with bounded metric lifecycle.
- Handle per-block series retention separately from worker/session identity; preserve Qaspa authorization and duplicate-share accounting.

**Dependencies:** WP00/01 intake of overlapping PR20 fixes; WP03 chain/worker/payout identity; Supported client frame/target measurements.

**Contract choices:**

- Define TOTAL SPM as aggregate throughput or mean displayed-worker rate before considering 34b6c3fe; do not silently relabel a semantic change.
- Set and validate legitimate frame/connection/series budgets from measured supported-client behavior; preserve compatibility. Upstream constants are candidates, and routine bounded implementation choices are the maintainer responsibility.

**Existing command IDs:** `bridge`. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- Deterministic parser fixtures cover ordinary fragmentation and exact bounds without unbounded retained state.
- Session authorize/reconnect/rename/prune does not double-count or lose valid shares; lookup-only paths do not recreate removed workers.
- Checked difficulty conversion handles representable edge values without panic while matching ordinary targets.
- Both extranonce response paths retain valid client behavior and reject invalid configured sizes predictably. FD conversion/budget failures occur before starting the in-process node; valid budgets preserve the configured resource allocation.
- Bounded series removal preserves live metrics and dashboard data under deterministic lifecycle tests.

**Exit:** Focused unit/lifecycle evidence and supported software-client regression, followed by actual hardware qualification in WP-11.C.

### WP-11.B

**Mempool/template and fee policy integration**

**Action:** PORT coinbase guard; ADAPT bounds; DEFER activation/economic bundle.

**Sources:** `eb0a856d4e1ef9d884c5997bc43408091f5a5632`, `778b21e2700f458e24b93ece53346643763b5d12`, `bb738ee0d789344234666e4497864a2086f0f4a2`, `7743351c592cb3b4db4a2d22a25599618f64b49a`, `d1e3761328c76efc63e25cd532c72914aae567e4`, `53cb0f3e7d91a9f52fd41d422af74aff8d3bd21c`, `ab4c51afde90dc6e0bce3f782d0a18af5da29434`, `ee018ee6a04fd218db0cba02d63c64f73cc0ef6a`, `02dcf442e6a33e275760af02c025addb027bf18b`, `04b0d135f8c8023676ea74dcf496c99d5d0bc2a5`, `d3bf177869d6c01548e25908dd2a96c6d8eb0250`, `1cad10c61bd3d4b055e0a9a6f8df9f83e5c9dd03`, `b2d8759c5408cdea9c6ce4306d0285e4cdafa0d2`.

**Files:** `mining/src/mempool/validate_and_insert_transaction.rs`, `mining/src/mempool/check_transaction_standard.rs`, `mining/src/mempool/config.rs`, `mining/src/mempool/model/transactions_pool.rs`, `mining/src/mempool/model/orphan_pool.rs`, `mining/src/manager.rs`, `mining/src/manager_tests.rs`, `rothschild/src/main.rs`, `mining/errors/src/mempool.rs`, `mining/src/mempool/populate_entries_and_try_validate.rs`, `mining/src/mempool/model/utxo_set.rs`.

**Implementation:**

- Add the isolated coinbase admission invariant and selected bounds checks while preserving valid block coinbase processing.
- Remove write-only stale bookkeeping only after all current consumers are checked; preserve the active spender/reorg index.
- Keep version relaxation, lane/gas selection, relay fee, RBF and standard/orphan mass settings with the approved Qaspa activation/economic package.
- Only adapt the Rothschild lane/covenant workload generator after its produced transactions use approved Qaspa signing and mass rules.

**Dependencies:** WP07 admission/UTXO invariants; WP08 explicit PQ mass, minimum fee and resource budgets; WP04/05 activation/version rules for deferred policy; WP-10.B signer for load-generation qualification.

**Contract choices:**

- Before changing consensus/economic or publicly promised relay policy, record the selected measured Qaspa contract under DEC-02/03/04. Independent admission/bounds fixes preserve current policy and proceed separately; upstream numerical values and foreign TN12 defaults are not automatic choices.

**Existing command IDs:** `mining`, `rpc-integration`. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- Coinbase is rejected at all transaction ingress routes, with no insertion, while block acceptance is unaffected.
- Supported PQ spends survive standard policy; invalid or unsupported transactions return documented errors.
- Template selection/reorg/RBF preserve conflicts and budget constraints at the chosen activation boundary.
- Load generator produces valid chosen-version transactions and records actual acceptance, not just sends.

**Exit:** Cross-component policy vectors and real template/admission results; defer the entire economic slice until its prerequisites are met.

### WP-11.C

**Real PQ rewards, early wallet funding, network and hardware qualification**

**Action:** ADAPT Qaspa payout and qualify the selected network/PoW contract; retain unrelated source/history.

**Sources:** QASPA reward/coinbase/Stratum sources and [P2](../../product/phases/PHASE_2_MINING_NETWORK.md), consuming P0/H1 and P1-04/H2. This card implements N's part of H3/H4; it does not wait for every wallet or hardware scenario before producing early funding.

**Files:** `consensus/src/processes/coinbase.rs`, `rpc/service/src/service.rs`, `bridge/src/kaspaapi.rs`, `bridge/src/share_handler.rs`, `testnet/miner_agent/src/config.rs`, `testnet/miner_agent/src/main.rs`, `testnet/miner_agent/src/miner.rs`, `testnet/miner_agent/src/stratum.rs`, `testing/integration/src/rpc_tests.rs`.

**Implementation:**

- Connect template and every applicable blue/red/non-DAA reward branch to the shared compact PQ payout contract. Use a destination already durably stored and verified as covered by WP-10.B/H2; raw large ML-DSA key inclusion is not a substitute for the accepted compact output.
- Produce H3 early: a real node/template accepts a real mining reward, with exact identity, amount, script/outpoint, accepting context and maturity condition. Keep an independent expected reward ledger and actual UTXO entry DAA score; a block header's score alone is not the spend-maturity authority. No classical faucet, preallocation or direct DB insertion substitutes for this funding path.
- Bind jobs and results to network/profile, node, template, payout destination and configuration; invalidate affected jobs when that contract changes. Qualify solo/Stratum configuration, reconnect and task shutdown. Distinguish accepted shares, node-accepted blocks and mature wallet-owned rewards in logs and accounting.
- Exercise P2 DAG/reorg/partition/restart/IBD scenarios on the integrated source. Qualify an actual named ASIC model/firmware before full public B acceptance; software miners and simulation cover earlier milestones. Hardware availability does not block independent wallet, service or local network implementation.

**Dependencies:** H1 settled identity/output/resource contract, H2 covered test payout destination, WP-07 maturity and WP-08 resources; WP-11.A compatibility corrections as applicable. H3 unblocks WP-10.B's funded H4/restore proof. Full H4, remaining P2 gates and physical ASIC evidence join at release rather than forming prerequisites for each other's first implementation.

**Contract boundaries:** Accepted full B includes actual ASIC qualification. Record the supported model/firmware and selected D07 network/economic parameters; close D17 PoW/hashpower/confirmation risk and measured workload budgets before public launch. Development overrides are explicit evidence, not approved production defaults.

**Existing command IDs:** `controller-miner`, `rpc-integration`, `bridge`; `pool-integration` remains an optional existing classical consumer diagnostic, not a PQ reward gate. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- Compare all reward branches against an independent expected ledger: value, script, outpoint, accepting context, reorg state and eventual spendability, not only a block hash or aggregate balance.
- Check maturity immediately before, at and after the actual UTXO-entry boundary. The existing immature predicate is `entry.block_daa_score + coinbase_maturity > pov_daa_score`; preserve its baseline behavior and use the selected profile's parameters.
- H3 produces a real covered PQ reward; H4 real CLI discovers/spends it, peers agree, clean restore recovers the retained keys/state and spends again.
- Changed node/profile/payout/template invalidates affected jobs; actual hardware target/job/accepted/rejected/stale-share behavior matches the bridge contract and cannot be confused with a confirmed owned reward.
- Shutdown/reconnect and network recovery preserve worker/task/resource accounting and leave an explicit final state.

**Exit:** H3 reusable funding receipt, full P2/H4/WP-13 qualification and device-specific hardware record for full B. Simulator, faucet funding and compilation alone cannot satisfy the reward or hardware claim.

### WP-12.A

**Required B API/indexer/socket/explorer and operator contract integration**

**Action:** KEEP_QASPA source; ADAPT affected adapters and isolated corrections. Minimal explorer/operator services are already in full B scope; optional new index/query products are a separate question.

**Sources:** `a1702cfcdf32b947b79afafb1d37b323cf25e0a5`, `8d4aeb8f34e4fc046c0b70064a780e79414ab47e`, PR20 paused intake; [P3](../../product/phases/PHASE_3_SERVICES_RELEASE.md) and [CHAIN_ACCOUNTING](../../product/details/CHAIN_ACCOUNTING.md) define H5 and release behavior.

**Files:** `services/api/cmd/api/main.go`, `services/api/internal/platform/httpserver/server.go`, `services/api/internal/platform/httpserver/middleware.go`, `services/api/internal/platform/kaspad/client.go`, `services/api/internal/platform/kaspad/protos/rpc.proto`, `services/indexer/main.py`, `services/indexer/BlocksProcessor.py`, `services/indexer/VirtualChainProcessor.py`, `services/indexer/TxAddrMappingUpdater.py`, `services/indexer/helper/KeyValueStore.py`, `services/indexer/stealth_enricher.py`, `services/socket/main.py`, `services/socket/server.py`, `services/explorer/app/config.ts`, `services/docker-compose.yml`, `services/e2e-tests/explorer/conftest.py`.

**Implementation:**

- Build the service-to-node identity/RPC/proto/version/output table and adapt only affected consumers. Preserve exact integer amounts and the selected entity/txid/outpoint/full-witness-hash distinction. Define accepted-state authority separately from block appearance, current UTXO state and historical observations.
- Commit authoritative acceptance effects and their covered progress prefix consistently before advancing durable cursors. Represent missing raw dependencies, incomplete mapping or history coverage explicitly; missing data is not zero balance or ready/complete. Qualify overlap of backfill and live updates, reorg, restart and quiet-tail behavior.
- Register configured API routes independently of transient async node connection; readiness must distinguish DB/node availability and actual index/coverage progress. Intake focused trusted-proxy, request/lifecycle and readiness fixes from PR20 once with source proof; the paused PR is not a wholesale approved package.
- Drive REST, real Socket.IO subscriptions and browser amounts/network/status from one schema and shared H3/H4 fixture IDs. The existing controller/software-miner harness may produce P3-05 fixtures; do not defer it together with optional pool accounting or invent a second unexplained wallet set.
- Qualify the actual transparent PQ B profile and operator recovery/release rehearsal. Existing legacy/devnet or `VITE_ENABLE_STEALTH` service runs are baseline regressions, not evidence of B PQ qualification or A privacy. Keep the core indexer/API/socket unchanged for first A compatibility proof; optional A presentation changes have separate regression evidence.

**Dependencies:** WP-03 trusted identity; WP-09 current index/recovery contract (new V2 only if consumed); WP-10.E compatibility; shared H3/H4 facts and H5 semantics. Parser/expected-data/orchestration work can start before funded H4 and before physical ASIC availability. Source/path intake of the current PR20 head remains separate.

**Contract boundaries:** Preserve the accepted minimal B service/release scope; settle exact readiness, coverage and supported operator behavior through P3/D11–D13. Ordinary compatible adapter choices proceed locally. Preserve every restored source tree even where an optional deployment remains deferred.

**Existing command IDs:** `api`, `api-integration`, `indexer`, `explorer-unit`, `explorer-types`, `service-e2e`, `explorer-browser`. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- Delayed node startup does not permanently remove routes. Node/DB loss, incomplete index/history and recovery produce the agreed distinct readiness/coverage states.
- Independent fixtures reconcile exact accepted transactions, IDs/outpoints, amounts and checkpoints after overlap, reorg, restart and reconnect; no cursor advances beyond its durable complete effects.
- Real Socket.IO events reach a real browser using the same H3/H4 money fixtures and accurately describe network, acceptance, balance/history and incomplete coverage.
- Logs/public views expose no wallet secrets or unsupported privacy claims; generated bindings and service versions refer to the exact integration source.
- First A uses the actual released B node/core-service artifacts and unchanged public-money semantics, with optional UI differences measured separately.

**Exit:** Isolated B-profile node→indexer→Postgres→REST→Socket.IO→browser evidence, operator restart/recovery and P3 release artifacts, with known fixtures and no skipped mandatory step or fallback success. Root Rust CI and restored-source provenance alone do not close these gates.

### WP-12.B

**Pool, faucet and controller deployment boundary**

**Action:** KEEP_QASPA; pool accounting and public faucet are outside the accepted default B/A scope unless separately selected. Reuse controller/software-miner fixture work needed by P2/P3 independently of that optional product choice.

**Sources:** `8d4aeb8f34e4fc046c0b70064a780e79414ab47e`, `a1702cfcdf32b947b79afafb1d37b323cf25e0a5`.

**Files:** `services/pool/src/wallet/infrastructure/kaspa-wallet.adapter.ts`, `services/pool/src/payment-main.ts`, `services/pool/src/stratum/server.ts`, `services/pool/src/config/schema.ts`, `services/faucet/src/features/claim/infrastructure/kaspa/tx_builder.rs`, `services/faucet/src/features/claim/infrastructure/kaspa/client.rs`, `services/faucet/src/bootstrap/di/kaspa_registry.rs`, `services/faucet/tests/e2e/common/setup.rs`, `testnet/controller/src/api/handlers/miners.rs`, `testnet/controller/src/api/handlers/nodes.rs`, `testnet/controller/src/docker/client.rs`, `testnet/compose/docker-compose.devnet.yml`, `testnet/Makefile`, `services/faucet/Cargo.toml`, `services/faucet/Cargo.lock`.

**Implementation:**

- Preserve restoration provenance/licenses and separate root workspace tests from standalone Go/Python/Node/faucet workspaces.
- For PQ payout claims, replace or extend the present classical signing adapters using the approved wallet contract; otherwise preserve them as classical-signing consumers without PQ payout qualification and keep them outside the qualified PQ payout scope. If release scope selects testnet-only deployment, record and enforce that restriction separately; classical signing alone does not establish it.
- Make controller/miner API schemas, network config, lifecycle and deployment paths agree; fix legacy repos/qaspa-pool references before presenting make targets as runnable instructions.
- Pin and review standalone dependency/lock inputs; provide isolated data directories and explicit readiness assertions.

**Dependencies:** For a newly selected pool/faucet product: WP-12.A contracts, WP-11.C payout and WP-10.B PQ signer, plus WP-02 standalone dependencies. Controller/config/orchestration slices serving required P2/P3 fixtures depend only on the actual contract they consume and may start earlier.

**Contract choices:**

- Preserve the default exclusion of pool accounting/public faucet while retaining their source and future qualification gates. A material scope extension must specify payout algorithms and deployment trust boundaries. Controller use for required test fixtures does not imply a public controller deployment or pool inclusion.

**Existing command IDs:** `pool-unit`, `pool-integration`, `faucet-http`, `controller-miner`. Exact cwd, commands and limitations: [TEST_COMMANDS.md](./TEST_COMMANDS.md).

**New assertions to implement and execute:**

- Pool shares, accepted block accounting and each actual payout reconcile to the node and wallet state without double payment across restart.
- Faucet live payout reaches chain confirmation with the chosen algorithm; mock HTTP and container-only tests remain separately labelled.
- Controller API payloads and resulting miner config agree, task termination/restart is observable, and unhealthy dependencies fail readiness.
- Generated SDK used by services comes from the exact integration SHA.

**Exit:** Per-selected-service live qualification and recovery evidence. Deferred components remain preserved with explicit future gates.

## 7. Финальная приёмка реализации

### WP-13

**Полный денежный и продуктовый путь B, затем совместимый A.** Расширить существующий
`testing/integration`/CLI/network/service harness под общий contract/corpus и
[H2–H7](../../product/details/DELIVERY_HANDOFFS.md). Это будущая работа: helper-wallet,
ignored transaction fixture или root CI не переименовывать в monetary PASS.

1. Зафиксировать actual source/tree, node/wallet/service artifacts, toolchain,
   trusted chain identity, candidate contract/corpus revision и конфигурации
   изолированных datadir. Development overrides экономических/сетевых параметров
   обозначить отдельно от production B freeze.
2. Выполнить H2: создать typed ordinary PQ payment account и bounded key inventory,
   проверить durable persist и независимый covering backup до allocation/exposure
   receive/change/reward. Записать только public identity/key-set references и
   assertions; секреты передавать штатно и не включать в evidence.
3. Получить H3 через реальный template/mining/node path: reward amount/script/outpoint,
   accepting context и actual UTXO entry DAA score. Проверить independent reward
   ledger и maturity boundary. Faucet, preallocation и прямые DB insert не
   заменяют награду; H3 не ждёт полной wallet recovery или физического ASIC.
4. Закрыть H4 реальными CLI/узлами: mature reward → pay/change → receive/spend →
   restart → clean restore/spend. Проверить exact signed bytes/txid/full-hash
   semantics, actual mass/fee и одинаковое accepted/UTXO state независимых узлов.
   Каждый новый change/receive key должен быть durably covered до exposure.
5. Проверить failure/recovery contract: ambiguous submit и повтор тех же signed
   bytes, cancellation/late result/profile change, crash до/после durable boundary,
   stale backup/journal, полный retained-key rescan, exhaustion и невозможность
   восстановить later independent keys из старого seed. Pending/invoice metadata
   recovery не подменяет доказательство владения funds keys или backup coverage.
6. Расширить P2 network/reward proof: blue/red/non-DAA rewards, maturity/reorg,
   partition/reconnect, fresh/resumed IBD и restart; реальные named ASIC/firmware
   jobs/targets/share/block/payout records обязательны для полного B. Local software
   evidence остаётся отдельным ранним milestone, позволяющим другим lanes работать.
7. Закрыть H5/P3 теми же H3/H4 fixture IDs: B-profile node → indexer → Postgres →
   REST → Socket.IO → browser, exact amounts/acceptance/coverage/cursors, backfill,
   quiet tail, reorg и operator recovery. Explorer/operator services и release
   rehearsal являются частью полного B, не опциональным приложением к CLI spend.
8. Собрать H6: все applicable measured/reviewed B gates, exact qualified candidate
   artifacts, contract/corpus/parameters, representative data/backups и release
   runbook. После отдельного разрешения публикации сохранить именно опубликованный
   qualified B set и release references для последующей проверки A.

A остаётся следующей частью полного scope по
[P4](../../product/phases/PHASE_4_PRIVATE_RECEIVE.md), а не условием запуска B.
H7 проверяет invoice-only receiver unlinkability поверх B inventory/recovery:
populated upgrade, invoice reserve/expose/lifecycle, late payments и restore,
реальную оплату/расход и independent privacy review на **фактически released B**
node/core-service binaries. Пересборка под тем же version label не заменяет эти
артефакты. Для первого A нельзя скрыто требовать новый genesis/asset, sweep/reindex,
consensus opcode/relay rule или изменённый core indexer/API/socket; такая потребность
возвращает дизайн на пересмотр. Optional A presentation changes проверяются отдельно.
Amounts, sender, graph и network anonymity не становятся заявленными свойствами.

Pool accounting/public faucet/Flutter остаются сохранёнными optional products с
собственными future gates. Если они отдельно включены в scope, их live payouts,
real bridge и recovery нельзя заменять mocks/HTTP smoke. Master/delegation/airgap
preservation проверять в своих поддерживаемых profiles, не объявляя их ordinary
public B payment path или доказательством A.

При выбранном coherent SeqCommit/SMT upgrade обязательны root/readback/next-block
equality после настоящего export/import в новую БД и после restart, вместе с
wire/schema compatibility. Этот conditional sync track не является автоматической
частью B→A. Для codec/bounds использовать локальные контролируемые fixtures.

**Evidence:** один versioned fixture manifest; точная команда/entrypoint и source,
реально выполненные scenarios, per-step assertions, process exit codes, bounded
logs и handoff receipts. Ноль matched tests, missing fixture, unsupported signer
или skip обязательного шага оставляют соответствующий gate открытым. Existing
workspace skips/ignored перечислять отдельно: они не квалифицируют money path и
не требуют запуска всех несвязанных ignored diagnostics ради одного пакета.

### WP-14

**Интеграция и выпуск.** Одна основная integration branch/PR с logical package
commits, текущим decision record и evidence index. Сверить final HEAD/base/test-merge,
все обязательные checks, versioned schema/key/consumer fixtures и preservation
contract. Получить независимый review и необходимое разрешение владельца без
обхода branch protection. Не назначать reviewers автоматически.

Подготовить package/versioned release artifacts, reproducibility, подписи и
migration/recovery/runbook там, где нужны. H6 различает qualified B candidate и
позднее опубликованный тот же artifact set; сохранить его точные binaries/config,
contract/corpus, representative data/backups и release references для H7, не только
version label. Merge, release, activation и production deployment отражать отдельно.
CI queue/running ждать штатно; реальная ошибка требует анализа и исправления,
а не отключения проверки. DEC-10 относится к готовому reviewable результату,
а не к разрешению начинать independent код. Accepted product direction не
подменяет независимый review или конкретное разрешение public launch.

## 8. Контроль сохранности Qaspa

| Сохраняемый контракт | Кто проверяет | Что считать evidence |
|---|---|---|
| Network/genesis/economics | WP-03, WP-05, DEC-01/04/07 | Baseline vectors и supporting profiles сохранены; trusted 32-byte Chain ID/genesis, strict-PQ B и отдельно frozen new economics без foreign defaults |
| ML-DSA и PQ protected spends | WP-06, WP-08, WP-10.B | Selected-44 contract, typed signer, covered inventory/durable send, реальный WP-13; 65 только conditional researched alternative |
| Master/delegation/airgap | WP-10.C | Payload/version fixtures, revoke/restore/lifecycle, независимый review изменённых assumptions |
| Stealth source/history/recovery | WP-10.C, DEC-05 | Сохранённые paths и compatibility; отдельная честная runtime/PQ qualification |
| DB/UTXO/mempool | WP-07/09 | Recovery, restart/reorg и точный state/root corpus |
| Mining/Stratum | WP-11 | Нормальные targets/jobs, bounded lifecycle, настоящий reward/hardware evidence |
| RPC/SDK/FFI/WASM | WP-10.E/F/G | Version/tag registry и реально проверенные native/Node/browser/consumer matrices |
| Restored services/controller/UI | WP-12, WP-10.D | Restoration ledger, preserved source и live tests каждого включённого продукта |

Не заменять behavioral preservation числом неизменившихся файлов. Для PR #23
byte-preservation доказан в пределах его малого diff; для будущей runtime migration
потребуются новые semantic/consumer proofs.

## 9. Объём изменений и оценка

Измеренный endpoint diff common base → pinned upstream, Git Myers,
rename detection 50%, без external diff/textconv: **651 file change records,
+57,860 / −8,663 строк** (net +49,197; churn 66,523). Из них 648 text records и
3 binary fixtures. 18 rename records; учёт обоих путей даёт 669 paths в inventory.
Rust: 550 records, +51,166 / −6,677; Rust+Proto: 554, +51,419 / −6,680.
Это весь upstream delta со всеми DEFER/REJECT и тестами, а не бюджет переноса.

Воспроизводимый источник: `git diff --numstat -z --find-renames=50%
--diff-algorithm=myers --no-ext-diff --no-textconv <base> <upstream>`; NUL-aware
parser обязан обрабатывать оба пути rename. Не суммировать first-parent churn
всех 172 commits: повторные изменения и merges дадут другой смысл числа.

Для выбранных bounded packages оценка authored implementation/test/config lines
ниже уточняется после первого diff. Это инженерные диапазоны, не измеренный
будущий код и не сумма исторических patches. Полную смету PQ/activation/SMT/UI
невозможно честно получить умножением числа commits; она зависит от выбранного
scope DEC-02/03/04/06/08 и проверенной совместимости.

| Bounded slice | Implementation LOC | Tests LOC | Config/generated LOC | Сложность / уверенность (из 10) |
|---|---:|---:|---:|---|
| WP-10.A.1: xprv equality correction | 1–10 | 30–70 | 0 | 2 / 9 |
| WP-10.A.2: WASM six sighash mappings | 6–20 | 35–90 | 0 | 2 / 9 |
| WP-10.A.3: WASM request typings and existing caller example | 8–20 | 35–100 | 0–20 | 3 / 8 |
| WP-10.A.4: Qaspa v0 mass JSON compatibility slice | 0–25 | 60–150 | 0 | 4 / 6 |
| WP-11.A.1: Bounded Stratum line accumulation | 25–60 | 80–180 | 0–10 | 4 / 8 |
| WP-11.A.2: Two checked difficulty divisions only | 10–25 | 35–90 | 0 | 3 / 9 |
| WP-11.A.3: Session identity, labels and lookup-only VarDiff | 200–400 | 150–300 | 0 | 6 / 6 |
| WP-11.A.4: Metric retention and dashboard availability | 120–240 | 100–220 | 0–20 | 5 / 7 |
| WP-11.B.1: Coinbase rejected from transaction mempool | 6–25 | 90–250 | 0 | 3 / 8 |
| WP-11.B.2: Bounds-checked parent outpoint population and error propagation | 25–70 | 60–140 | 0 | 4 / 7 |
| WP-11.B.3: Write-only mempool UTXO bookkeeping cleanup | 20–60 | 60–140 | 0 | 4 / 6 |

Диапазоны предполагают отсутствие уже интегрированного эквивалента. Для WP-10.A.3
отдельно 10–35 example/docs lines; WP-11.B.3 может удалить 50–100 implementation
lines. Для этих 11 slices арифметическая сумма составляет 421–955 implementation,
735–1,730 tests, 0–50 config/generated; общий код helpers может уменьшить сумму.
Это **только выбранная часть начальной очереди**. FD/extranonce corrections входят
в WP-11.A, но не входят в сумму этих 11 LOC slices: WP-11.A.2 оценивает только две
difficulty divisions. Сумма также не включает PQ account, Toccata,
storage migration, UI/services, hardware и total-SPM policy. Надёжность будущей
реализации не оценена числом: она подтверждается её gates; confidence относится
к диапазону LOC, complexity — к интеграционной сложности.

Отдельно [product execution map](../../product/README.md) оценивает P1–P3 в
**6,600–14,000 changed handwritten implementation/test/configuration LOC**, с
общей confidence около 5/10 до первого integrated slice/reuse review. Поздний A
P4 — **1,860–4,050 incremental LOC**; shared inventory/signer/recovery уже отнесены
к P1. P0 structured corpus/helpers оцениваются отдельно в 150–350 lines, его prose
не является production code. Это rough planning ranges, не измеренный future diff
или обещание сроков. Их нельзя складывать с 11 maintenance slices как независимые
стоимости без проверки overlap/reuse; copied upstream, generated bindings, lockfile
churn, broad formatting и product-plan prose исключены. Hardware/review/hosting
time и cost тоже не кодируются LOC. Optional Flutter не включён в эти product totals.

Для full upgrade сначала закрыть contract matrix и baseline consumer deltas,
потом оценить каждый selected slice раздельно: authored production, tests/fixtures,
config/generated, удаление и integration overlap. Не складывать пересекающиеся
карточки VM/mass/RPC как независимые totals. В отчёте указывать confidence и причину
диапазона; исторические оценки §112 не выдавать за новый замер.

## 10. Следующее upstream update

Сохранить старые refs/evidence; запустить refresh; рассмотреть только новые или
изменившие применимость источники. Для новых SHA добавить execution routing и
concrete revisit trigger. Сверить ровно один map row на каждый UPSTREAM SHA,
каноническое decision, известные package/DEC IDs и непустые entry/acceptance.
Новая версия map не должна терять оставшиеся DEFER и Qaspa preservation gates.

Inventory tool проверяет source ledger и tree manifests; семантику package cards,
решения владельца и runtime PASS он не устанавливает. Структурную проверку новой
execution map выполняет отдельный read-only `scripts/upstream-sync/check_implementation_map.py`
локально и в CI; результат фиксируется в логе своего шага. Семь generated inventory
payloads остаются отдельным source snapshot; прежние CI artifacts не подтверждают
новую карту или её будущую runtime реализацию.
