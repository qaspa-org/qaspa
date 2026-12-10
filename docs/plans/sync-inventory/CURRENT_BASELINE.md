# CURRENT_BASELINE — проверенный source baseline 625f

Сопоставлены полные Git objects. Canonical ledger обновлён до 397 = 172 upstream  + 225 Qaspa-side rows; предыдущие source decisions сохранены, новые SHA получили собственные disposition/evidence. Этот report фиксирует master 625f после PR #22/#24, не обещает автоматически следовать будущей ветке. Runtime qualification ведётся отдельно.

## 1. Предыдущий и текущий source snapshots

| Назначение | Точная ревизия |
|---|---|
| Предыдущий Qaspa snapshot, 200 Qaspa-side rows | `66aef64f3830a4b5bdc5431bdf27c54f59c43fca` |
| Неизменный upstream snapshot, 172 upstream rows | `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` |
| Общий предок | `3be6630fea6eccc87c906b632f3cd1ec2152907a` |
| Проверенный текущий master после PR #22 и PR #24 | `625fba6976268fe26ec49806ab3f97ab8fdecd85` |
| Tree текущего master | `600cf4d3a9adb2f02117d52c6f7a4109524f218a` |
| Исторический PR #18 handoff source до refresh625f | `1fd161c01d70be2cef1743e03d4888be93dbd142` |

Исторические 369 = 172 upstream  + 197 Qaspa, затем 372 = 172 + 200 на 66aef64f.
Этот refresh добавляет 25 Qaspa commits при прежних upstream decisions:
**11 PORT / 44 ADAPT / 23 REJECT / 94 DEFER**. Полный текущий delta содержит
669 upstream paths, 2495 Qaspa paths и 141 overlaps. Изменился один overlap blob
(daemon test), его source evidence обновлён; все 8 one-sided bindings сохранены.
Нулевой unreviewed count нового inventory относится к этим pins, не к будущим commits.

## 2. Точный объём и сохранность production tree

Команды: `git rev-list --reverse --topo-order BASE..TIP`, `git diff --no-renames --numstat BASE TIP`, полный `git ls-tree -r -z` обоих endpoints. Ни Compare API, ни ограниченная выдача первых 300 файлов здесь не использованы.

| Показатель | Значение |
|---|---|
| Новые unique commits, каждый SHA посчитан один раз | 25 |
| Из них merge commits | 4 |
| First-parent master merges | PR #22 `32994f08`, PR #24 `625fba69` |
| Endpoint paths | 24: 20 added, 4 modified, 0 deleted |
| Endpoint additions / deletions / net | +5636 / -19 / +5617 |
| Markdown documentation | 22 paths, +5593 / -4 |
| Rust test source | 2 paths, +43 / -15 |
| Production source / manifests / lockfiles / build / workflows | 0 changed paths |
| Full-tree entries frozen → current | 3459 → 3479 |
| Existing entries с одинаковыми mode/type/blob | 3455 |

Утверждение о production основано на сравнении каждого tree entry. Единственные отличающиеся non-Markdown paths — `crypto/txscript/tests/mldsa_transactions_e2e.rs` и `testing/integration/src/daemon_integration_tests.rs`. Первый находится в Cargo integration-test directory; второй подключается в `testing/integration/src/lib.rs` под `#[cfg(test)]`. Все остальные существующие non-Markdown paths сохраняют mode/type/blob, новых non-Markdown paths нет. Это source-preservation proof; выполнение runtime E2E из него не следует.

Сумма first-parent path inventories всех 25 commits содержит 25 разных путей: дополнительно встречается `services/README.md`. Он импортируется в `2a0cf5ee` из второго parent и уже присутствовал в frozen baseline; endpoint diff этого файла пуст. Суммирование merge diffstat повторно посчитало бы одни изменения.

## 3. Ancestry и merge provenance

`merge-base(66aef64f3830a4b5bdc5431bdf27c54f59c43fca, 625fba6976268fe26ec49806ab3f97ab8fdecd85) = 66aef64f3830a4b5bdc5431bdf27c54f59c43fca`. Все 25 новых SHA отсутствуют в истории pinned upstream; их учитываем как отдельный Qaspa intake.

