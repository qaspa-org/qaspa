# Начать реализацию синхронизации Qaspa

> **Historical planning snapshot — 2026-12-09.** The selected synchronization was integrated by [PR #29](https://github.com/qaspa-org/qaspa/pull/29). These pinned ledgers, plans, and tools are retained for provenance and reproducibility, not as a new implementation assignment or current runtime qualification. For remaining work use [current product status](../../product/STATUS.md) and [acceptance ledger](../../product/REMAINING_WORK_LEDGER.md). Preserve current master workflow policy and existing TEST_COMMANDS.md; do not reapply old patches or promote deferred Stage A scope.

Это единая точка входа для разработчика и его агентов: как использовать готовый
upstream-аудит при реализации принятого [плана продукта](../../product/README.md).
Сначала полный прозрачный PQ-релиз **B**, затем совместимое invoice-получение **A**
на той же цепи и с неизменёнными выпущенными B node/core-service binaries.

**Граница поручения.** Задание на синхронизацию охватывает назначенные WP/source
slices, их compatibility work, регрессии и передачу результата продукту. Ссылки
на P0–P4 задают требования и потребителей; они не назначают этому исполнителю
весь MVP. Полный B и последующий A выполняют явно назначенные product lanes.
Общий результат имеет одного владельца реализации и указывается одновременно
под соответствующими WP и P IDs: не поручай двум командам независимо писать
один кошелёк, reward path или service adapter. Граница каждого поручения фиксируется
в существующей задаче/PR по [правилу назначения](./IMPLEMENTATION.md#связь-source-work-packages-с-product-lanes-и-h0h7).

Для поручения на всю согласованную синхронизацию действует
[единая граница scope](./IMPLEMENTATION.md#граница-полного-поручения-на-синхронизацию):
все 55 PORT/ADAPT rows и их выбранные slices, включая проверку retain-эквивалентов.
Очередь 0–5 — начало работы; она не является критерием завершения всей цели.
Полные WP-карточки, prerequisites и conditional routes не расширяют это поручение
автоматически. Минимальные необходимые адаптации разрешены, попутные переделки — нет.

**Начинать реализацию можно.** Для sync первый результат — воспроизводимый baseline
и карта уже присутствующих исправлений; назначенная product lane параллельно
готовит candidate contract Phase 0 с fixtures. Выполняй свои независимые пакеты
из [очереди синхронизации](./IMPLEMENTATION.md#2-начальная-очередь-полного-объёма-синхронизации).
Пакеты, source SHA, действия, зависимости, команды и критерии приёмки описаны.
Точные protocol bytes и измеряемые пределы закрываются инженерной работой до своих
freeze gates; они не означают, что исполнитель должен заново придумывать продукт.

## 1. Что уже готово и где читать актуальное состояние

- [PR #18 — план, ledger и механизм синхронизации](https://github.com/qaspa-org/qaspa/pull/18).
  Пока PR не слит, документы и инструмент находятся в ветке
  `docs/rusty-kaspa-full-sync-plan`; используй отдельный checkout/worktree.
- [Продукт](../../product/README.md), [принятые направления и оставшиеся решения](../../product/DECISION_REGISTER.md)
  и [Phase 0](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md) — цель выпуска и его contracts.
- [VALIDATION.md](./VALIDATION.md) — текущий результат аудита, исходные SHA,
  границы проверки и evidence пробного переноса.
- [CURRENT_BASELINE.md](./CURRENT_BASELINE.md) — проверенные 25 новых Qaspa commits,
  уже интегрированные исправления и связь с принятым product plan из PR #24.
- [PR #23 — ограниченная проба](https://github.com/qaspa-org/qaspa/pull/23):
  spin 0.9.9 и MASM packaging. Исторически квалифицирована версия `5042da08`;
  после включения master `625fba69` текущая версия — `153e6d92`.
  Точные source/tree и результаты всех четырёх запусков находятся в описании PR;
  исторический результат и его границы сохранены в VALIDATION.
  Это срез WP-02; остальные runtime-пакеты сохраняют свои gates.
- [PR #20 — Draft / PAUSED](https://github.com/qaspa-org/qaspa/pull/20):
  отдельный источник изменений Qaspa, требующий intake и разделения scope.

**Приоритет источников:** актуальные явно согласованные решения владельца и
правила репозитория. Для product scope и принятых направлений используй
[QASPA_MVP](../../product/QASPA_MVP.md), [D01–D19](../../product/DECISION_REGISTER.md)
и [B→A compatibility](../../product/UPGRADE_COMPATIBILITY.md); для источников и
способа переноса — текущие VALIDATION и canonical TSV. IMPLEMENTATION/DECISIONS
связывают эти два слоя; execution map производна от ledger. Старые разделы полного
sync-плана и privacy strategy сохраняют исторический контекст и не переопределяют
позднее принятое направление продукта.
При расхождении сверяй точный baseline и исправляй описание. Проверяй живые refs
и CI в PR: старый PASS относится к указанному там SHA.

В большом плане сохранена история работы: прежние счётчики, статусы очереди и
примеры taxonomy могут относиться к более раннему состоянию. Этот документ
объясняет порядок работы; точные решения хранятся в ledger.

### Порядок чтения

| Читать | Что взять для реализации |
|---|---|
| [Product README](../../product/README.md), [TEAM_EXECUTION](../../product/TEAM_EXECUTION.md) | Принятый полный B→A, роли C/W/N/S и порядок H0–H7 |
| [Phase 0](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md), [D01–D19](../../product/DECISION_REGISTER.md) | Общий candidate contract, corpus, инженерные closure и оставшиеся owner choices |
| [IMPLEMENTATION](./IMPLEMENTATION.md) | Связь с product phases, первая sync-очередь, package cards, зависимости и приёмка |
| [DECISIONS](./DECISIONS.md) | DEC-01…10 → D01–D19: уже принятые направления, конкретные действия и freeze gates |
| [TEST_COMMANDS](./TEST_COMMANDS.md) | 41 существующая команда с cwd и границами; будущие assertions отдельно |
| [implementation-map.tsv](./implementation-map.tsv) | Все 172 upstream SHA → пакет, точное действие, entry trigger и acceptance |
| [VALIDATION](./VALIDATION.md) | Что проверено, на каких refs и с какими ограничениями |
| [Commit ledger](./commit-review-ledger.tsv) | Решение по каждому SHA, подробное действие, evidence и условия |
| [Overlap ledger](./overlap-paths.tsv), [one-sided review](./non-overlap-source-review.tsv), [dependencies](./dependency-refresh-review.tsv) | Пересечения, взаимодействия разных путей и решения по crates |
| [Полный план §70–73](../RUSTY_KASPA_FULL_SYNC_PLAN.md#70-планировщик-миграции-work-packages-и-их-зависимости) | Граф WP-00…WP-14, шаблон пакета и критерии выхода |
| [Reconciliation §26](../RUSTY_KASPA_SYNC_RECONCILIATION.md#26-cross-package-dependency-graph-and-qaspa-feature-preservation-contract) | Связанные runtime-пакеты и сохранение Qaspa |
| [План §112–113](../RUSTY_KASPA_FULL_SYNC_PLAN.md#112-pre-implementation-decision-briefs-with-recommended-mvp-defaults) | История решений; актуальные boundaries и уточнения в DECISIONS |
| [План §122](../RUSTY_KASPA_FULL_SYNC_PLAN.md#122-first-upstream-hardening-batch--executable-order) | Первая очередь независимых hardening-пакетов H1–H4 |

## 2. Что означают PORT, ADAPT, REJECT и DEFER

Это решения о способе обработки изменения для выбранной исходной версии.
Они не являются статусами «код уже написан» или «тесты пройдены».

| Решение | Upstream-коммитов | Действие исполнителя |
|---|---:|---|
| `PORT` | 11 | Перенести выбранное применимое исправление, проверить зависимости и выполнить указанные регрессии. Сопоставить patch с текущим Qaspa перед переносом. |
| `ADAPT` | 44 | Согласовать изменение с Qaspa: выделить нужные части, сохранить его контракты и функции. В некоторых строках указано `retain/no replay` — эквивалент уже присутствует, повторять исторический merge не требуется. |
| `REJECT` | 23 | Исключить прямой перенос в текущую исходную версию по записанной причине. Сохранить решение и evidence. При изменении условий применимости пересмотреть решение явно. |
| `DEFER` | 94 | Сохранить пакет и trigger из implementation-map. Начинать после entry prerequisites в отдельно назначенном scope; выполненный trigger сам по себе не расширяет текущее поручение. Независимые selected slices продолжаются. |
| **Всего** | **172** | Все строки рассмотрены и классифицированы. |

`REJECT` относится к прямому переносу рассмотренного patch и не означает
удаление уже существующего кода или переписывание истории.

Отдельно рассмотрены 225 Qaspa-side коммитов. Для них также существует
`KEEP_QASPA`: сохранить собственное поведение и историю Qaspa.
Итого в текущем ledger 397 строк. Исторические «369» означали 172 upstream
и 197 Qaspa-side записей; snapshot `66aef64f` содержал 372 = 172 + 200.
Обновление до `625fba69` добавило 25 Qaspa commits, включая PR #22 и #24,
при неизменных 172 upstream. Это не 397 upstream-коммитов.

В каждой строке читай вместе `decision`, `disposition` и `tests_evidence`.
`decision` содержит каноническую категорию; `disposition` уточняет, что именно
делать с частями изменения. `review_status` описывает метод source review.
Маркер `reviewer` не заменяет независимое GitHub APPROVED.
Заголовок коммита или имя файла сами по себе не определяют решение.

### Почему REJECT не означает «не подходит квантовая устойчивость»

Причины разные; они записаны для каждого SHA. Например:

| Upstream SHA | Причина исключения прямого переноса |
|---|---|
| `889abddf7338bb00c7d795dfeb4ff41b06a1c7fd` | Genesis, порты и активация отдельной сети Kaspa TN12. Qaspa сохраняет свою идентичность сети. |
| `f643baf49ce7e35c30f22e1f29c7f10774fb1c34` | Удаляются проверки версии при Borsh-декодировании RPC. Требуются строгая обработка версий и совместимость схем. |
| `388f93bc78024d25bfd6bd0278e88be42be9e2dc` | Полезное исправление Risc0, но в выбранном Qaspa отсутствует соответствующий verifier. При будущей реализации этого пакета проверка снова обязательна. |
| `5417ed03f4732459cdd594ee0d1bb868c3838bde` | Upstream исправляет chacha20 0.10.x; в проверенном графе Qaspa такого потребителя нет. При изменении графа решение нужно пересмотреть. |
| `bd6d582f7b35bfb80ee9c1244bb0ba3a1172a759` | Числовой лимит standard transaction mass нельзя перенести без расчёта для Qaspa и ML-DSA. Здесь PQ-профиль действительно влияет на решение. |

Примеры остальных категорий: `da2a3d137a37e8cd112801d5093130351149a724` —
`PORT` исправления теста правого сдвига; `91888a4a25ddeb941124ceaa05d7357fe72fe3d5` —
`ADAPT` обновления spin 0.9.8 → 0.9.9 из packaging-коммита; `e2b77bb88a8eaa8eedefe677ed21994e3dea024d` —
`DEFER` связанного covenant/activation/hashing пакета.

`DEFER` означает рассмотренное и сознательно отложенное изменение.
Source review выполнен в объёме, указанном в `review_status` и `tests_evidence`;
готовность внедрения этим не подтверждается. При возврате к пакету проверь
записанные зависимости и условия на актуальном baseline, затем отдельно
подтверди реализацию и её проверки.
Все 94 `DEFER` маршрутизированы в execution map. Это не 94 вопроса владельцу:
несколько строк входят в один связанный upgrade. Начало prototype/tests, freeze
публичного контракта и activation имеют разные gates; они разъяснены в DECISIONS.
Количество коммитов не равно количеству задач, PR или строк будущего кода.

## 3. Проверить исходную точку

Работай с полным Git history. Перед интеграцией проверь рабочее дерево,
актуальные HEAD/base PR, доступность зафиксированных commit objects и
восстановление исходной версии по WP-00. Сохрани пользовательские незакоммиченные изменения.

| Назначение | Зафиксированный SHA |
|---|---|
| Общий предок | `3be6630fea6eccc87c906b632f3cd1ec2152907a` |
| Rusty Kaspa | `68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1` |
| Qaspa source baseline после PR #22/#24 | `625fba6976268fe26ec49806ab3f97ab8fdecd85` |

HEAD документационного PR — отдельная ревизия ledger. Не подставляй его вместо
Qaspa runtime baseline в приведённую команду. Если master уже изменился, сначала
сверь новый delta и явно обнови исходные refs и соответствующие записи.

Проверь, что remote `upstream` указывает на `kaspanet/rusty-kaspa`. При
отсутствующей истории получи её штатным fetch; зафиксированные SHA сохраняются
даже после получения более нового upstream. Подготовка refs описана в
[инструкции инструмента](../../../scripts/upstream-sync/README.md#example).

Из корня checkout с актуальными документами и инструментом:

~~~bash
python3 scripts/upstream-sync/refresh_inventory.py \
  --base 3be6630fea6eccc87c906b632f3cd1ec2152907a \
  --upstream 68cf8a51ff7c39a82b85d85c85eb818a51c2b6d1 \
  --qaspa 625fba6976268fe26ec49806ab3f97ab8fdecd85 \
  --ledger docs/plans/sync-inventory/commit-review-ledger.tsv \
  --overlap-ledger docs/plans/sync-inventory/overlap-paths.tsv \
  --non-overlap-ledger docs/plans/sync-inventory/non-overlap-source-review.tsv \
  --dependency-review docs/plans/sync-inventory/dependency-refresh-review.tsv \
  --out-dir ../qaspa-sync-inventory \
  --check \
  --verify-path-manifests
~~~

Нужны Git, Python 3.10+ и полная история выбранных refs. Ожидаемый результат:
172 upstream + 225 Qaspa-side строк, 141 overlap, 0 unreviewed commit/overlap rows,
успешная проверка manifests. Команда создаёт семь диагностических файлов,
не переносит commits и не меняет tracked ledger. Выходная директория находится
рядом с checkout и содержит временную диагностику; сохрани её при ошибке.

Отдельно проверь source-bound execution map:

~~~bash
python3 scripts/upstream-sync/check_implementation_map.py
~~~

Ожидается exact upstream membership, текущие 172 строки с теми же decisions,
совпадающие source evidence/disposition hashes и существующие package/DEC refs.
Этот read-only check также выполняется в CI. Он не принимает решения за владельца
и не подтверждает семантику будущего patch или runtime PASS.

Inventory check подтверждает полноту и согласованность записей с Git. Корректность
реализации подтверждают проверки соответствующего пакета. При изменении самого
инструмента выполни его [unit и real-Git CLI tests](../../../scripts/upstream-sync/README.md#safety-rules).

## 4. Порядок начала реализации

Следуй [готовой очереди](./IMPLEMENTATION.md#2-начальная-очередь-полного-объёма-синхронизации):

1. WP-00/01: refs, recovery, inventory, current master и PR #20 duplicate intake.
2. WP-02: сохранить qualified PR #23 spin/MASM slice с проверкой integration tree.
3. WP-10.A: xprv/WASM/typing и согласованный legacy JSON slice.
4. WP-11.A: Stratum bounds, lifecycle, metrics и selected arithmetic.
5. WP-07/WP-11.B: coinbase admission, defensive bounds и selected narrow bookkeeping.
6. WP-05.BASELINE: named core guard/shutdown/notification/error/test corrections.

В карточках уже есть исходники, source SHA, действия и expected assertions.
После стартовой очереди закрыть оставшиеся selected routes всех 55 PORT/ADAPT rows;
не объявлять полную синхронизацию завершённой по этим первым пяти пакетам.
Для `530402be` readiness barrier уже частично присутствует: не переносить его
дважды, проверить остаток stream freshness/timeout/subscription contract.
Подробности — в CURRENT_BASELINE. ML-DSA fee/newline repair уже есть в master.

Назначенные product lanes параллельно выполняют [Phase 0](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md)
и [delivery handoffs](../../product/details/DELIVERY_HANDOFFS.md): общий contract
и fixtures → покрытый backup адрес выплаты → реальное раннее reward funding →
полный wallet money path. Раннее funding не ждёт готовности всего wallet/ASIC.
Исполнитель sync-only потребляет нужный contract и передаёт свой результат владельцу
этого пути; не создаёт второй вариант продукта ради закрытия собственной карточки.
Все пять sync-пакетов не становятся общим prerequisite каждого product slice.
Full plan H1–H4 служит историческим контекстом; точный текущий disposition и
подтверждённый already-present fix имеют приоритет над ранним общим заголовком.

**Контекст отдельно назначенных продуктовых этапов:** для зависимых форматов и
правил их владельцы используют [DECISIONS](./DECISIONS.md).
Полный B, последующий A, strict-PQ fresh genesis, 32-byte Chain ID, условный
ML-DSA-44 и общий компактный payment/change/reward output уже приняты как направление.
Точные encoding/context/commitment bytes, RNG API, resource constants и assurance
реализуют и проверяют соответствующие product lanes по P0. Не считать direction acceptance готовой
криптографической квалификацией и не спрашивать тот же выбор повторно.

Оставшиеся решения владельца: **D07** monetary parameters, **D17** PoW/confirmation
risk assumptions, **D18** целевая нагрузка/железо/пропускная способность, затем
конкретное разрешение выпуска. Владельцы этих product packages готовят варианты
и measurements к своему gate. Для selected sync slices обычные совместимые
внутренние engineering choices выполняй самостоятельно.
Физический ASIC и минимальный explorer/services входят в приёмку полного B;
CLI/software-miner demo является промежуточным результатом.

## 5. Карточка каждого пакета

Карточки уже находятся в IMPLEMENTATION. При реализации добавляй фактический
результат по [шаблону §71](../RUSTY_KASPA_FULL_SYNC_PLAN.md#71-standard-work-package-template)
в описании integration PR или заметках к пакету:

1. **Вход:** Qaspa SHA, upstream SHA, выбранные paths/hunks, зависимости, исходные проверки.
2. **Изменение:** требуемое поведение, сохраняемые Qaspa-инварианты, затрагиваемые API/formats.
3. **Решение:** PORT/ADAPT либо обоснованное изменение прежнего решения; уже присутствующие части.
4. **Проверки:** точные команды, ожидаемые assertions, необходимые fixtures и проверяемые consumers.
5. **Выход:** собственный commit SHA, фактические результаты, CI/log/artifact links, остаточные ограничения.
6. **Оценка:** диапазон LOC отдельно для реализации, тестов и config/generated; сложность,
   уверенность в диапазоне по 10-балльной шкале с обоснованием. Надёжность
   реализации подтверждай gates, не заранее назначенным баллом.

Выделяй реальные связанные изменения, сохраняй текущие архитектурные границы
и стиль репозитория. Новые уровни абстракции должны решать конкретную задачу пакета.
Сумма исходных upstream patches не является сметой будущего Qaspa-кода.

## 6. Что сохранять в Qaspa

Проверяй [preservation contract](../RUSTY_KASPA_SYNC_RECONCILIATION.md#26-cross-package-dependency-graph-and-qaspa-feature-preservation-contract)
для каждого затронутого потребителя:

- идентичность сети, genesis, экономические правила и утверждённые активации;
- обязательную PQ-проверку защищённых расходов, ML-DSA и согласованную карту opcodes;
- wallet/master/delegation, форматы ключей, восстановление и совместимость клиентов;
- заявленные privacy/stealth свойства с фактически подтверждёнными ограничениями;
- Qaspa mass/fees, mining/Stratum и путь выплаты/расходования награды;
- source/history и контракты восстановленных services, controller, miner agent и UI.

Существующий source/history и поддерживаемые recovery profiles сохраняются.
Это не разрешает classical signing или unknown-script monetary bypass в новом
strict-PQ public B: выбранный PQ contract проверяется consensus во всех путях
creation/spend/reward, включая сторонние block templates. First A использует
тот же output/signing domain и выпущенные B binaries; не требует нового genesis,
обязательного sweep, нового opcode или полного reindex. Цель и предел privacy claim A —
ограниченная receiver unlinkability, без обещаний скрытых сумм или общей анонимности;
подтверждение требует independent privacy review и приёмки G6.
Смена wire/storage/consensus semantics проходит соответствующий связанный пакет.

## 7. Как подтверждать результат

- Выполняй целевые регрессии и downstream-проверки пакета. Full CI запускается
  по правилам репозитория; успешная сборка сама по себе не подтверждает runtime-свойство.
- Для CI записывай точный source SHA, base/test-merge, run/attempt, итог каждого
  обязательного job и необходимые logs/artifacts. После новых изменений прежний
  результат остаётся историческим evidence.
- Разделяй passed, failed, skipped и ignored. REVIEWED в ledger означает source review.
- Очередь, runner и выполняющийся CI требуют штатного ожидания. В это время продолжай
  независимую работу; не заменяй ожидание повторными запусками.
- Не ослабляй assertions, required checks или default package verification ради PASS.
  Проверяй причины ошибок и исправляй их в scope пакета.
- Для inventory сравнивай семь generated files с локальным результатом той же
  ревизии и записывай artifact digest. Для остальных artifacts указывай реально
  выполненный уровень проверки.
- Для отдельно назначенного product scope денежный E2E WP-13 выполняется в тестовой сети:
  **accepted block → PQ reward → maturity → CLI discovery/spend → подтверждение
  несколькими узлами → restore в чистый профиль → повторный spend**.
  Все необходимые шаги должны быть исполнены; пропуск шага сохраняет gate открытым.
  Полная product campaign не является gate поручения на выбранные 55 sync rows;
  существующие обязательные tests и регрессии выбранных slices остаются обязательными.

Repaired ML-DSA transaction test уже присутствует в master и остаётся ignored
своим harness. Его компиляция проверена на исторически квалифицированной пробе;
отдельный запуск этого теста и полный денежный MVP E2E не заявлены. Точная квалификация пробного переноса находится в VALIDATION.

## 8. Ветки, PR, ревью и агенты

- Одна основная интеграционная ветка и один основной implementation PR в этом
  репозитории, с логическими пакетами/коммитами и evidence index. Документационный
  PR #18 и ограниченная проба #23 сохраняют свои отдельные роли.
- Пушь законченные логические коммиты в рабочую ветку. Общая main/master и
  чужие незакоммиченные изменения сохраняются до разрешённой интеграции.
- Merge выполняется после разрешения владельца, требуемого независимого review
  и успешных обязательных checks. Branch protection сохраняется. Reviewer marker
  в TSV и self-review агента не являются GitHub APPROVED.
- Ревьюеров автоматически не назначай. Условия конкретного разрешения владельца
  должны быть явно зафиксированы.
- [PR #20 intake](../RUSTY_KASPA_SYNC_RECONCILIATION.md#18-pr-20-intake--paused-implementation-branch-not-an-upstream-commit-set):
  сверить commits/paths, дубликаты и зависимости, распределить core sync,
  Qaspa crypto/security и services. До решения по scope PR #20 остаётся PAUSED.
  Независимые corrections могут получить focused PR по этому routing.
- Агентам назначай ограниченные пакеты и отдельные worktrees при параллельной
  записи. Один ответственный собирает интеграцию; отдельный reviewer проверяет
  фактический diff и evidence. Source-review агента помогает ревью, но не заменяет
  требуемое независимое одобрение.
- Модель и effort задавай явно каждому агенту. Качество подтверждается результатом
  пакета и проверок; название модели не меняет acceptance gates.

### Claude Code: рекомендуемая конфигурация

Рекомендация для этой задачи: **Claude Opus 5.5, effort `high`** — ведущий
интегратор и reviewer сложных изменений; временно `xhigh` для consensus, database
migration, PQ/opcode/output и разбора противоречивых fixtures. **Claude Sonnet 5.5,
`high`** — ограниченные independent patches, tests и adapters; `medium` достаточно
для механических docs/typing задач с проверкой результата. Это инженерная
рекомендация, а не измеренный сравнительный benchmark на Qaspa.

~~~bash
claude --model claude-opus-5-5 --effort high
~~~

Для отдельного вспомогательного процесса:

~~~bash
claude --model claude-sonnet-5-5 --effort high
~~~

Модель/effort задавать явно и в definitions подагентов: подагент другой модели
может использовать собственный default effort. Проверять действующие настройки
через `/effort status`; `max` не нужен как постоянный default. Для параллельной
записи использовать отдельные worktrees; главный агент собирает и проверяет diff.
Независимое agent review полезно, но не заменяет требуемый GitHub APPROVED.

Названия моделей и CLI options сверены 2026-12-05 по официальным
[Claude Code model configuration](https://code.claude.com/docs/en/model-config) и
[Anthropic models overview](https://platform.claude.com/docs/en/models/overview).
При другой доступности account/provider выбрать доступную сопоставимую модель
явно и записать её; gates проекта остаются теми же.

## 9. Следующее обновление upstream

1. Зафиксировать новые refs, полный delta и recovery исходной версии.
2. Запустить [refresh tool](../../../scripts/upstream-sync/README.md) с новым набором refs.
3. Повторно использовать source evidence по неизменившимся SHA; path evidence —
   только при тех же delta statuses и base/upstream/Qaspa blobs.
4. Рассмотреть новые/изменённые записи, появившиеся как REVIEW_REQUIRED.
5. Пересмотреть применимость прежних решений, если появился новый consumer,
   выбран ранее отложенный пакет или изменились protocol/activation условия.
6. Обновить ledger/sidecars и execution map: один маршрут на каждый upstream SHA,
   известные package/DEC IDs, entry trigger и acceptance.
7. Проверить полноту и квалифицировать реальные
   implementation-пакеты. Исторический source review не переносит старый runtime PASS.

## 10. Что сообщать владельцу

Для каждого пакета: что изменилось и зачем; SHA/PR; что фактически проверено;
какие Qaspa-инварианты сохранены; что осталось; какая зависимость разблокирована.
Для необходимого решения владельца подготовь конкретные варианты и последствия.
Оценки объёма и уверенности отмечай как оценки и уточняй после первых реальных patches.

### Короткое сообщение для передачи задачи

Поручение охватывает всю согласованную синхронизацию по
[границе scope](./IMPLEMENTATION.md#граница-полного-поручения-на-синхронизацию),
а очередь 0–5 задаёт только старт. Запустить ведущую сессию с указанными выше
CLI model/effort; настройки помощников также включены в копируемый текст.
Claude Code /goal принимает до 4,000 символов; этот текст укладывается в лимит
([официальная документация](https://code.claude.com/docs/en/goal)).

~~~text
/goal В репозитории qaspa-org/qaspa завершить ВСЮ согласованную синхронизацию с Rusty Kaspa по PR #18 в зафиксированном upstream-диапазоне: все 55 PORT/ADAPT rows и выбранные implement/retain routes. Результат — полный проверенный объём в одной основной integration-ветке/PR, с актуальным evidence. Очередь 0–5 — только старт, после неё продолжай остальные выбранные изменения.

1. Начни с docs/plans/sync-inventory/START_HERE.md в PR #18. Прочитай границу полного поручения в IMPLEMENTATION.md, DECISIONS.md, VALIDATION.md, TEST_COMMANDS.md и implementation-map.tsv. Зафиксируй SHA документации, upstream pin и фактическую базу реализации.

2. В scope входят 11 PORT + 44 ADAPT: в map это 34 implement и 21 retain. Выполняй выбранные primary/secondary slices; подтверждай уже присутствующие эквиваленты в целевом integration tree. Не переноси mixed/merge-коммиты целиком и не дублируй constituents. Название WP не назначает все направления её карточки.

3. Сохраняй 23 REJECT, 94 DEFER и conditional/exclude subroutes вне автоматического переноса. Выполненный trigger не расширяет поручение. Не увеличивай upstream-диапазон и не переводи незаконченные selected slices в DEFER/REJECT ради завершения цели. Полный MVP и самостоятельная реализация Qaspa-side/product направлений — отдельные задачи.

4. Сверь текущий master, PR #23 и intake PR #20. Эквивалент только в чужой ветке ещё не является частью твоего результата. PR #23 используй с сохранением provenance и новой проверкой integration tree. PR #20 оставь Draft/PAUSED, не объединяй целиком; бери только относящиеся к selected slices части. Сохраняй Qaspa-функции, PQ-инварианты и текущие совместимые контракты.

5. Выбирай минимальное корректное решение на существующей архитектуре и тестовой инфраструктуре. Выбранные API/dependency изменения разрешены по их точным routes. Сопутствующую правку включай только при необходимости для selected slice, его контракта или обязательной проверки; укажи эту связь в том же PR. Без попутного рефакторинга, общих обновлений, новых универсальных frameworks/configuration и гипотетических consumers. Независимые улучшения запиши и продолжай назначенное.

6. Для всех selected slices проверь межкомпонентные зависимости и предусмотренные регрессии. Обнови существующие implementation/evidence ссылки: upstream SHA/slice → implementation commit или retain proof → фактические проверки. Не ослабляй assertions/checks и не считай skipped/ignored выполненными тестами.

7. Добейся успешных обязательных проверок окончательного integration SHA и фактического test-merge; для spin/MASM выполни Linux/Windows package verification. Дождись уже запущенного CI штатно, исправляй ошибки без бессмысленных перезапусков. При отсутствующем внешнем contract назови нужный вход и продолжай независимую работу; незаконченный slice не отмечай выполненным. Соблюдай лимиты, ручную остановку и правила review/merge.

Модели: ведущая сессия claude-opus-5-5, effort=high. При полезном делегировании ограниченных задач явно задавай claude-sonnet-5-5 и effort=high; для сложного ревью consensus/database/PQ — claude-opus-5-5 и effort=xhigh. Не полагайся на наследование настроек. Не создавай лишних агентов и параллельных реализаций одного результата.

Готово, когда закрыты все выбранные routes всех 55 rows, подтверждены retain-эквиваленты, сохранены Qaspa-инварианты, обновлено evidence и успешны обязательные проверки конечной версии. Integration PR готов к приёмке; merge выполняется по выданному разрешению и правилам репозитория. Первые пять пакетов, один PASS или полный source review сами по себе не завершают эту цель.
~~~
