# Goal: лёгкий запуск и web/CLI-управление нодами и майнерами Qaspa

**Дата:** 11 декабря 2026. **Получатель:** тиммейт — исполнитель и интегратор операторского продукта. **Источник назначения:** владелец попросил передать эту задачу для выполнения end-to-end.

## 1. Цель и результат

Реализуй и проверь полный путь: чистая поддерживаемая Linux-машина → проверенный релизный артефакт → первоначальная установка → понятный запуск из браузера → наблюдение за реальным состоянием → управление, обновление и восстановление. Для автоматизации и восстановления предоставь CLI, вызывающий тот же операционный слой.

Передача владельцем этого Goal означает назначение реализации в указанном объёме. Документация PR #81 уже включена в `master` коммитом `d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396`. Начинай с актуального default-branch HEAD либо продолжай уже назначенные implementation branch/PR; закрытую research branch не продолжай и повторно не сливай. Исторические SHA ниже — происхождение исследования, не команда откатить базу. Продолжай через исправления, интеграцию, установленный E2E и применимые проверки до проверяемого результата.

**Кошелёк — полностью отдельная задача.** Здесь нет нового wallet UI, Flutter/TS-приложения, SDK/FFI, генератора ключей, signer, backup или миграции кошелька. Для майнинга принимается готовый публичный payout из существующего процесса Wallet; существующие тестовые процедуры можно использовать как внешние fixtures.

Основной путь: **стандартный Cockpit + небольшое Qaspa-расширение + существующий Bridge и его mining view + один общий локальный слой операций**. Сначала проверь пригодность этого сочетания, затем доведи выбранный путь до рабочего продукта.

### Три пользовательских сценария

| Сценарий | Что пользователь получает | Граница зависимостей |
|---|---|---|
| Запустить свою ноду | Установка, выбор разрешённого профиля, запуск, identity/sync/peers/disk, логи, настройки, обновление и восстановление | Без PostgreSQL, Indexer, Explorer, Bridge и кошелька |
| Подключить ASIC к существующему квалифицированному Bridge | Endpoint, полный payout, optional worker, инструкция для выбранной модели, проверка работы | Без локальной ноды/Cockpit и без выдачи владельцу ASIC доступа администратора Linux-хоста |
| Запустить свою ноду и Bridge | Те же операции управления плюс настройка Bridge и существующее представление майнинга | Один service manager и общий операционный слой |

Первая поддерживаемая конфигурация: **один Linux x86_64/systemd target, один хост, одна созданная role package нода с optional Bridge, один оператор с правами администрирования этого хоста и один названный ASIC model/firmware tuple для аппаратной квалификации**. Для CI начни с native x86_64 Ubuntu 24.04 VM и зафиксируй реально установленные версии. Windows/macOS-браузер — клиент Linux-хоста; распространение ноды под эти ОС сюда не входит.

Для ASIC управление в v1 — подготовить карточку endpoint/payout/worker, наблюдать доступные результаты и диагностировать соединение. Save/reboot/fallback/reapply и остановку устройства выполняет оператор в существующем vendor UI или уже используемом разрешённом инструменте. Qaspa не хранит device-admin credentials и не добавляет discovery, firmware/control API или fleet adapter. Stop Bridge прекращает обслуживание его endpoint, **не выключает ASIC**; карточка объясняет fallback выбранного tuple.

Полный scope и ограничения: [web-first план, §1–4](../research/QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md). Не добавляй fleet management, pool accounting, публичный multi-tenant портал, второй supervisor, auth/metrics database, worker inventory, очередь исполнения, plugin platform или отдельный installer/trust engine. Генезис, PoW/consensus, публичный bootstrap и параметры сети остаются у C/N.

## 2. Что прочитать и чему следовать

1. [AGENTS.md](../../../AGENTS.md), [STATUS.md](../STATUS.md), [MVP](../QASPA_MVP.md), [TEAM_EXECUTION.md](../TEAM_EXECUTION.md) — текущие правила, владельцы и допустимые изменения.
2. [Web-first delivery plan](../research/QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md) — выбранная архитектура, переиспользование, функциональность и единственная исходная оценка.
3. [Bounded agent handoff](../research/QASPA_OPERATOR_AGENT_HANDOFF_2026-12-11.md) — операционный контракт, границы файлов, зависимости и первый проверяемый срез.
4. [Decision study](../research/QASPA_OPERATOR_ONBOARDING_STACK_2026-12-10.md) и [evidence ledger](../research/QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md) — что действительно исследовано/проверено, ограничения готовых проектов и лицензий.
5. [Phase 3](../phases/PHASE_3_SERVICES_RELEASE.md), [Services execution](SERVICES_RELEASE.md), [Mining execution](MINING_NETWORK.md), [launch checklist](../LAUNCH_READINESS_CHECKLIST.md) — существующие контракты и границы общей квалификации. Этот Goal не назначает заново весь Phase 3 или всю готовность сети к запуску.

Этот файл задаёт порядок исполнения операторской задачи. Связанные документы сохраняют свои обязанности; не создавай новые P/G/RQ-номера, протокольные решения или параллельный реестр требований. Более свежие указания владельца и фактические исходники важнее датированного снимка.

### Снимок для начала, а не вечный pin