| Merge | Parents в порядке Git | Проверенный результат |
|---|---|
| `2a0cf5ee` | `6184f024` + frozen `66aef64f` | Собственный combined delta в ML-DSA test. Возвращает строгий frozen fixture и исправляет newline/formatting. |
| `32994f08` (PR #22) | `66aef64f` + `7c0d07bb` | Полный tree равен второму parent; combined diff пуст. |
| `c6320d37` | product head `5cd269ba` + test head `7c0d07bb` | Собственный combined delta в 11 Markdown paths; импортирует уже учтённые два test changes. |
| `625fba69` (PR #24) | `32994f08` + `c6320d37` | Полный tree равен второму parent; combined diff пуст. |

PR #24 уже включает PR #22 через `c6320d37`; это не второй набор test fixes. Промежуточный `6184f024` действительно ослаблял fixture, но итоговый master не сохраняет это ослабление: endpoint test diff приведён отдельно и содержит только восстановление fee declaration и formatting.

## 4. Что уже изменилось относительно старого execution map

### 4.1. Upstream 530402be: readiness barrier уже есть, весь patch не закрыт

Upstream: [`530402be4824a50d2f5914af96246df27f207121`](https://github.com/kaspanet/rusty-kaspa/commit/530402be4824a50d2f5914af96246df27f207121), `stabilize daemon utxo propagation notifications (#1003)`.
Current intake: [`7c0d07bb301b9b95466b254790be9418b79414c7`](https://github.com/qaspa-org/qaspa/commit/7c0d07bb301b9b95466b254790be9418b79414c7), `test: await initial notification delivery`.

В текущем `daemon_utxos_propagation_test` клиенты и подписки создаются до maturity mining. Для каждого клиента тест ждёт последний initial BlockAdded и ожидаемый VirtualDaaScoreChanged. Основной readiness barrier присутствует; повторно переносить его целиком не нужно.

Но сравнение всех трёх upstream paths показывает оставшиеся различия:

| Контракт | Upstream 530402be | Current master 625fba69 |
|---|---|
| Ожидание warmup notification | `wait_for_notification`, timeout на очередное событие | Inline loops, один общий 10-second timeout на оба streams каждого клиента |
| Очистка перед каждым `mine_block` | BlockAdded + VirtualDaaScoreChanged | Только BlockAdded (`common/utils.rs`, строки 350–351) |
| Очистка сразу после warmup barrier | Оба streams явно drained | Явной очистки обоих streams в этой точке нет |
| UTXO subscription | После maturity mining | До maturity mining |

В текущем тесте UTXO и DAA streams очищаются позднее, после `EXTRA_BLOCKS` (строки 307–309). Поэтому неверно утверждать, что очистки нет вообще. Отдельный reusable helper сам по себе не обязателен: важно согласовать поведение timeout, freshness и subscription timing. Этот intake не доказывает новый runtime failure.

**Действие: сохранить partial equivalent и квалифицировать остаток.** Сохранить уже перенесённый readiness barrier; остаток upstream patch оценивать отдельно. Gate: явный выбранный контракт свежести/timeout/subscription, затем повторяемый existing daemon UTXO notification test на фактическом integration tree. Whole canonical PORT не помечать DONE только по совпадению цели/subject. Canonical ledger и execution map теперь учитывают partial equivalence; историческая ссылка на PR #20 не означает, что весь patch присутствует в master.

Сравнены пути всех 11 canonical PORT commits. Только 530402be пересекается с новым endpoint delta. Для остальных десяти этот intake не даёт нового evidence of implementation; он не отменяет уже известную функциональность frozen baseline. Полный 11-row intersection сохранён в proof.

### 4.2. ML-DSA fixture: compile/format repair уже присутствует

Итоговый fixture blob: `e5d20183df6406bd045dc04975f2879e56430bb9`. Он совпадает с тем же path в PR #18 source `1fd161c01d70be2cef1743e03d4888be93dbd142` и PR #23 source `5042da0801103d57ec78c2809a6f781d53f27ace`.

На frozen baseline literal `\n` оставлял существующий `let fee = 100_000u64;` внутри комментария. `2a0cf5ee` заменяет его настоящим newline и выполняет два rustfmt wraps. Сравнение endpoints подтверждает сохранение devnet setup, connectivity assertion, проверки mempool propagation и seed/peer recipient UTXO assertions. Промежуточный revert `6184f024` не надо воспроизводить.

**Действие: сохранить исправленный fixture, повторный patch не нужен.** Это уже присутствующее исправление компиляции и форматирования. `test_mldsa_transaction_creation_and_mining` остаётся `#[ignore]` (строки 388–390); ни source equality, ни этот intake не доказывают, что ignored multi-node E2E был выполнен.

### 4.3. Product documentation: учитывать итоговые contracts

20 новых product Markdown files и два изменённых README/strategy documents становятся частью текущего исходного состояния. Их содержание описывает план и acceptance contracts; количество добавленных строк не является объёмом уже реализованного runtime. Для execution guide использовать итоговые documents на `625fba69`, а не промежуточные редакции отдельных commits. Итоговые product scope, protocol, wallet/mining/services и compatibility contracts сопоставлены с handoff профильными source reviews. Для крупных промежуточных docs bundles ledger указывает bounded document-family/provenance coverage; полный line review всех 5593 добавленных Markdown lines и независимая криптографическая квалификация не заявлены.

## 5. Все 25 новых commits

Полные parents, canonical decision, source method, detailed disposition и evidence
находятся в [commit ledger](./commit-review-ledger.tsv). Это навигация по новому
delta; промежуточные редакции product plan не переносятся повторно.

| SHA | Subject | First-parent paths |
|---|---|---:|
| [`6184f024fd014e2b45fcc0f1b9e3ff886ed28eb1`](https://github.com/qaspa-org/qaspa/commit/6184f024fd014e2b45fcc0f1b9e3ff886ed28eb1) | revert: restore ML-DSA E2E test pending owner review | 1 |
| [`2a0cf5ee0dddb840342e9ee2c5fb69f4a97f7675`](https://github.com/qaspa-org/qaspa/commit/2a0cf5ee0dddb840342e9ee2c5fb69f4a97f7675) | fix: repair ML-DSA E2E fee declaration | 3 |
| [`7c0d07bb301b9b95466b254790be9418b79414c7`](https://github.com/qaspa-org/qaspa/commit/7c0d07bb301b9b95466b254790be9418b79414c7) | test: await initial notification delivery | 1 |
| [`32994f0873dbd71417d7c377b36c1d9d23b1b8a7`](https://github.com/qaspa-org/qaspa/commit/32994f0873dbd71417d7c377b36c1d9d23b1b8a7) | Merge pull request #22: repair test compilation and notification readiness | 2 |
| [`18cacf6913b6d35740154fc8e2d7bbca6905d71a`](https://github.com/qaspa-org/qaspa/commit/18cacf6913b6d35740154fc8e2d7bbca6905d71a) | docs(product): define Qaspa Genesis MVP scope and roadmap | 1 |
| [`82d49bbde155ca49fa12c3055ab397cfdf820a88`](https://github.com/qaspa-org/qaspa/commit/82d49bbde155ca49fa12c3055ab397cfdf820a88) | docs(product): specify Qaspa MVP E2E acceptance gates | 1 |
| [`2712b7a7cbcfece548e5773827462b67cc33e130`](https://github.com/qaspa-org/qaspa/commit/2712b7a7cbcfece548e5773827462b67cc33e130) | docs(product): score unresolved Qaspa Genesis decisions | 1 |
| [`7b43a3658e350bb8d0ba40898b124c46f149299f`](https://github.com/qaspa-org/qaspa/commit/7b43a3658e350bb8d0ba40898b124c46f149299f) | docs(product): map Qaspa MVP requirements to current evidence | 1 |
| [`6cedd640e657951ae5f5cc46c70c22ae859716a5`](https://github.com/qaspa-org/qaspa/commit/6cedd640e657951ae5f5cc46c70c22ae859716a5) | docs(product): link canonical Qaspa MVP plan | 1 |
| [`58750fcda379ee9c3ebb9ccc9889c38657c3535e`](https://github.com/qaspa-org/qaspa/commit/58750fcda379ee9c3ebb9ccc9889c38657c3535e) | docs(privacy): mark legacy strategy as non-normative for Genesis v1 | 1 |
| [`745890033bf7b021c12540695cdb95c636abc71b`](https://github.com/qaspa-org/qaspa/commit/745890033bf7b021c12540695cdb95c636abc71b) | docs(product): keep PR status snapshot accurate | 1 |
| [`dbeb70f67f4061b471e1027d78f38d42521e1ec4`](https://github.com/qaspa-org/qaspa/commit/dbeb70f67f4061b471e1027d78f38d42521e1ec4) | docs(product): cover critical Genesis opcode, mempool and RNG decisions | 1 |
| [`8a8e248370bf5db7d8210923ad5f644cfa46865d`](https://github.com/qaspa-org/qaspa/commit/8a8e248370bf5db7d8210923ad5f644cfa46865d) | docs(product): resolve invoice discovery spec mismatch as explicit owner decision | 1 |
| [`642a913e3864090e99a36e4faf28b7f970540f3f`](https://github.com/qaspa-org/qaspa/commit/642a913e3864090e99a36e4faf28b7f970540f3f) | docs(product): record conflicting PQ invoice discovery proposals | 1 |
| [`54017abca17f8641b9dd49f31edaff747febe299`](https://github.com/qaspa-org/qaspa/commit/54017abca17f8641b9dd49f31edaff747febe299) | docs(product): tighten Genesis acceptance around invoice and funding paths | 1 |
| [`8227c4181dd5808430f064f5afc0001ba3a6d3e4`](https://github.com/qaspa-org/qaspa/commit/8227c4181dd5808430f064f5afc0001ba3a6d3e4) | docs(product): stage transparent PQ launch before receiver privacy | 6 |
| [`9d9ba8a19fdf90a2ad78a56f7de864ae5dde0afa`](https://github.com/qaspa-org/qaspa/commit/9d9ba8a19fdf90a2ad78a56f7de864ae5dde0afa) | docs(product): detail PQ delivery phases and compatible privacy upgrade | 15 |
| [`46c0c2b69d30b52dc9f604c33798a05a33b98aa8`](https://github.com/qaspa-org/qaspa/commit/46c0c2b69d30b52dc9f604c33798a05a33b98aa8) | docs(product): deepen critical flows and parallel execution handoffs | 15 |
| [`f1d697e35eeabb335fa9974e49d83cc30875783d`](https://github.com/qaspa-org/qaspa/commit/f1d697e35eeabb335fa9974e49d83cc30875783d) | docs(product): deepen protocol, recovery and accounting contracts | 18 |
| [`199f081fb12c0006e56ddda0934a77dce2ce22df`](https://github.com/qaspa-org/qaspa/commit/199f081fb12c0006e56ddda0934a77dce2ce22df) | docs(product): clarify full B scope and defer A compatibility proof | 1 |
| [`9dd986f21473c10f0eef9542b7a0afa518c18393`](https://github.com/qaspa-org/qaspa/commit/9dd986f21473c10f0eef9542b7a0afa518c18393) | docs(product): reconcile cross-document contradictions and traceability | 11 |
| [`6e0a93c94c9ea9ca3ad273493fde915af6f6f1a5`](https://github.com/qaspa-org/qaspa/commit/6e0a93c94c9ea9ca3ad273493fde915af6f6f1a5) | docs(product): close wallet recovery and indexer concurrency holes | 4 |
| [`5cd269ba15b8e30249ec0bbe8abba92bf556dca6`](https://github.com/qaspa-org/qaspa/commit/5cd269ba15b8e30249ec0bbe8abba92bf556dca6) | docs(product): record launch-blocking decisions found in planning review | 6 |
| [`c6320d378ba8a82c0c626369830cd526d78ce99d`](https://github.com/qaspa-org/qaspa/commit/c6320d378ba8a82c0c626369830cd526d78ce99d) | docs(product): integrate reviewed plan corrections | 13 |
| [`625fba6976268fe26ec49806ab3f97ab8fdecd85`](https://github.com/qaspa-org/qaspa/commit/625fba6976268fe26ec49806ab3f97ab8fdecd85) | Merge pull request #24: reviewed staged PQ delivery plan | 22 |

## 6. Все 24 endpoint paths

Числа получены с `--no-renames`; `A`/`M` — endpoint status. Canonical qaspa-changed-paths.tsv связывает common base 3be → current 625f. Таблица здесь показывает отдельный endpoint delta 66aef64f → 625fba69; его старые/новые blob IDs и numstat воспроизводятся Git-командами §8.

| Status | Path | + | − |
|---|---|---:|---:|
| M | `README.md` | 5 | 3 |
| M | `crypto/txscript/tests/mldsa_transactions_e2e.rs` | 6 | 7 |
| M | `docs/PRIVACY_AND_QUANTUM_STRATEGY.md` | 5 | 1 |
| A | `docs/product/DECISION_REGISTER.md` | 358 | 0 |
| A | `docs/product/IMPLEMENTATION_MATRIX.md` | 87 | 0 |
| A | `docs/product/MVP_ACCEPTANCE.md` | 261 | 0 |
| A | `docs/product/OPEN_DECISIONS.md` | 249 | 0 |
| A | `docs/product/QASPA_MVP.md` | 207 | 0 |
| A | `docs/product/QUALIFICATION_PLAN.md` | 264 | 0 |
| A | `docs/product/README.md` | 166 | 0 |
| A | `docs/product/RISK_REGISTER.md` | 161 | 0 |
| A | `docs/product/TEAM_EXECUTION.md` | 149 | 0 |
| A | `docs/product/UPGRADE_COMPATIBILITY.md` | 343 | 0 |
| A | `docs/product/details/CHAIN_ACCOUNTING.md` | 597 | 0 |
| A | `docs/product/details/COMPOSED_FAILURES.md` | 305 | 0 |
| A | `docs/product/details/DELIVERY_HANDOFFS.md` | 247 | 0 |
| A | `docs/product/details/PROTOCOL_BOUNDARIES.md` | 350 | 0 |
| A | `docs/product/details/WALLET_RECOVERY.md` | 316 | 0 |
| A | `docs/product/phases/PHASE_0_PROTOCOL_FREEZE.md` | 370 | 0 |
| A | `docs/product/phases/PHASE_1_PQ_WALLET.md` | 305 | 0 |
| A | `docs/product/phases/PHASE_2_MINING_NETWORK.md` | 263 | 0 |
| A | `docs/product/phases/PHASE_3_SERVICES_RELEASE.md` | 297 | 0 |
| A | `docs/product/phases/PHASE_4_PRIVATE_RECEIVE.md` | 288 | 0 |
| M | `testing/integration/src/daemon_integration_tests.rs` | 37 | 8 |

## 7. Применение к handoff

1. Использовать canonical 397-row ledger и [START_HERE](./START_HERE.md), связанные
   с принятым [product plan](../../product/README.md). Старые неизменившиеся SHA не переаудировать.
2. Проверять actual Git parents/tree: connector metadata ранее показывала base 66
   для уже созданного PR merge с 625f. Документационный HEAD не является runtime pin.
3. ML-DSA newline/format repair уже присутствует; промежуточный revert не переносить.
   Для 530402be сохранить readiness и закрыть остаток freshness/timeout/subscription contract.
4. Source preservation не означает выполнение ignored ML-DSA E2E, ASIC/services
   qualification или production readiness. Exact-source CI ведётся отдельно.
5. Исторический PR18 source 1fd проверял 372-row inputs. Для нового 397-row snapshot
   требуется самостоятельная exact-head CI/artifact qualification; её source SHA,
   результаты и digest фиксируются в [PR #18](https://github.com/qaspa-org/qaspa/pull/18).
   Исторический результат 1fd не заменяет проверку нового snapshot.
6. [PR #23](https://github.com/qaspa-org/qaspa/pull/23) обновлён normal merge
   5042da08  + 625fba69 → 153e6d920c9480cd6922cb526f1b5f68627626e1;
   tree c9e8dc66e434e9d34e9a65218c1e55d55c29a801. Против текущего master
   diff содержит только Cargo.toml/Cargo.lock/focused workflow (+102/−2).
   Production и tests byte-identical master; новая квалификация использует свои 4 CI runs.

## 8. Воспроизведение source evidence

Использовать полную историю Git и эти exact refs (old = 66aef64f..., current = 625fba69...):

~~~bash
git merge-base 66aef64f3830a4b5bdc5431bdf27c54f59c43fca 625fba6976268fe26ec49806ab3f97ab8fdecd85
git rev-list --reverse --topo-order 66aef64f3830a4b5bdc5431bdf27c54f59c43fca..625fba6976268fe26ec49806ab3f97ab8fdecd85
git diff --no-renames --numstat 66aef64f3830a4b5bdc5431bdf27c54f59c43fca 625fba6976268fe26ec49806ab3f97ab8fdecd85
git ls-tree -r 66aef64f3830a4b5bdc5431bdf27c54f59c43fca
git ls-tree -r 625fba6976268fe26ec49806ab3f97ab8fdecd85
~~~

Сравнение всех entries выполнено по path+mode/type/blob без ограничения Compare
на первые файлы. Parents и полные merge trees проверены; source method/coverage
для каждого нового commit записан в ledger. Inventory command из START_HERE
воспроизводит membership/path/overlap. Этот report описывает source inspection,
а выполненные runtime tests имеют отдельные source/CI links.

### Source references

- [Current notification test](https://github.com/qaspa-org/qaspa/blob/625fba6976268fe26ec49806ab3f97ab8fdecd85/testing/integration/src/daemon_integration_tests.rs).
- [Current mine_block helper](https://github.com/qaspa-org/qaspa/blob/625fba6976268fe26ec49806ab3f97ab8fdecd85/testing/integration/src/common/utils.rs).
- [Current ListeningClient](https://github.com/qaspa-org/qaspa/blob/625fba6976268fe26ec49806ab3f97ab8fdecd85/testing/integration/src/common/client.rs).
- [cfg(test) module gate](https://github.com/qaspa-org/qaspa/blob/625fba6976268fe26ec49806ab3f97ab8fdecd85/testing/integration/src/lib.rs).
- [Current ML-DSA fixture](https://github.com/qaspa-org/qaspa/blob/625fba6976268fe26ec49806ab3f97ab8fdecd85/crypto/txscript/tests/mldsa_transactions_e2e.rs).
