# Решения для реализации и запуска Qaspa

Это crosswalk пакетов синхронизации DEC-01…10 к принятому product plan, а не
второй набор продуктовых решений. [OPEN_DECISIONS](../../product/OPEN_DECISIONS.md)
и [Decision register §1](../../product/DECISION_REGISTER.md#1-decisions-already-accepted)
фиксируют принятие направления владельцем 5 декабря 2026 года. Не спрашивай его
повторно о неизменённых выборах. Acceptance направления не означает замороженные
protocol bytes, независимое cryptographic approval, runtime PASS или разрешение запуска.

Source refs и границы аудита — в [VALIDATION](./VALIDATION.md) и canonical TSV;
действия sync — в [IMPLEMENTATION](./IMPLEMENTATION.md) и
[implementation-map.tsv](./implementation-map.tsv). Product scope и closure —
в [product execution map](../../product/README.md), [D01–D19](../../product/DECISION_REGISTER.md)
и [Phase 0](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md). D-номера product register
и DEC-номера этого файла — разные пространства имён.

## 1. Принятое направление и оставшиеся решения

**Принято:** transparent PQ Stage B сначала; invoice-only Stage A позднее на той же
цепи. B включает fresh independent genesis/no premine, explicit 32-byte Chain ID,
strict-PQ monetary eligibility, общий compact payment/change/reward contract,
условный ML-DSA-44, chain-bound signing с fixed nonempty context и hedged signer,
compact Bech32m direction, рабочие wallet/recovery, solo Stratum/ASIC и services.
Первый A использует неизменённые released B consensus и normal relay rules.

**Полный B требует G0–G5 и G7–G9**, включая реальный ASIC reward/maturity/spend
и node → indexer → DB → API/socket → browser. Первая CLI/software money slice —
промежуточный integration checkpoint, не сокращённый полный B. G6 относится к A;
он вне B scope, а не «пропущен с PASS». Pool/faucet/Flutter и дополнительные signer
platforms не становятся обязательными для первого CLI B только из-за наличия source.
См. [MVP acceptance](../../product/MVP_ACCEPTANCE.md) и
[B-to-A compatibility](../../product/UPGRADE_COMPATIBILITY.md).

**Уточнение владельца для первого B:** wallet RBF/fee-bump replacement и on-chain
abandon исключены. Безопасный повтор той же сохранённой операции и её подписанных
байтов обязателен; существующее node RBF admission не удалять. Уточнение клиентских
границ подготовлено в [PR #28, 70eda007](https://github.com/qaspa-org/qaspa/pull/28)
([точный документ](https://github.com/qaspa-org/qaspa/blob/70eda007e093b63418a0c9293527e5e73ea203ed/docs/product/details/WALLET_RECOVERY.md#52-scoped-handles-without-eternal-retry-logs)),
Draft на момент привязки: это document handoff, а не merged implementation или PASS.

| Что ещё закрыть | Кто и как |
|---|---|
| Exact identity construction, digest/output/address/witness bytes, opcode allocation, signing API/context/modes, dependency/RNG profile, storage/client contracts | Engineers и профильные reviewers по P0; один planned normative artifact docs/protocol/PQ_PAYMENT_V1.md и planned corpus testing/fixtures/pq_payment_v1.json с schema/README. Эти файлы ещё нужно создать; данный crosswalk их не заменяет. |
| Измеряемые resource/fee limits и supported target qualification | Implementation owners: определить candidate method/envelope, реализовать и измерить; закрыть final values перед G0 release PASS. |
| D07 supply/emission/BPS/maturity/launch difficulty; D17 hashrate assumptions, confirmation guidance и допустимый launch risk; D18 workload/hardware/bandwidth target | Product owner с конкретными подготовленными вариантами и evidence. Унаследованные Kaspa constants не являются launch choice. |
| Материальное отклонение от принятого направления | Owner после исследованного tradeoff: например другой suite/security claim, несовместимый address UX, изменённый PoW/trust model или A с consensus upgrade. |
| Merge, activation, release и внешнее deployment | Отдельные repository/product gates. Product direction не предоставляет автоматически разрешение на эти действия. |

**Начало реализации, contract freeze и приёмка различаются.** Independent maintenance,
source mapping, fixture/benchmark harness и прототипы продолжаются. Byte-dependent
production slice получает settled contract revision; измерения, требующие её кода,
закрываются после реализации. Не требуй будущего E2E PASS до написания этого E2E.
Не меняй канонические historical PORT/ADAPT/REJECT/DEFER/KEEP_QASPA задним числом:
новый product contract имеет явную область применения и отдельную реализацию.

## 2. Crosswalk DEC → product D

| Sync ID | Product closure | Пакеты-потребители |
|---|---|---|
| DEC-01 | D01/D02/D07 | WP-03.IDENTITY; identity adapters WP-10/12 |
| DEC-02 | D03/D05/D06/D18/D19 | WP-02, WP-06.PQ_SPEND, WP-08, WP-10.B |
| DEC-03 | D03–D06/D08–D10/D18/D19 | WP-06.PQ_SPEND, WP-07/08, WP-10.B, WP-11.C, WP-13 |
| DEC-04 | D01; affected D04/D06/D19 | WP-06.TXV1_VM, WP-08, WP-09, WP-04, WP-10.E/F/G |
| DEC-05 | D04/D08–D10/D14–D16 | WP-10.B/C, shared B foundation и later product P4 |
| DEC-06 | D04/D07/D11–D13/D18 | WP-11; selected additional consumers WP-12 |
| DEC-07 | D13/D17 | WP-03/05/11/13/14 |
| DEC-08 | D02/D10–D12 | WP-10 RPC и WP-12 services |
| DEC-09 | D13/D16/D18 | WP-13 и product qualification |
| DEC-10 | D01/D13/D16/D19 | WP-00/14 и release ownership |

Это dependency map, не дополнительный product backlog. Sync packages и product
P0–P4 учитывают общую работу один раз. P0-01 потребляет относящийся к контракту
migration/opcode map; завершение всех несвязанных upstream SHA не требуется для B.

## 3. Карточки решений

### DEC-01 — Идентичность сети

**Направление принято:** immutable 32-byte Chain ID + genesis fingerprint,
fresh independent reproducible genesis без premine.
[D02](../../product/DECISION_REGISTER.md#d02--chain-identity-genesis-and-address-network-binding),
[P0-03](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md#p0-03--freeze-chain-id-construction-and-genesisnetwork-binding).

- **Действия:** WP-03 описывает non-circular construction, distinct qualification/production instances, trusted expected configuration и enum/Serde/Borsh/protobuf/address/port/DNS/P2P/RPC/wallet/DB consumers. Enum versus overlay — внутренняя реализация принятой identity, не альтернатива Chain ID.
- **Вход:** выбранная source base и P0-02 claim/profile; mapping и disposable vectors можно делать сейчас. До byte-dependent signing нужен определённый identity contract; реальные public genesis values могут следовать позже из той же конструкции и D07 parameters.
- **Приёмка:** одинаковая identity во всех consumers; wrong-chain/genesis и ambiguous mapping отвергаются; endpoint-advertised identity не становится доверенной автоматически. Совпадение RPC identity не доказывает истинность его UTXO/history. TN10/TN12 seeders/genesis/activation defaults не копировать.

### DEC-02 — ML-DSA suite и бюджет

**Принят условный ML-DSA-44**, с reviewed security profile, подходящим signing API,
dependency lifecycle и qualified randomness. 65 — исследуемая альтернатива при
выявленном несоответствии цели, не предпочитаемый default и не обязательный второй suite.
[OPEN §3](../../product/OPEN_DECISIONS.md#3-ml-dsa-parameter-set),
[D05](../../product/DECISION_REGISTER.md#d05--signing-suite-randomness-and-dependency-lifecycle).

- **Действия:** pin точный lock/API/features/toolchain; реализовать context-aware fallible hedged signing и deterministic verification; проверить key import/pair consistency, secret copies/zeroization и error paths. RNG/context failure не переключает signing на deterministic, empty-context или classical fallback.
- **Вход:** accepted direction и D18 target envelope; API research, публичный test corpus и benchmark harness доступны сейчас. Exact suite/message/context/target contract закрыть до encoding freeze; измерения и independent review — до release qualification.
- **Приёмка:** совместимые vectors и реальный sign/verify/restore на каждом заявленном target; реальные witness bytes, per-input и full-transaction resource costs, latency/memory/propagation. 44→65 или снижение security claim — конкретное материальное решение, а не выбор после удобного benchmark.

**Граница альтернативы 65:** baseline check_mldsa_signature в crypto/txscript/src/lib.rs
жёстко использует Level2, signature 2,420 и public key 1,312 bytes. Для Level3 в
crypto/mldsa/src/params.rs размеры 3,309/1,952; signature+sighash = 3,310 превышает
2,500-byte VM/ScriptBuilder element limit, а reveal полной signature+key содержит
минимум 5,261 raw bytes до framing. Whole-scriptSig relay cap отдельно равен 2,500.
Это обоснование дополнительной node/wallet работы при выборе 65, не требование её
включить в B. Исторические 3,739-byte witness и 4,000-byte policy для 44 тоже
кандидаты, которые нужно пересчитать по финальному контракту.

### DEC-03 — Компактная награда и обычный PQ spend

**Принят один compact enforceably-PQ contract** для B payment/change/reward
и первого A. Generic ScriptHash без ограничения действительной authorization
semantics этого не доказывает.
[P0-04](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md#p0-04--define-strict-pq-eligibility-for-every-monetary-path),
[shared contract](../../product/UPGRADE_COMPATIBILITY.md#4-the-shared-b-output-and-spend-contract).

- **Действия:** WP-06.PQ_SPEND вместе с P0 определяет collision-free distinct Qaspa verifier/template, canonical commitment/address/witness, chain-bound preimage/context и supported modes. Проверить полный opcode/version map, включая 0xa7 и 0xc0/0xc4; номера этим планом не назначаются. Compact standard Bech32m direction не означает, что inherited codec уже совместим; digest/length/network mapping закрываются совместно.
- **Consensus:** для fresh public B разрешить только frozen monetary semantics на creation, populated-input spend, reward payload/construction и full block boundaries. Unknown spendable versions, legacy direct-ML-DSA/classical/generic paths не обходят strict-PQ policy. Historical 4e8f3135 и serialized/source compatibility сохраняются в явно поддерживаемых legacy/development profiles; это не требование включить их денежные пути в B.
- **Действия consumers:** class-aware admission и раздельные element/scriptSig/transaction/block bounds; actual core compute/transient/storage mass и wallet estimates; coinbase limits и все DAG reward branches. WP-10.B обеспечивает covered independent-key inventory, durable allocation/pending signed bytes и recovery по [P0-11](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md#p0-11--define-the-minimal-keybackup-contract-needed-in-b).
- **Вход/приёмка:** P0 settled semantic/byte contract перед dependent production slice; candidate fixtures и harness можно писать раньше. Реальный reward → maturity → CLI payment/spend → peers → clean restore → spend проходит normal policy; independently checked bytes/amounts/mass и defensive rejection cases совпадают у node/wallet/services. Shared B format/relay/recovery нельзя отложить до A.

### DEC-04 — Toccata и связанный upgrade

**Отдельный sync/baseline выбор; B→A не утверждает Toccata adoption или activation.**
[D01](../../product/DECISION_REGISTER.md#d01--selected-source-baseline-and-integration-order)
требует выбранную coherent base, а не обязательный replay всех upstream изменений.

- **Действия:** независимые correctness/maintenance fixes сейчас; для выбранного upgrade согласовать tx/header/script versions, hashing/sighash, mass/gas/lanes, schema/SMT/SeqCommit, P2P/IBD и client codecs. WP-06/08/09/04/10 — совместные consumers одного контракта; optional ZK имеет отдельный justified scope.
- **Вход:** relevant audited patches, selected base, явно назначенный upgrade milestone и contract. Generic maintenance не ждёт DEC-04. Связанные slices можно разрабатывать параллельно; co-requisites для активации не образуют запрет начинать код.
- **Приёмка:** pre/at/post-boundary и retained-profile vectors, recovery/rebuild, mixed peers, state/root/readback и согласованность admission/block rules. Не копировать чужой DAA threshold; monolithic merge не становится готовым PORT.
- **Граница:** full sync DEFER slices остаются в backlog. После public B несовместимые protocol changes — отдельный reviewed upgrade; первый A обязан работать на unchanged released B и не может требовать эту активацию.

### DEC-05 — Stealth и PQ-обещания

**B transparent; первый A — private one-time key-hash invoices позднее.**
Старый ML-KEM discovery и нынешний classical stealth не являются принятой
реализацией первого A.
[OPEN §18](../../product/OPEN_DECISIONS.md#18-stage-a-receiver-discovery-ml-kem-vs-invoice-only-key-hash),
[D14–D16](../../product/DECISION_REGISTER.md#4-decisions-before-a-with-no-additional-b-dependency).

- **Действия:** сохранять source/history, master/delegation formats и recoverability поддерживаемых legacy profiles; не активировать их несовместимые monetary paths в B. Shared B key inventory/backup contract реализовать сейчас. Product P4 добавляет durable invoice reservation, private delivery, advisory expiry, reuse/late-payment/reorg и metadata recovery к тем же обычным ключам.
- **Вход:** A-consuming contract — exact released B artifacts, shared format и covered-key primitive. Invoice UX/spec research можно вести раньше; настоящая released-B compatibility qualification проводится после B release.
- **Приёмка:** A payments/spends принимают неизменённые B node/miner/service binaries под normal policy; B UTXOs и содержащие их ключи backups сохраняются. Нет обязательного sweep, нового asset/genesis/account, consensus/relay change или routine full reindex. Receiver privacy review отражает прозрачные amounts/graph/co-spending и отсутствие ретроспективной анонимности.

### DEC-06 — Mining и дополнительные consumers

**Solo-first принят; полный B включает Stratum/ASIC reward lifecycle.**
Pool позднее, после квалификации его accounting и выбранного payout contract.
[OPEN §6](../../product/OPEN_DECISIONS.md#6-pool-payouts-and-initial-mining-mode),
[G5](../../product/MVP_ACCEPTANCE.md#g5--pq-coinbase-and-mining-reward-lifecycle).

- **Действия:** WP-11 hardening и common compact payout; проверить все reward-producing DAG branches, authoritative acceptance/maturity и fee accounting. WP-10.B/13 дают настоящий CLI reward spend. Зафиксировать ASIC/firmware/bridge/profile; pool/faucet/Flutter добавлять только с собственными real signer/accounting/recovery gates.
- **Вход:** identity/output/signing и candidate resource contracts; early software funding/harness доступны до hardware qualification. D07 economics и D18 workload должны закрыться на своём этапе.
- **Приёмка:** named real ASIC находит accepted block, reward созревает, обнаруживается и тратится по approved PQ contract. Software miner или один принятый synthetic block не закрывает G5; отсутствие ASIC не останавливает independent implementation. Pool не наследует classical signer или generic Kaspa adapter как PQ payout.

### DEC-07 — PoW и launch risk

**Приняты kHeavyHash/open participation и fair-launch direction.**
[D17](../../product/DECISION_REGISTER.md#d17--pow-security-and-confirmation-policy)
оставляет конкретные risk assumptions и operating policy для owner/N lane.

- **Действия:** сохранить PoW/ASIC compatibility при sync; собрать количественные hashrate/concentration assumptions и uncertainty, confirmation guidance и пределы принятия платежей. Объяснить, что PQ authorization не защищает от reorganizations.
- **Вход:** model/scenario preparation сейчас; public-launch policy перед final freeze/release. Другой PoW, merge-mining, checkpointing или permissioned mining — отдельное материальное решение.
- **Приёмка:** опубликованная policy согласована с реальными wallet/explorer pending/accepted/reversed states; не обещает конечное число confirmations как защиту при устойчивом dominant hashrate. D17 не является prerequisite обычных DB/wallet/CI fixes.

### DEC-08 — Explorer и восстановленные services

**Node → indexer → DB → API/socket → browser входит в полный B (G8).**
Дополнительная аналитика не становится consensus prerequisite.
[D11/D12](../../product/DECISION_REGISTER.md#d11--rpc-sdk-and-service-contracts),
[G8](../../product/MVP_ACCEPTANCE.md#g8--explorer-and-service-consistency).

- **Действия:** WP-12 сохраняет provenance/licensing и делает actual identity/codec/amount/accepted-state adapters; целые atomic amounts, bounded queries, backfill/live cutover, durable cursor/effects, restart/replay/reorg и coverage/readiness. Private invoice labels не добавляются в обязательную публичную chain schema.
- **Вход:** source intake PR20 остаётся отдельным и PAUSED до явного возобновления; проверенные slices из него можно рассматривать по действующим intake rules без blanket branch merge. Parsers/fixtures и infrastructure идут параллельно; live qualification потребляет real WP-13 monetary/network evidence.
- **Приёмка:** node/DB/API/socket/browser согласованы на одном объявленном checkpoint; unavailable/lag/incomplete history показаны честно; restart/replay не создаёт duplicate credits. Mock HTTP, no-op seed/readiness echo или screenshot не закрывает G8. Сервисы, не включённые в этот gate/profile, сохраняются в дальнейшем backlog.

### DEC-09 — Сетевая квалификация

**Исполнить product qualification по объявленным local/demo/public profiles.**
[D13](../../product/DECISION_REGISTER.md#d13--release-profiles-hardware-and-public-launch-decision),
[Qualification plan](../../product/QUALIFICATION_PLAN.md).

- **Действия:** WP-13 использует concrete test identities, normal policy и реальные processes для payments/rewards/recovery, multi-node propagation, fresh/resumed IBD, restart/reorg и selected resource workload. Для включённого SMT сравнить state/root/readback; одна DAA/pruning-point метка недостаточна.
- **Вход:** independent harness сейчас; каждая executable slice получает свои producer artifacts/contract/fixtures. Не требовать завершённого всего network E2E для раннего funding или написания consumers.
- **Приёмка:** exact SHA/tree/config/target, commands/scenarios, actual counts/observations и PASS/FAIL/NOT-RUN. Missing daemon/peer/fixture/DB/ASIC вызывает failure или явный незакрытый gate. Root CI с ignored/skipped tests не объявляется денежным E2E. Disposable/resettable test profile не переносится в public-history claim; duration сама по себе не gate.

### DEC-10 — Review, merge и release

**Принятое направление не заменяет independent review или owner/repository gates.**
[Phase 0 closure](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md#p0-15--close-the-release-freeze-with-measured-evidence)
и [public-funds boundary](../../product/UPGRADE_COMPATIBILITY.md#91-the-public-funds-boundary).

- **Действия:** WP-14 собирает exact source/base/test-merge tree, required checks, meaningful runtime evidence, independent review disposition, normative/corpus revision, final parameters/genesis, reproducible artifacts/checksums и recovery/runbook. Одна primary integration PR кампании, logical commits и существующие отдельные intake lanes; не создавать PR на каждый файл/пакет.
- **Вход:** code/source review могут идти до final measurements; технический gate закрывается конкретным artifact. Учитывать уже данную авторизацию; не придумывать approval, не снимать branch protection и не подменять GitHub APPROVED маркером agent source review.
- **Приёмка:** все applicable B G0–G5/G7–G9 выполнены; A отдельно закрывает G6 и affected shared gates на preserved released B. Owner получает reviewable merge/release/deployment result. Разрешение merge документации не разрешает автоматически launch или activation.
- **После public B:** genesis/Chain ID/history/valid UTXOs сохраняются; software rollback не является network reset. Необходимый несовместимый protocol repair имеет отдельные activation/funds effects. Сохранять реальные B binaries/config/state evidence для A; перестроенный B с A patches не доказывает unchanged-binary compatibility.

## 4. Как фиксировать закрытие

В существующем tracked decision record/нормативном artifact записать applicable
D/DEC/P/WP IDs, accepted direction, точное выбранное поведение, source/tree,
contract/corpus revision, профиль/targets, rejected alternatives, rationale,
review disposition, измеренные и ещё provisional значения, consumer/owner и gate.
Состояния Accepted direction → Defined → Implemented → Qualified различаются;
qualification не переносится на изменённые inputs без impact review.

При изменении baseline или контракта применить
[Phase 0 change-impact rules](../../product/phases/PHASE_0_PROTOCOL_FREEZE.md#8-contract-change-and-requalification-rules):
переоткрыть затронутые definitions/evidence, продолжить независимые пакеты.
Routine implementation choices решаются инженерами; owner получает только
исследованный материальный tradeoff или названные D07/D17/D18 launch inputs.