| Вход | Состояние при подготовке Goal | Действие исполнителя |
|---|---|---|
| Master при исходном исследовании | `4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f` | Проверить свежий head, инструкции и релевантный diff перед кодом |
| [PR #81](https://github.com/qaspa-org/qaspa/pull/81) | MERGED в `master` через `d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396` | Использовать актуальную документацию и назначенную implementation base; merge исследования не означает готовый продукт |
| [Services #55](https://github.com/qaspa-org/qaspa/pull/55) | `21c62b54ca46c5a7c5031f6c94f83106a2796040`, кандидат после исправления layout F1 | Получить release-bundle/artifact/trust contract и актуальный receipt у S; native A→B и координация update отдельно, см. §4 |
| [Admin #73](https://github.com/qaspa-org/qaspa/pull/73) | `942bcc1719a673ab041b2ca564d1a139885c9a5f`, Draft | Private pilot UI и источник повторного использования; не обязательная зависимость node-only |

`services/release-bundle/` поставляется кандидатом Services и отсутствует в исходном дереве исследования #81. Не придумывай содержимое отсутствующего пакета и не сливай чужую ветку ради удобства без существующего согласованного порядка.

## 3. Порядок выполнения

### Шаг 1. Intake, владельцы и первый вертикальный срез

Создай или продолжи один согласованный implementation Draft PR. Зафиксируй exact commit/tree базы, выбранные артефакты и trust inputs, профиль и ожидаемую identity, Linux image/architecture, версии systemd/Cockpit/браузера, доступный test target, лимиты ресурсов и владельцев файлов. Согласуй стык с текущими C/N и S; обычные решения внутри scope принимай самостоятельно.

До fit приложи **исполняемый preflight**, а не только название образа: доступный runner/provider или guest ID; разрешённый способ create/access/collect/destroy; внешний controller и browser route; действующий systemd; intended account/elevation; CPU/RAM/disk limits и срок жизни. Credentials передаются существующим способом, без записи в logs/receipt. Адаптер §9 возможен только поверх уже доступного разрешённого ресурса; он не заменяет отсутствующие credentials, capacity или network access.

Зафиксируй существующий C/N chain/peer fixture и владельца, expected identity, допустимый public test payout и способ начать с пустой data root. Обычный пользовательский payout и опубликованные fixture-адреса — разные входы. Не придумывай сеть или генерацию ключей.

Опиши путь **от исходного доступа к чистой VM до первого входа**: SSH/admin account → штатные Cockpit credentials/elevation → точный URL/transport → проверка сервера/сертификата. SSH key-only image сам по себе не даёт готовый PAM/password login. Не опирайся на заранее созданные автором session/cookie, неописанный password/certificate bypass или глобальную смену SSH/firewall policy. Сохрани исходный административный доступ. Основание: [Cockpit authentication](https://docs.cockpit-project.org/cockpit-guide/latest/guide/authentication.html), [HTTPS](https://docs.cockpit-project.org/cockpit-guide/latest/guide/https.html).

Раздай каждому агенту конкретные writable paths. Root manifests, lockfiles, общий CI, release manifest/verifier и общий контракт имеют по одному writer. Другие агенты возвращают предложения владельцу; не редактируют эти файлы параллельно.

За включённые в оценку **1–2 инженерных дня** получи установленный срез:

**Настоящий вход в Cockpit → установленная Qaspa-страница → структурированный статус реальной ноды → действие над одним принадлежащим задаче unit → видимый результат/journal → восстановление через CLI.**

Проверь intended account/elevation, права, локальные assets/CSP и доступ из удалённого браузера к host-local данным. Уже в fit проверь жизнь длительной операции при закрытии браузера/Cockpit channel: штатный systemd/host execution path сохраняет исполнение и результат либо даёт определённый безопасный interruption outcome, читаемый через CLI. Процесс, привязанный только к браузерной сессии, сам по себе durable operation не обеспечивает. `127.0.0.1` в браузере пользователя не означает Linux-хост: используй документированный host channel Cockpit и общий helper, а не открывай RPC наружу ради UI.

**Выход:** короткий fit receipt с реально работающими entrypoints, выбранным transport/permission path и минимальным контрактом. Если Cockpit требует форка или второго control stack, в пределах этого же fit сравни узкий native-mode существующего Admin, запиши причину и новую оценку. Выбери один путь; не реализуй оба. Материальное расширение scope вынеси владельцу после подготовки конкретных альтернатив.

### Шаг 2. Один операционный контракт

Переиспользуй имеющиеся RPC types/client, профиль, ошибки, release verification и systemd. Выбери минимальный executable entry; текущий terminal CLI ещё не готовый headless operator API: `cli/src/main.rs` запускает terminal flow, `cli/src/modules/rpc.rs` использует wallet context и Debug output.

Контракт должен содержать target/expected identity, время и источник наблюдения, freshness, service state отдельно от chain state, измерения с единицами и unavailable, requested/effective config, валидируемые действия, logical operation ID и pending/final/uncertain outcome. Полное описание — [handoff, §4](../research/QASPA_OPERATOR_AGENT_HANDOFF_2026-12-11.md#4-one-small-contract).

В fit зафиксируй в существующем контракте/runbook **одну конечную таблицу команд и полей v1**: существующий источник, роль, допустимые значения, bootstrap-only/read-only/editable, способ применения и restart. Она покрывает необходимые трём сценариям profile/data-root при установке, выбранные host endpoints/ports и ASIC setup card; посторонние CLI flags/tuning не переносятся автоматически. Profile/data-root после установки не становятся обычными settings. UI и CLI потребляют один список, общий слой отвергает неизвестное поле; свободный YAML editor, schema framework и генератор форм не требуются.

Привяжи operation/result к разрешённому instance, expected profile, canonical config/data roots и версии исходного config. Общий lock охватывает конфликтующие start/stop/config/update из двух вкладок и CLI, а не только повтор одного request ID. Устаревший config apply или повтор того же ID с иными параметрами дают конфликт; поздний status/result другого instance/config/artifact generation не заменяет текущее состояние UI. Перед изменением под общей блокировкой повторно сверяй права, ownership, target и ожидаемую revision; чужой instance не затрагивается. Проверяй allowlist action/unit/path на стороне общего слоя; UI не передаёт произвольный shell script, executable или привилегированный file path.

Базовый объём — один локальный lock на instance и ограниченная запись текущей/последней изменяющей операции. Status/logs не создают durable operations; короткий lifecycle использует lock и фактическое состояние systemd, стадии нужны там, где install/config/update меняют сохраняемое состояние. Повтор/recovery с ID относится к удерживаемой записи; неизвестный или вытесненный ID возвращает unknown/expired и **не превращается в новый запрос на изменение**. Явное новое действие проверяет текущие state/revision. Нужны диагностика и безопасное reconciliation, без бессрочной истории, очереди и автоматического replay любой ошибки; переиспользуй существующий lock/result, если он подходит.

Lock сериализует управляемые Qaspa web/CLI действия. Host-admin может менять unit/config через штатный Cockpit/systemctl или вручную: обнаруженное внешнее изменение требует повторного наблюдения/conflict/reconciliation, а не обещания блокировать root. Второй supervisor или постоянный watcher не нужен.

**Приёмка:** one-shot status выдаёт машинно-читаемый результат без создания/открытия wallet profile, prompt или signing initialization. Web и CLI используют одну валидацию, apply, блокировку и результат операции; новый daemon, database или RPC protocol не требуется.

### Шаг 3. Артефакты, bootstrap и service ownership

В существующем release path подготовь роли node-only и node+Bridge, bootstrap, units, config/data paths и способ открыть web entry. Первый доверенный шаг установки неизбежен до появления Cockpit; после него routine operations выполняются из браузера. На пользовательском хосте не нужны checkout и компилятор.

Сохрани существующую проверку доверия **до выполнения кода из артефакта**; не замени её самопроверкой неподтверждённого bundle. Указывай точный источник trust input и проверенный artifact/profile. Для каждой роли устанавливай только её зависимости.

Запиши **role payload** существующими release metadata: node-only содержит node, выбранный helper, нужные units/config и Cockpit package; node+Bridge добавляет существующий `stratum-bridge` и его canonical view. Full Services bundle, pilot `node-bin` и эти role packages не взаимозаменяемы. Свяжи source revisions → sealed artifact → реально установленные node/Bridge/helper/UI/units; запиши commit test-controller/spec. Во время qualification никаких файлов, подложенных из checkout; изменение содержимого создаёт новый идентифицированный кандидат.

Для Bridge unit обязательны явные `--node-mode external`, абсолютный путь к подготовленному config, существование/валидность файла и согласованные endpoint/`expected_pq_identity`. Без них текущая программа может выбрать Inprocess/defaults; sample config не является operator preset. Missing/invalid config должен давать отказ, без второй ноды или inherited network. Проверь effective argv, `User/Group`, владельцев executable/config/data/result paths и разрешённые writable roots; daemon не должен менять свои binaries или privileged config. Подтверди один ожидаемый node instance и отсутствие лишней data root после install/reboot.

У каждого редактируемого поля один canonical источник. Bridge применяет CLI overrides после YAML: не дублируй редактируемое значение старым `ExecStart` override. `GET /api/config` читает файл и часть первого instance, не полный effective config. В external mode `--testnet` не выбирает сеть удалённой ноды; используй согласованные endpoint и trusted expected identity. Не меняй Bridge precedence и не создавай общий introspection API. Основание: [main.rs](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/main.rs), [cli.rs](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/cli.rs), [E17](../research/QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e17-current-reuse-and-qualification).

До изменения хоста проверь architecture/runtime, доступное место для A+B/staging и допустимый data growth, права/владение directories, выбранные порты и конфликты units. Повторная установка/обновление распознаёт тот же package-owned instance; ручная, pilot или неизвестная установка остаётся внешней даже у того же владельца. При конфликте покажи её и откажи без автоматического import/adoption или очистки диска. Добавление Bridge к поддержанной node-only установке использует ту же ноду/appdir. Multi-instance manager и миграция старых layouts не входят в v1.

Прерванный bootstrap/повторная установка сохраняют данные и дают документированный resume/cleanup. Проверь interruption после staging, после публикации units/config и после первого запуска до final receipt: повтор не требует ручного удаления директорий, не создаёт второй daemon и сначала сверяет фактический этап. Это не требование сделать весь OS package manager транзакционным. Обычные stop/удаление принадлежащих пакету файлов не означают reset appdirs или удаление общего Cockpit.

**Приёмка:** установка с чистой VM из проверенного артефакта, понятные effective unit/config/data paths и boot policy, один владелец lifecycle — systemd. Pilot может обслуживать отдельные fixtures; не запускай один daemon одновременно под pilot и systemd. Повторная установка сохраняет package-owned instance и данные, добавление Bridge не создаёт новую ноду.

### Шаг 4. Настройки, обновление и восстановление

Реализуй общий путь status/config/apply/start/stop/restart/update/result/recovery. Не показывай HTTP 200, старт процесса или устаревший ответ как синхронизированную ноду. Не подменяй отсутствующие значения нулём; для disk capacity используй реальные filesystem measurements, а не placeholder из RPC.

Валидируй candidate до замены рабочего config; публикуй целостное поколение с заданными owner/modes и сохраняй прежнее пригодное состояние. Недопустимый config сохраняет прежний рабочий config. Requested, saved и actually running settings различимы; если сохранение прошло, а restart не прошёл, результат показывает именно этот сбой и recovery. Startup-настройки Bridge вступают в силу после контролируемого restart; **hot reload не добавлять**. Для node-полей используй только существующий подтверждённый способ применения. Достаточно одного поддержанного config-сценария saved/pending → restart → наблюдаемый эффект, плюс отрицательные случаи общей валидации.

Показывай отдельно текущий service state и boot enablement. Stop сам по себе не отключает автозапуск; объясни это в интерфейсе. Обычный apply/update сохраняет намеренно остановленный сервис: не запускай его без явного Start/согласованного действия. До изменения node+Bridge покажи затронутые units и семантику зависимостей; reboot следует установленному boot policy. Отдельный enable/disable UI или менеджер desired state не требуется: достаточно штатного пути и понятного состояния. У systemd `restart` может запустить inactive unit, поэтому не применяй его без учёта исходного состояния ([systemctl](https://www.freedesktop.org/software/systemd/man/latest/systemctl.html)).

Profile/data-location/destructive maintenance следуют существующей отдельной политике, без permanent `--yes`/`KASPAD_NONINTERACTIVE`. Переподключение, reload страницы и повтор нажатия находят удерживаемую исходную операцию; конфликтующий/expired повтор не запускает второе обновление. При недоступном Cockpit CLI может диагностировать и завершить/восстановить тот же операционный путь.

Переход A → B проверяет trust/profile/совместимость до переключения. Appdirs и ожидаемая identity сохраняются. Отдельно проверь ошибку запуска B и прерывание update; оставшийся старый executable не доказывает возможность отката изменённой database. Следуй существующей refusal/restore политике, без автоматического reset, удаления данных или постоянного обхода интерактивных защит.

Для A/B сохрани доступные исходные revisions и hashes обоих артефактов; заранее назови наблюдаемое изменение исполняемого содержимого B и совместимость. Переименование архива или обновление только receipt не доказывает update. При возврате управления сверяй фактически установленную версию, а не только успешный exit code скрипта.

**Приёмка:** compatible update на действительно другой проверенный B; отказ invalid seal/wrong profile/unsupported DB transition; доступный CLI recovery; понятный outcome; сохранённые данные и управление процессами. Особый существующий стык описан в §4.

### Шаг 5. Полные web-сценарии и Bridge

Доведи три сценария из §1. Покажи разрешённый профиль, identity, sync и freshness, peers, реальные ресурсы, bounded logs, причину сбоя, настройки, lifecycle и состояние update. Core UI/assets должны работать без CDN. Ребрендинг ограничь Qaspa-названиями, текстами, конфигурацией, выбранными assets и entrypoints; stock Cockpit не форкай.

Используй существующий Bridge view и его DTO с фактическими единицами, окнами активности и reset semantics: worker activity не равно точному числу подключённых физических ASIC; hashrate — оценка; runtime counters не означают долговечную историю или spendable reward. Поле с неразличимым fallback не показывай как подтверждённую network metric; неподдержанное значение можно скрыть/пометить unavailable. Identity/sync берутся из общего RPC observation path. Software-miner `/stats` и Bridge `/api/stats` не взаимозаменяемы; новый metrics/history store не нужен. Точные поля и ограничения: [E17](../research/QASPA_OPERATOR_ONBOARDING_EVIDENCE_2026-12-11.md#e17-current-reuse-and-qualification).

Сохрани полный payout; если firmware ограничивает длину, можно отказаться от optional worker, но нельзя обрезать адрес. Для внешнего ASIC payout/worker формируют `mining.authorize` username в vendor card и применяются **на устройстве**, а Bridge получает их при авторизации клиента. Изменение карточки не перенастраивает работающий ASIC; проверяется фактически авторизованный canonical destination. Общего Bridge payout override/store нет; `--internal-cpu-miner-address` относится только к internal miner. Карточка содержит модель/firmware, endpoint, действия в vendor UI и наблюдаемый результат ([default_client.rs](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/default_client.rs)).

Существующий Bridge уже встраивает `bridge/static` в binary. Переиспользуй и при необходимости адаптируй эту единственную копию. **Legacy config writer Bridge остаётся выключенным**: не включай `RKSTRATUM_ALLOW_CONFIG_WRITE` и не веди изменения параллельно через `POST /api/config`. Общий helper применяет поддержанные **host-настройки ноды/Bridge**; stats/assets reuse не разрешает второй apply path. Проверь effective environment, read-only legacy endpoint и общий web/CLI результат. Источник: [prom.rs](https://github.com/qaspa-org/qaspa/blob/d7e2c6cc496a180d6a3d4a5af6ba4cc6ebabb396/bridge/src/prom.rs).

Для fresh controlled profile начинай с пустой data root и потреби существующую [C/N bootstrap-процедуру](../../../bridge/docs/README.md#4-bootstrap-a-fresh-tip-then-connect-the-device). Bridge ждёт sync до открытия Stratum; optional internal miner запускается после ожидания. Если нужен отдельный software bootstrap miner, это ограниченный fixture step с thread/pacing budget, штатной остановкой и записанным boundary перед ASIC evidence. Не переноси unsynced-mining режим в public profile. UI различает process running → waiting for node/sync → Stratum listening → device getting work; потеря RPC/ноды не превращается в «всё работает» или restart loop.

ASIC-only требует карточку от владельца квалифицированного Bridge: достижимый endpoint, expected profile, artifact/config receipt, условия доступа, доступное наблюдение и границы доверия. Browser→Cockpit и ASIC→Stratum — разные маршруты. Для self-hosted выбери конкретный разрешённый private Stratum listener; RPC/admin/config остаются приватными. Проверь соединение из заявленного сетевого положения устройства; `localhost` или доступность сервиса из браузера этого не доказывают. Если read-only view отсутствует, достаточно device-side observations и operator receipt в их реальных пределах; публичный dashboard не добавлять.

Не предзаполняй реальный flow публичным fixture/example payout. Валидируй payout существующим codec/payment contract: checksum, допустимые HRP/version/length и canonical encoding. Адрес не содержит Chain ID/genesis и не доказывает владение ключом или backup coverage; эти входы поступают отдельно из trusted profile и существующего Wallet handoff. После save/reboot/fallback/reapply сравни полный **канонический** payout, разобранный Bridge, с handoff; допустимая нормализация codec не должна считаться обрезкой. Отдельно проверь отказ выдачи работы при несовпадении expected node identity даже с корректным адресом. Для внешнего Bridge сведения о цепочке остаются в пределах доверия к его оператору/receipt. Если полный адрес не помещается в firmware, явно откажи для этого tuple; alias/mapping обход не входит в задачу. Основание: [адресный codec](../../../crypto/addresses/src/payment.rs) и [payment contract](../../protocol/PQ_PAYMENT_V1.md).

Cockpit-сессия принадлежит администратору хоста. Скрытие кнопок не ограничивает права; origin check не является auth. Пользователь внешнего ASIC получает инструкцию/разрешённое mining observation, а не host-admin account. Accepted shares не обозначают автоматически полученную или spendable награду.

**Приёмка:** действия из настоящего браузера меняют нужный установленный unit и отражают результат; цепочка ASIC/Stratum использует существующий Bridge; готовые UI/assets и операции не скопированы в отдельно поддерживаемые реализации.

### Шаг 6. Установленный E2E и исправления

Реализуй воспроизводимый тестовый вход и прогони матрицу §5–6 на exact assembled artifact. Расширяй имеющиеся Playwright/release patterns. Логические названия операций в этом Goal — требования, не уже существующие CLI-команды; опубликуй фактически проверенные invocations после реализации.

Исправляй найденные дефекты в своём коде в пределах scope; межкомпонентные дефекты передавай их владельцу с воспроизводимым receipt и продолжай независимые части. Не заменяй installed path source tests или mock-страницей. Для каждого исправления прогони затронутые проверки; финально повтори необходимый интегрированный путь на текущем кандидате.

### Шаг 7. Runbook, независимый пользователь и сдача

Дай тиммейту с macOS/Windows браузером одну опубликованную последовательность: получить поддерживаемое окружение → установить → войти → запустить → диагностировать → изменить settings → обновить → восстановиться → убрать только свои тестовые ресурсы. В runbook должны быть реальные команды, prerequisites и ожидаемые результаты, без скрытых ручных действий.

Попроси независимого от автора человека пройти её; зафиксируй активное время, ожидание отдельно, число попыток, ошибки и помощь. Не выдавай собственный Playwright за human usability. Для ASIC используй имеющееся разрешённое оборудование и владельца N; нет обязанности покупать/арендовать hardware.

Затем выполни независимое review, исправь замечания, проверь применимые required checks и собери receipt §8. Merge выполняй только по действующим полномочиям и правилам репозитория, без снятия защит; этот Goal не назначает слияние чужих #55/#73 и не разрешает публичный deployment или расходы.

## 4. Известный стык обновления: не потерять управление нодами

На исходных версиях `testnet/pilot/pilot.example.json` направляет `binary_dir` внутрь `/srv/qaspa-pilot/bundle/built-cli`. Pilot проверяет recorded process identity, включая `/proc/<pid>/exe`; Services update переименовывает bundle, остановив только Services. Работающая нода остаётся жива, но путь executable меняется и pilot обоснованно помечает процесс `unowned`.

Источники: [config на master](https://github.com/qaspa-org/qaspa/blob/4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f/testnet/pilot/pilot.example.json), [pilot.py](https://github.com/qaspa-org/qaspa/blob/4c9a5ce6741c3060d83246c9e77dc538d8ddfe7f/testnet/pilot/pilot.py), [PILOT.md на #55](https://github.com/qaspa-org/qaspa/blob/7161a5bf74d863b4aaea858edcbf3150c4cc5916/services/release-bundle/PILOT.md), [авторский installed receipt, F1](https://github.com/qaspa-org/qaspa/pull/55#issuecomment-7628769221), [integration follow-up](https://github.com/qaspa-org/qaspa/pull/55#issuecomment-7628896158). Перепроверь актуальный статус исправления при intake.

**Обновление источника:** в #55 уже есть кандидат `21c62b54`: PILOT использует проверенный versioned `node-bin/<commit>` вне заменяемого bundle и guard против занятого bundle. Не назначай его повторную реализацию. [Follow-up на этом head](https://github.com/qaspa-org/qaspa/pull/55#issuecomment-7631982349) сообщает 75/75 release tests, включая три новых случая, но не native real-Qaspa A→B; отмечены остающиеся вопросы сериализации проверки/rename и identity-safe test cleanup. Предыдущий F1 — историческая причина изменения, а не утверждение, что кандидата исправления нет.

Согласуй с C/N и S effective binary paths и переключение, потреби актуальный owner-qualified receipt или внеси узкое согласованное изменение. Контролируемая остановка/переключение выполняется текущим lifecycle owner. Versioned pilot node-bin сейчас не означает автоматически такой же payload для Bridge/operator. Во время update нельзя допускать конкурирующий legacy launch из заменяемого каталога: нужен согласованный exclusion/serialization contract; повторный scan перед rename сам по себе его не заменяет. Не ослабляй PID/boot/exe/argv checks, не переписывай ownership records и не делай произвольный сигнал штатным recovery.

Новый systemd/Cockpit путь отдельно обязан доказать A → B: ожидаемая версия запущена; status/stop/start/restart продолжают работать; orphan/unowned процессов нет; chain/profile/data сохранены. Services PostgreSQL `db_schema` не доказывает совместимость node RocksDB.

Имеющийся installed Explorer/действительно другой bundle receipt полезен, но выполнялся на native arm64 с x86_64 binaries через Rosetta и локальным неопубликованным B. Это не квалификация native Linux x86_64, Cockpit, независимого оператора или исправления F1. Зелёные Services CI не закрывают эти утверждения.

### Минимальная матрица сбоев общей операции

Это проверки уже обещанного config/update/recovery, не новая workflow engine. Используй ограниченную запись/lock из шага 2: target, stage там, где он нужен, исходная/целевая версии и наблюдаемый результат. Автоматический replay и постоянная история операций не требуются.

| Точка прерывания/конфликт | Требуемый результат после повторного входа или CLI recovery |
|---|---|
| Verification/staging до изменения active state | A/config/data остаются действующими; cleanup затрагивает только собственный staging |
| Config сохранён, restart ещё не завершён | Видны requested/effective revision и фактический service state; предыдущий config доступен; нет ложного «применено» |
| Services остановлены, переключение ещё не завершено | Outcome отражает stopped/interrupted; безопасное продолжение или возврат по исходному operation ID, без reset |
| B выбран/запущен, readiness не достигнут | Различимы sync и fault; bounded health deadline; rollback только при доказанной DB compatibility, иначе сохранённые данные/diagnostics и существующий restore path |
| Изменение выполнено, final result ещё не записан | Reconcile по фактической версии/config/unit/profile завершает исходную операцию; повторная мутация не запускается |
| Две вкладки/CLI, stale config, другой target или тот же ID с иными аргументами | Один конфликтующий writer; явный conflict; чужой ресурс не затронут |
| Недостаточно места/нет прав записать durable result/config | Проверить до публикации и после уже выполненного service action: состояние uncertain/interrupted сверяется CLI по artifact/config/unit/data; не заявляются ложный success или полный rollback; данные сохранены, автоматической очистки нет |
| Helper/session погиб, осталась operation record | Возобновление проверяет реального владельца/host state; не снимает активный lock по одному таймеру и не выдаёт неизвестный результат за success |

Ошибки тестируй на owned fixture в границах сценария. Нельзя возвращать зелёный статус отключением проверки, игнорированием failed stop, подменой profile или удалением directory.

## 5. Где выполнять E2E без личного Linux-ПК

| Среда | Что проверять | Условия |
|---|---|---|
| Прямой disposable native Ubuntu 24.04 x86_64 VM job | Установленный Cockpit/PAM/systemd, intended permissions, браузер и CLI, update/recovery | Реальная VM, не обычный container с mock systemd; зафиксированные версии; intended account отдельно от runner с unconditional sudo |
| Отдельная disposable Linux guest VM + внешний controller/browser | Настоящий reboot и возврат управления/данных/сервисов | Controller переживает reboot гостя; service restart/SIGKILL не заменяет reboot |
| Уже доступный общий Linux-сервер | Размещение изолированного test guest, доступ по разрешённому private/SSH channel | Системные изменения, fault injection и reboot только внутри принадлежащего задаче гостя; CPU/RAM/disk limits; чужие процессы продолжают работать |
| Windows/macOS teammate | Запуск готового CI flow, просмотр receipts, ручная работа в браузере через разрешённый доступ | Никаких локальных Linux/systemd, установки кошелька или source build ради пользования UI |

Не обещай nested virtualization на любом CI runner. Сначала используй реально доступный VM path; если его нет, подготовь минимальный адаптер в условной оценке §9. Не создавай VM-management platform и не покупай сервер.

Test resources имеют уникальные run IDs, порты, units и data roots с проверяемым ownership. Cleanup работает по manifest конкретного запуска, отказывается от неизвестного ресурса и сохраняет полезные failure artifacts. Проверь чужой sentinel workload и второй одновременный run до/после своих операций.

Не применять глобальные `pkill`, `killall`, indiscriminate prune/reset, остановку неизвестных compose projects или reboot общего хоста. Повышенные права ограничиваются подготовленным disposable target и документированными нужными действиями.

## 6. Матрица доказательств и границы квалификации

| Сценарий | Что должно быть видно в receipt |
|---|---|
| Clean node-only | Проверенный role payload, пустая data root; нет checkout/compiler и лишних Services/Wallet зависимостей; actual versions, identity и sync |
| Bootstrap/access | Начальный SSH/admin access → проверенный browser URL/login; installer interruption/retry, порт/путь/место conflict; исходный доступ и чужая установка сохранены |
| Bridge ownership/config | Явный external mode, один node instance; missing/invalid config отвергнут; legacy writer выключен; web/CLI используют общий config revision |
| Login/permissions | Реальный Cockpit/PAM login и intended elevation; действие без соответствующих прав отвергнуто; hiding UI не единственный контроль |
| Lifecycle из браузера | Start/stop/restart конкретного unit, реальный service/RPC state и bounded journal; active и boot enablement разделены; остановленный сервис не запускается обычным apply/update |
| Состояния и диагностика | Initial sync, synced, wrong identity/profile, stale/unavailable и fault различимы; filesystem resources измерены |
| Config | Поля совпадают с конечным списком; неизвестное/invalid input отвергнуто без потери рабочего config; одно изменение saved/pending → restart → observed effect, без скрытого CLI override |
| Compatible A → B | Два идентифицированных различных артефакта; правильная версия, те же profile/data; lifecycle ownership после update сохранён |
| Rejected update/recovery | Invalid seal, wrong profile, unsupported DB transition, ошибка запуска B и interruption; нет reset данных или неподтверждённого downgrade |
| Disconnect/retry | Reload/потеря связи/повтор не порождают вторую мутацию; удерживаемый outcome доступен; unknown/expired ID не исполняется как новое действие |
| Web down | CLI использует тот же operational path для диагностики и recovery |
| Offline UI assets | Выбранные core screens/actions работают без загрузки CDN assets |
| Guest reboot | Внешний controller фиксирует тот же guest ID и изменившийся Linux boot ID; checkpoints/identity сохранены, units следуют установленному boot policy, lifecycle доступен в пределах deadline |
| Software mining | Fresh controlled bootstrap и boundary записаны; установленный Bridge: job → submit → fixture результат, корректные единицы/activity/reset labels; один connect/subscribe или direct-node miner API не заменяют этот путь |
| ASIC route/payout | Endpoint достижим из сети клиента; нет fixture payout по умолчанию; invalid checksum/encoding или unsupported HRP/version/length отвергнуты; canonical complete destination сохранён. Wrong node identity проверяется отдельно от адреса |
| Physical ASIC | Названные model/firmware; full payout, save/reboot/fallback/reapply; отдельно reward → maturity → spend через существующую Wallet/Mining процедуру |
| Cleanup и параллельность | Удалены только принадлежащие run ресурсы; sentinel и второй run не нарушены |
| Non-author flow | Человек проходит опубликованный путь; записаны время, ошибки и подсказки; аппаратные/неисполненные части обозначены отдельно |

В fit сопоставь строки software-матрицы с конечным набором проверок выбранной конфигурации. Общие config/update/locking failures проверяй на общем операционном пути, не перемножай каждый отказ на все роли и браузеры. Отдельные installed journeys покрывают реальные различия payload/пользовательского пути. Новый тест добавляется для конкретного непокрытого риска.

Для каждого сценария до запуска укажи fixture/input, действие, независимый observable assertion, deadline и восстановление состояния. Deadline выбирай по конкретной fixture, без придуманного универсального времени sync/reward и без изменения consensus/difficulty. При timeout сохрани фактический FAIL/NOT RUN и причину; фиксированный sleep, HTTP 200 или открытый TCP socket не заменяют assertion. Сохрани boot ID (например, `/proc/sys/kernel/random/boot_id`) и guest ID с обеих сторон reboot: новая пустая VM не доказывает сохранность прежнего гостя.

Software, hardware и human evidence не взаимозаменяемы. Действующая [owner-deferred ASIC граница](MINING_NETWORK.md) сохраняется: аппаратный NOT RUN **не блокирует квалифицированную software delivery/closed pilot**, не становится новым required CI gate и не разрешает покупку оборудования. При этом hardware-qualified готовность/закрытие G5 без named-device evidence не заявляется. Для независимого пользовательского прогона нужен реальный человек; при отсутствии участника software result и usability observation фиксируются отдельно, с исполняемой оставшейся процедурой и владельцем.

Documentation merge означает принятие этого задания. Implementation merge выполняется по repository rules после предъявления software acceptance и remaining observations; сам merge не закрывает непроведённые проверки. Закрывай текущий применимый milestone и явно сохраняй отложенные hardware/human ограничения, без общего «всё проверено». Уже квалифицированные receipts потребляются только в пределах exact source/artifact/profile и доказанного сценария.

## 7. Claude Code: роли, модели и effort

Используй одну основную Claude Code-сессию с обычными subagents. Отдельная Agent Teams/orchestrator-инфраструктура для этого Goal не нужна. Это рекомендация по разделению труда и затратам, не гарантия результата выбранной модели.

| Роль | Model alias | Effort | Ответственность |
|---|---|---|---|
| Lead / интегратор | `opus` | `high` | Intake, первый срез, общий контракт, назначение writable paths, стыки владельцев, итоговый verdict |
| Operations / release / systemd | `sonnet` | `high` | Единственный shared helper, config/update/recovery, role packaging/units в согласованных файлах |
| Cockpit / Bridge UI | `sonnet` | `medium` | Web journeys, состояния, локальные assets, потребление общего контракта; `high` только для конкретного сложного стыка |
| E2E / изоляция / recovery | `opus` | `high` | Установленный artifact, test environment, матрица отказов, реальный guest reboot и exact receipts |
| Независимый reviewer | `opus` | `high` | Read-only проверка scope, дублирования, lifecycle/recovery и достоверности evidence; не ревью собственного implementation slice |

Порядок: lead и fit → согласованный контракт → максимум три параллельных worker-потока (operations, UI, E2E) → интеграция → независимый reviewer. Это лимит задачи для контроля конфликтов, не технический лимит Claude Code. Не запускай пять конкурирующих writers и не давай агентам всю задачу без границ.

Каждому передай этот Goal, exact baseline, allowed paths, конкретный вход/выход, запреты из §1, нужные строки матрицы §6 и формат receipt §8. При worktrees явно задай согласованный commit; не полагайся на случайный текущий HEAD. Только lead меняет shared contract/общие файлы либо явно передаёт единоличное владение.

Пример старта основной сессии:

```sh
claude --model opus --effort high
```

Пример опционального custom subagent в `.claude/agents/qaspa-operator-web.md`:

```markdown
---
name: qaspa-operator-web
description: Implement the assigned Qaspa Cockpit interface within the operator Goal.
model: sonnet
effort: medium
---
Follow docs/product/execution/OPERATOR_ONBOARDING_GOAL.md.
Change only paths explicitly assigned by the lead.
Consume the agreed operation contract; return changes, exact checks and remaining gaps.
```

Не требуется коммитить набор agent-конфигов ради самого продукта; используй существующий рабочий способ делегирования. Фактические supported fields — `model` и `effort`, а не выдуманные `reasoning_effort`/`thinking_budget`. `CLAUDE_CODE_EFFORT_LEVEL` может перекрыть per-agent effort; проверь effective settings. Не обходи ограничения организации/провайдера.

Aliases зависят от провайдера и меняются со временем: запиши версию Claude Code и реально выбранные model/effort в receipt. `max`/`xhigh` не включать всем по умолчанию; использовать только для конкретной сложной проверки с понятной причиной. Конфигурацию проверено по официальным [model configuration](https://code.claude.com/docs/en/model-config) и [subagent docs](https://code.claude.com/docs/en/sub-agents) 11 декабря 2026.

## 8. Приёмка и итоговый receipt

Software milestone завершается работающей реализацией, PASS применимых software-сценариев/required checks и независимым review. Итог содержит **три отдельных статуса: software delivery, independent usability, physical ASIC qualification**. При owner-deferred hardware или недоступном человеке укажи NOT RUN, владельца, необходимый вход и исполнимую оставшуюся процедуру; не удерживай VM и не продолжай ожидание без назначенного внешнего запуска. Это не разрешает объявить hardware/usability PASS. В существующем PR/evidence location публикуй:

1. Выбранный source commit/tree, artifact A/B hashes/seals, профиль/identity, Linux image/arch и версии Cockpit/systemd/браузера; exact commit для каждого результата.
2. Изменённые пути и владелец capability; какие готовые компоненты использованы и почему нет второго installer/controller/config/update engine.
3. Реальные install/helper/E2E invocations, результаты PASS / FAIL / NOT RUN по §6, релевантные CI run/job links; sanitized browser report/trace/screenshots и service/operation logs.
4. Отдельные receipts update/recovery/reboot/cleanup; подтверждение сохранения appdirs/identity/lifecycle ownership и отсутствие влияния на чужую нагрузку.
5. Hardware tuple и ограничения, независимый human attempt и помощь; отсутствие аппаратного/человеческого прогона нельзя маскировать программным PASS.
6. Измеренный substantive implementation/config LOC отдельно от test LOC, исключённые generated/vendor/lockfile changes, расхождение с оценкой и причина.
7. Результат независимого review, применимые required checks, актуальный PR/merge status и конкретные оставшиеся ограничения. Публичная готовность сети/кошелька этим не объявляется.

**Продолжение после прерывания агента.** Поддерживай один короткий progress receipt в существующем PR/evidence location: exact source/artifact, завершённые шаги и evidence links, текущие CI run/job IDs, owned target/run ID, незавершённые operation IDs, следующий шаг. Новый агент сначала сверяет live head и состояние записанных jobs/операций и подключается к ним. Потеря контекста не повод повторить install/update или создать ещё один guest. Истёкший target/изменённый artifact требуют нового run ID и явного ограничения старых PASS. Дополнительная база/оркестратор не нужны.

Очередь CI, runner, работающий build или test не являются завершением и сами по себе не блокировка. Продолжай независимые части, дождись штатным механизмом, изучи результат и исправь дефект. Не делай частые повторные запуски и не считай queued/running/skipped или zero matched tests за PASS.

Перед итогом повторно сверь live head. Не переноси PASS на изменившийся код без оценки затронутого поведения; не перезапускай всю несвязанную инфраструктуру ради документационного diff. Не снижай branch protections, assertions или права проверки ради зелёного статуса.

Публикация и обсуждение остаются в qaspa-org/qaspa. Соблюдай AGENTS: не уведомляй/не тегай upstream и не создавай cross-repo conversation references. Для стороннего кода следуй [reuse/license map, §4](../research/QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#4-reuse-and-reference-map-for-implementers): Kaspa NG — reference в согласованных пределах, не разрешение копировать ограниченный код/assets. Фиксируй source/license/attribution; не переписывай готовые разрешённые компоненты без необходимости.

## 9. Оценка объёма и времени

Подробный breakdown остаётся в [плане, §5](../research/QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md#5-scope-and-estimate). Детализация Goal не добавляет второй бюджет.

| Объём | Оценка |
|---|---:|
| Содержательная реализация и необходимая конфигурация | **1 950–3 800 LOC** |
| Целевые тесты, установленный E2E, recovery/isolation | **1 550–3 050 LOC** |
| Всего | **3 500–6 850 LOC** |
| Рабочий ориентир для планирования | **около 3 000 + 2 300 = 5 300 LOC** |
| Условно, если нет переиспользуемого disposable-VM path | **ещё 100–250 orchestration/config + 150–300 tests = 250–550 LOC** |

Qaspa-адаптация (450–950 implementation + 250–600 tests), ребрендинг (100–250 implementation), packaging и first fit уже внутри основных строк. Не складывать их повторно. Vendored/generated code, механические lockfile changes, документация и шаблонный scaffold не считаются продуктовым implementation LOC. Содержательные units/config/CI orchestration считаются отдельно от автоматически созданного boilerplate.

Базовый труд: **14,5–27 инженерных дней по 6 продуктивных часов = 87–162 часа**, обычно 3–6 рабочих недель для одного опытного исполнителя. Два согласованных потока могут сократить календарь примерно до 2–4 недель при готовых входах; токены/число агентов сами по себе этот срок не гарантируют. При условном VM-adapter добавь 1–3 дня; общий диапазон тогда **3 750–7 400 LOC и 15,5–30 инженерных дней**.

Дополнительная детализация этого Goal раскрывает уже учтённые packaging/config/update/Bridge/E2E строки: first-access preflight, external Bridge mode, один config writer, fresh-tip bootstrap, interruption/concurrency и доказательства reboot. Не прибавляй отдельный бюджет за повторное описание. В fit явно проверь, помещается ли обнаруженная интеграционная работа в эти строки; доказанный пробел fixtures/контракта требует прозрачной переоценки, а не скрытого расширения.

Уверенность оценки — **5/10 до first fit**. Измерь первый срез и пересчитай оставшийся объём по фактам, сохраняя scope и объясняя delta. Ожидание синхронизации, CI и доступа к устройству учитывается отдельно от продуктивных инженерных часов. Новый кошелёк и его платформы в этих цифрах отсутствуют.
