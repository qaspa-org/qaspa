# Технический план: единая диагностика узла и сервисов (`doctor`)

**Статус:** технический план к заданию `DOCTOR_COMMAND_PLAN.md` (раздел 7), редакция 4 после ревью владельца и
уточнения с решениями в #123 (раздел 11). Кода нет. Все вопросы раздела 10 закрыты: решения, которые ревью помечало «В»,
владелец поручил принять ревьюеру, и они приняты в уточнении к ревью. Реализация начинается после просмотра этой
редакции. Ссылки `файл:строка` даны на master `05f09c97` (он же текущий `origin/master`) и сверены заново для этой
редакции; ссылки, которые не удалось подтвердить, убраны.

## 0. Поправки к заданию

Инвентаризация нашла расхождения с разделом 2 задания. План исходит из фактического кода.

| Задание | Код |
|---|---|
| `status` отдаёт `qaspa.operator.result.v1` | `status` отдаёт отдельную схему `qaspa.operator.status.v1` (`operator/helper/src/main.rs:1199`). `result.v1` это конверт остальных команд: `op`, `act`, `config set`, `install`, `update`, `bridge setup` (`main.rs:541-548`). Cockpit принимает только `status.v1` (`operator/cockpit/qaspa/qaspa.js:516-519`). |
| Три источника статуса | Их больше. Кроме названных: лаунчер C/N `testnet/pilot/pilot.py status --json` (единственный, кто читает `/stats` программных майнеров, `pilot.py:489-498`), API `/ready` (`services/api/cmd/api/ready.go:141-276`), Socket.IO `/ready` (`services/socket/main.py:35-50`) и `preflight.py` с проверками 1-10 (`services/release-bundle/preflight.py:153-250`). |
| `pilot.sh status` покрывает сервисы | Только в раскладке пилота: без `pilot.env` и трёх узлов команда отказывает (`services/release-bundle/pilot.sh:21-25`). В одноузловой раскладке `RUNBOOK.md` есть только шаг `check`. |
| Источники дают вердикт | Вердикта нет ни у кого, кроме `pilot.sh status` (0 = OK, 1 = DEGRADED). `qaspa-operator status` всегда завершается с 0, если конфиг прочитан (`main.rs:1286`). Уровня `warn` и поля «следующее действие» нет нигде. |
| Только чтение | `pilot.sh` при любой подкоманде, включая `status`, выполняет `mkdir -p "$RUN" "$LOGS" "$BACKUPS"` в общем прологе (`pilot.sh:34`). Это исправляется в самом `pilot.sh` (2.7). |

## 1. Инвентаризация

Роли: N — узел под systemd (раскладка оператора, `operator/`), B — N + Bridge, S — сервисы (бандл сервисов: пилот или
одноузловой RUNBOOK). На хосте пилота узлы запускает лаунчер C/N как обычные процессы, а не unit systemd
(`pilot.sh:2-5`). Значит, роли N/B и S живут в разных артефактах и, как правило, на разных раскладках.

| Проверка | Источник сегодня | Роль | Если данных нет | Чего не хватает |
|---|---|---|---|---|
| Unit узла | `status.service`, `systemctl show` (`observe.rs:63-126`) | N | `{status:unavailable, reason}` | вердикта; `systemctl` без таймаута (`observe.rs:64-66`) |
| Identity цепи | `status.chain.identity` (`observe.rs:196-238`); `/ready` `chain`, `node_chain` (`ready.go:174-196`); `preflight` 3 | N, S | `chain.state=unavailable` | вердикта |
| Синхронизация | `chain.state` synced/syncing по флагу узла `is_synced` (`observe.rs:197-201`) | N | `unavailable` | вердикта (порог времени в `syncing` не вводится, 10.4) |
| Пиры | `chain.peers` (`observe.rs:214-221`) | N | `unavailable` | минимума |
| Порты узла | в status нет; занятость проверяют install (`install.rs:786`) и `bridge setup` (`bridge.rs:415`) | N | — | `listening_ports()` при ошибке чтения отдаёт пустой список (`install.rs:760-773`, `unwrap_or_default` на `:763`); исправляется в нём самом (2.4) |
| Stratum Bridge | `bridge.stratum.listening` (`bridge.rs:539-543`) на том же `listening_ports()` | B | `null` | владельца сокета |
| Часы | нет нигде; `chain.dag.past_median_time_ms` отдаётся, но ни с чем не сравнивается (`observe.rs:210`) | N, S | — | **нет источника** |
| Место (appdir) | `status.disk`, `statvfs` (`observe.rs:130-154`) | N | `unavailable` | вердикта; порог работы узла задан решением 10.5 (2 GiB у install — предусловие установки, `install.rs:39, 790`) |
| Место (`QASPA_HOME`, `backups`, `logs`) | нет | S | — | **нет источника** |
| Версия узла/Bridge против записанной | `install.running.matches_record` (`install.rs:750-758`), `bridge.binary.state` (`bridge.rs:326-364`) | N, B | `unavailable` без root (`install.rs:735`) | — |
| Версия сервисов против установленной | нет; есть `$B/release-manifest.json`, `source.txt` (сверка при проверке бандла, `services/release-bundle/release.py:347`) и `/proc/<pid>/exe` | S | — | **нет проверки** |
| Версия против «ожидаемой» | нет; `/health` отдаёт зашитое `1.0.0` (`services/api/cmd/api/main.go:210`) | все | — | **нет источника «ожидаемой»**; не проверяется (10.8) |
| Отставание индексера | `/ready.freshness` с `READY_MAX_DAA_LAG`=600 (`ready.go:198-209`, `services/api/internal/platform/config/config.go:96`); блоки cursor→sink в `pilot.sh status`, только для информации (`pilot.sh:294-300`) | S | `freshness: unknown` | числа в `/ready` нет |
| Узлы пилота | `pilot.sh status`: недоступный узел даёт DEGRADED (`pilot.sh:271-279`) | S (пилот) | DEGRADED | identity и синхронизации |
| `/ready` API | `pilot.sh status` (`:280-293`) | S | нет ответа = DEGRADED | — |
| Процессы сервисов | `service_state` (`ops.sh:176-191`) | S | `unverified` | — |
| Процессы из бандла | `bundle_processes` (`ops.sh:262-277`), в `status` только предупреждение (`pilot.sh:251-254`) | S | — | — |
| Socket.IO, Explorer | `pilot.sh status` (`:301-310`) | S | DEGRADED | — |
| Bridge | `status.bridge` (`bridge.rs:517-554`) | B | `stats` unavailable при остановленном unit | вердикта |
| Майнеры через Bridge | DTO `/api/stats` как есть (`bridge.rs:487-514`); `activeWorkers` включает внутренний CPU-майнер (`bridge/src/prom.rs:1442`) | B | — | правил |
| Программные майнеры | только `testnet/pilot/pilot.py status --json` (C/N, `pilot.py:489-498, 513`) | пилот | — | правил |
| Перезапуски | `service.restarts` = `NRestarts` (`observe.rs:122`) | N | — | правила |

## 2. Архитектура

### 2.1 Две реализации, один контракт

- **N и B:** подкоманда `qaspa-operator doctor` в Rust-хелпере (node-bin).
- **S:** `doctor` в бандле сервисов: `services/release-bundle/doctor.py` и вход `pilot.sh doctor`. `RUNBOOK.md` получает
  одноимённый шаг для одноузловой раскладки. Работает от имени владельца `QASPA_HOME`, без `operator.json`.
- **Общий контракт** `qaspa.doctor.v1`: JSON Schema `docs/product/contracts/doctor.v1.schema.json` и общие фикстуры
  `docs/product/contracts/doctor.v1/`. Обе реализации проверяют свой вывод против схемы в тестах.
- **Владелец контракта — Artem (`artemrootman`), единственный writer** схемы и фикстур. Он же исполнитель операторской
  задачи (`operator/helper`, автор этого плана) и владелец S (`services/release-bundle`), то есть пишет обе реализации.
  Каталог `docs/product/contracts/` новый, путь зафиксирован здесь и реализацией не уточняется. Остальные участники
  предлагают изменения схемы владельцу, а не правят файлы параллельно (`OPERATOR_ONBOARDING_GOAL.md:62`). Новая
  несовместимая форма = `doctor.v2`, а не правка v1.

**Почему не одна команда.** Сервисную часть нельзя запускать из хелпера:
- сервисы не роль хелпера (`main.rs:172-177`), а их хост не имеет `operator.json`;
- узлы пилота работают не под systemd;
- Cockpit вызывает хелпер с `superuser:"try"` (`qaspa.js:66, 523`), а тогда root исполнял бы `pilot.sh`, `ops.sh`,
  `pilot.env` и `services.env` из каталога другого пользователя. Это локальное повышение привилегий.

Две команды с одной схемой дают каждой раскладке свой путь к `ok` (2.6) и не связывают выпуски node-bin и бандла сервисов.

**Почему не расширять `status.v1`.** Cockpit опрашивает его каждые 5 с (`qaspa.js:6`) и строго проверяет форму.
Вердикт нужен по запросу, а не в каждом опросе. Форма `status.v1` не меняется; меняется только то, что его сборщик
теперь ограничен по времени (2.4).

**Почему не `result.v1`.** Это конверт операции с её кодами выхода (`main.rs:531-539`). Диагностика операцией не является.

### 2.2 Форма результата

```json
{ "schema": "qaspa.doctor.v1", "tool": "qaspa-operator 0.x | services-bundle <commit>",
  "observed_at": "...", "deadline_ms": 15000, "elapsed_ms": 0,
  "verdict": "ok | warn | fail | incomplete",
  "checks": [ { "id": "node.identity",
                "status": "ok | info | warn | fail | unavailable | not_applicable",
                "cause": "null | permission | deadline | error",
                "reason": "коротко, что увидели", "next_action": "что сделать, или null при ok/info/not_applicable",
                "doc": "operator/RUNBOOK.md §6" } ],
  "observation": { "...": "отчёт общего сборщика: у хелпера — тот же, что у status (2.4); у бандла — JSON-отчёт сервисов (2.7)" } }
```

- `observation` — ровно тот отчёт, который печатает `status` (хелпер) или `pilot.sh status` (бандл), а не отдельный
  сбор. Перед выводом он проходит редакцию (раздел 5).
- `cause` заполняется только у `unavailable`. У `not_applicable` вместо `cause` обязательный `reason`.
- `doc` указывает на раздел документа, который установлен на хосте вместе с артефактом
  (`/usr/local/share/qaspa/RUNBOOK.md`, `$B/services/release-bundle/RUNBOOK.md`), а не на путь в репозитории.

### 2.3 Вердикт и коды выхода

- `fail`, если есть хотя бы один `fail`;
- иначе `incomplete`, если есть `unavailable` (любой `cause`);
- иначе `warn`, если есть `warn`;
- иначе `ok`. `info` и `not_applicable` на вердикт не влияют.

`unavailable` никогда не превращается в `ok` и не смешивается с `warn` (приёмка §5 п.3).

**Когда разрешён `not_applicable`.** Только по положительному факту, что проверка к этой раскладке не относится, и
никогда из-за отсутствия данных:
- `bridge.*` — Bridge не установлен (`ownership` = `not_set_up`, `bridge.rs:519-523`);
- `host.clock` — хост определён как контейнер (часами владеет хост): `systemd-detect-virt --container` сообщает
  контейнер, а если `systemd-detect-virt` в образе нет — есть маркер `/.dockerenv` или `/run/.containerenv`. Так же
  проверка ведёт себя в контейнерных CI-заданиях. Нет ни признака контейнера, ни `timedatectl` — это `unavailable`;
- `services.db_disk` — всегда: место под БД `doctor` не видит по построению (10.15);
- `services.miners` — на хосте нет `testnet/pilot/pilot.py` (одноузловая раскладка);
- `node.sync` — при `identity_mismatch`.

0 внешних воркеров Bridge — это `info`, а не `not_applicable` (10.7): Bridge установлен, и сам факт «воркеров нет»
показывается оператору.

Каждое правило `not_applicable` перечислено в каталоге с фактом-основанием. Тест свойства (раздел 6) проверяет, что
пропажа данных никогда не даёт `not_applicable`.

| Код | Значение |
|---|---|
| 0 | ok |
| 1 | внутренняя ошибка самого `doctor` (паника, исключение вне проверки) |
| 2 | неверный конфиг или аргументы (как остальные команды хелпера и как clap) |
| 10 | warn |
| 11 | fail |
| 12 | incomplete |

Коды 3-6 у хелпера заняты операциями (`main.rs:531-539`) и для `doctor` не используются.

**Права.** Без root у хелпера проверки, которым нужен root, получают `unavailable` с `cause: permission`: `node.binary`,
`bridge.binary`, владелец сокетов в `node.other_ports` и `bridge.stratum`. Вердикт тогда `incomplete` (12). `sudo` не
требуется: `sudo qaspa-operator doctor` — документированный путь к полному ответу (10.12).

### 2.4 Сборщик хелпера и дедлайн

**Один сборщик для `status` и `doctor`.** Сейчас `status()` (`main.rs:1189-1220`) собирает отчёт через
`observe::service_view`, `install::status_view`, `install::running_view`, `observe::chain_view`, `observe::disk_view`,
`view_store` и `bridge::status_view`, и ни один вызов не ограничен по времени (`systemctl` — `observe.rs:64-66`).
План:
- `observe::collect(config, deadline) -> Observation`, где каждый источник — `Result<Value, SourceError>`, а
  `SourceError { cause: Deadline | Permission | Error, reason }`. Источники идут параллельно (отдельные потоки для
  дочерних процессов и чтения файлов, `tokio::time::timeout` для RPC).
- `status()` вызывает `collect` с дедлайном по умолчанию и сводит `Err` к существующей форме `observe::unavailable`.
  Байтовая форма `status.v1` не меняется; изменение поведения одно — зависший `systemctl` теперь даёт `unavailable`
  вместо зависания опроса Cockpit. Тест: снимки `status.v1` по фикстурам до и после совпадают.
- `doctor` вызывает тот же `collect` и судит по `Result`, а не по сведённой форме, поэтому `cause` не теряется.
- Дочерние процессы (`systemctl`, `timedatectl`, `systemd-detect-virt`) запускаются в своей группе процессов. По
  таймауту убивается вся группа (`kill(-pgid)`).
- По истечении общего дедлайна результат печатается, и процесс завершается сразу (`std::process::exit`), не дожидаясь
  застрявших потоков (например, в D-state чтении).

**`unit_properties` с таймаутом и `.ok()` у вызывающих.** `observe::unit_properties` получает дедлайн и общий
`SourceError`. Её вызывают ещё `install::inspect_host` (`install.rs:183`), `bridge::ownership` (`bridge.rs:274`),
`install` (`install.rs:277`) и `worker_unit_alive` (`main.rs:474-477`). Первые два делают `.ok()` и тем самым превращают любую
ошибку `systemctl` в «unit не загружен». Это существующий дефект: проверка чужого unit открывается при ошибке, а с
таймаутом — и при зависании. Его исправляет отдельный issue (черновик в приложении А) **до** D0: оба места должны
отказывать, а не считать unit отсутствующим. Копию функции для `doctor` план не заводит.

**`listening_ports` исправляется сам.** Возвращает `Result<Vec<u16>, io::Error>` вместо пустого списка
(`install.rs:760-773`). Вызывающие: проверка портов install (`install.rs:786`) и `bridge setup` (`bridge.rs:415`)
отказывают с причиной «таблица портов не читается»; `bridge.stratum` в status даёт `null`, как сейчас без
`listen` (`bridge.rs:540-543`). Входит в тот же PR, что и issue из приложения А. Это единственный читатель портов:
`doctor` (`node.other_ports`, `bridge.stratum`) пользуется им же, второго читателя не будет.

### 2.5 Конфигурация

- `operator.json` **не меняется**. `Config` читается с `deny_unknown_fields` (`main.rs:305`), а `ExecCondition` узла
  запускает `activation-check` хелпера из node-bin (`operator/systemd/qaspa-node.service:21`). Новое поле сделало бы
  конфиг нечитаемым для хелпера предыдущего релиза, и узел не стартовал бы при откате.
- Тест совместимости: набор полей `Config` (снимок списка полей serde) и образец `operator/config/operator.json` не
  изменились, а образец читается текущим `Config`. Тегов прошлых node-bin нет (артефакты идентифицируются коммитом),
  поэтому сборка «хелпера предыдущего релиза» не нужна: неизменность `Config` даёт ту же гарантию.
- Сервисному `doctor` всё нужное даёт общий отчёт (2.7): топология из `ops.sh:8-15` и, для пилота, `pilot.env`.

### 2.6 Как каждая раскладка получает `ok`

| Раскладка | Команда | Роли | Без root |
|---|---|---|---|
| Оператор: узел под systemd | `qaspa-operator doctor` | N | `incomplete` (12), пока бинарник и владельцы сокетов не проверены; `sudo` даёт полный ответ |
| Оператор: узел + Bridge | `qaspa-operator doctor` | N, B | так же |
| Пилот сервисов | `pilot.sh doctor` | S + узлы пилота (только RPC: identity и синхронизация) | полный ответ: root не нужен |
| Одноузловой RUNBOOK | шаг `doctor` в `RUNBOOK.md` | S + узел на `NODE_RPC` (только RPC) | полный ответ |

Unit-проверки systemd (`node.unit`, `node.restarts`) делаются только хелпером и только в раскладке оператора. Сервисный
`doctor` узлы пилота по unit не судит. `services.db_disk` в обеих сервисных раскладках — `not_applicable`, поэтому
`ok` достижим.

### 2.7 Отчёт сервисов: один наблюдатель

Сервисный `doctor` не пишет второй наблюдатель. Сейчас состояние сервисов собирает `cmd_status`: процессы через
`service_state` (`ops.sh:176-191`), посторонние процессы через `bundle_processes` (`ops.sh:262-277`), остальное —
heredoc на Python (`pilot.sh:256-311`). План:
- **`services/release-bundle/services_report.py`** — heredoc переезжает сюда и печатает JSON-отчёт: узлы
  (`dag_at`), `/ready` с `coverage`, cursor против sink, Socket.IO, Explorer. Тела ответов в отчёт не попадают, только
  коды и разобранные поля.
- **`ops.sh services_report`** — функция, которая собирает процессы через существующие `service_state` и
  `bundle_processes` и передаёт их в `services_report.py` вместе с адресами узлов. `ops.sh` при `source` ничего не пишет
  (только присваивания и определения функций, `ops.sh:3-21`), поэтому её можно подключать от имени владельца.
  Список узлов: пилот — из `pilot.env`, одноузловая раскладка — `NODE_RPC`.
- **`pilot.sh status`** печатает тот же текст, что сейчас, из JSON-отчёта, и сохраняет последнюю строку
  `STATUS=OK|DEGRADED` и коды 0/1. Тест: на одних и тех же фикстурах текст `status` до и после переноса совпадает.
- **`doctor.py`** получает отчёт через `ops.sh services_report` и выносит вердикт. Своих опросов узлов, API и процессов
  у него нет; дополнительно он читает только `statvfs` каталогов и `timedatectl`.
- **`mkdir` уходит из пролога.** `mkdir -p "$RUN" "$LOGS" "$BACKUPS"` (`pilot.sh:34`) переносится в `cmd_configure`
  (пишет копию `services.env` в `$BACKUPS`, `:117`), `cmd_start` (pid-файлы и журналы) и `cmd_reset` (дамп в
  `$BACKUPS`, `:370`). `status`, `logs`, `stop` и `doctor` ничего не создают; `status` при отсутствии `$RUN` не
  падает (сейчас `cd "$RUN"` в `:241`).
- Программные майнеры пилота берутся из `testnet/pilot/pilot.py status --json` (C/N), если он есть на хосте; второго
  опроса `/stats` нет (10.7).

## 3. Каталог проверок

Пороги взяты из существующих констант или из принятых решений (раздел 10, ссылки вида «10.N»). Каждая проверка объявляет поля
наблюдения, от которых зависит, — это нужно тесту из раздела 6.

### 3.1 Узел (хелпер)

| id | ok | info / warn | fail | unavailable | not_applicable | Порог и откуда |
|---|---|---|---|---|---|---|
| `node.unit` | `running` | warn: `starting`, `stopping` | `stopped`, `fault`, `not_installed`, `unknown` | systemctl недоступен или не уложился в бюджет | — | `observe.rs:75-88` |
| `node.restarts` | `NRestarts = 0` | info: `NRestarts > 0` «с момента запуска unit» | — | нет значения | — | `warn` не вводится: счётчик не сбрасывается до ручного рестарта unit, warn висел бы как шум (10.3) |
| `node.identity` | `match` | warn: `unavailable` в окне старта (unit `starting` или `active_since` моложе 120 с) | `identity_mismatch`; `unavailable` вне окна старта | RPC не ответил, unit подтверждён как `stopped` (причину даёт `node.unit`) | — | окно 120 с (10.4); профиль из конфига, `observe.rs:48-56` |
| `node.sync` | `synced` | warn: `syncing` | — | `unavailable` | при `identity_mismatch` | порога времени в `syncing` нет (10.4) |
| `node.peers` | `connected ≥ 1` | warn: `< 1` | — | `unavailable` | — | 1, уточнить после Testnet (10.14) |
| `node.rpc_port` | 16610 подтверждён успешным RPC с совпавшей identity | — | — | RPC не ответил | — | `NODE_PORTS`, `install.rs:38` |
| `node.other_ports` | под root: 16611 и 17610 в LISTEN у сокетов процесса узла (inode → `/proc/<MainPID>/fd`) | — | порт не слушается при `running` | таблица не читается; без root — `cause: permission` | — | `listening_ports()` после исправления (2.4) |
| `node.disk` | ≥ 4 GiB | warn: < 4 GiB | < 2 GiB | `statvfs` не удался | — | fail 2 GiB, warn = 2 × fail = 4 GiB (10.5). Значение fail совпадает с `MIN_DATA_BYTES` (`install.rs:39`), но это решение о работе узла, а не ссылка на предусловие install |
| `node.binary` | `matches_record` | — | бинарник не совпадает с записью | `cause: permission` без root | — | `install.rs:750-758` |
| `node.install` | `stage = final`, обновления нет | warn: `install.update` идёт | `update.stage` = `restoring` или `failed`; `install.stage ≠ final` | запись не читается | — | `install.rs:144-155, 326`; `operator/README.md:227-236` |
| `node.operation` | последняя операция `final` | warn: `pending` | `uncertain` | запись не читается | — | `main.rs:351-379, 1192` |
| `host.clock` | `NTPSynchronized=yes` | warn: `no` | — | `timedatectl` недоступен вне контейнера | контейнер (`systemd-detect-virt --container`) | только `NTPSynchronized`, числа дрейфа нет; порог дрейфа появится, только когда C/N задаст его из параметров консенсуса (10.6) |

### 3.2 Bridge (хелпер)

| id | ok | info / warn | fail | unavailable | not_applicable | Порог и откуда |
|---|---|---|---|---|---|---|
| `bridge.ownership` | `owned` | — | `foreign` | ошибка чтения unit | `not_set_up`: вся роль B (`bridge.rs:519-523`) | — |
| `bridge.unit` | `running` | warn: `starting` | `fault`, `stopped` | — | — | `bridge.rs:517-554` |
| `bridge.binary` | `current` | warn: `restart_required`, `next_start_unverified` | `unverified` | `cause: permission` без root | — | `bridge.rs:326-364` |
| `bridge.stratum` | под root: слушает процесс Bridge | — | не слушает при synced узле | таблица не читается; без root — `cause: permission` | — | до синхронизации узла это не ошибка (`bridge.rs:550-551`) |
| `bridge.workers` | внешних воркеров ≥ 1 (`workers.len()`, без `internalCpu`, `bridge/src/prom.rs:1440-1442`) | info: 0 | — | `stats` недоступны | — | 10.7 |

### 3.3 Сервисы (бандл)

Все проверки, кроме `services.disk` и `host.clock`, судят по отчёту из 2.7.

| id | ok | info / warn | fail | unavailable | not_applicable | Порог и откуда |
|---|---|---|---|---|---|---|
| `services.processes` | все четыре `running` | — | `stopped`, `unverified` | pid-файлы не читаются | — | `service_state`, `ops.sh:176-191` |
| `services.bundle` | каждый процесс сервиса запущен из `$B`; `source.txt` бандла = коммит `release-manifest.json` (как в `release.py:347`) | — | процесс из другого каталога или с другим коммитом | `/proc` не читается | — | только «запущено установленное»; «ожидаемой» версии нет до решения по опубликованному манифесту (10.8) |
| `services.bundle_resident` | нет посторонних процессов из бандла | warn: есть | — | `$B` не разрешается | — | `bundle_processes`, `ops.sh:262-277` |
| `services.nodes` | каждый настроенный узел отвечает по RPC, identity совпадает с бандлом, `is_synced` | warn: `syncing` | недоступен; чужая identity | — | — | пилот: три узла из `pilot.env`; RUNBOOK: `NODE_RPC` |
| `services.ready` | `/ready` ready | — | `not_ready`: в причину идёт конкретный `checks.*` | нет ответа | — | `ready.go:141-276` |
| `services.chain` | `chain`, `node_chain` ok | — | `wrong_chain`; `unconfigured` с действием «настроить» | `unknown`, `unverified` | — | `ready.go:174-196` |
| `services.lag` | `freshness: ok` | — | `stale` (> `READY_MAX_DAA_LAG`); `node_behind_index` с действием «проверить узел» | `unknown` | — | 600 DAA по умолчанию |
| `services.schema` | `ok` | — | `outdated`, `newer_than_supported` | БД недоступна | — | `ready.go:154-161` |
| `services.socket` | handshake и `/ready` 200 | — | иначе | нет ответа | — | `pilot.sh:301-307` |
| `services.explorer` | `GET /` 200 | — | иначе | нет ответа | — | `pilot.sh:308-310` |
| `services.disk` | свободно ≥ 5 % тома и ≥ 1 GiB | warn: < 5 % тома или < 1 GiB | — (fail не вводится до данных) | `statvfs` не удался | — | `QASPA_HOME`, `backups`, `logs`; 10.5 |
| `services.db_disk` | — | — | — | — | всегда: место под БД `doctor` не видит, `services.env` не читает | место под БД — отдельной задачей в `/ready` (10.15) |
| `services.miners` | (пилот) каждый программный майнер `running` с `accepted_submissions` | info: майнер не запущен | — | `pilot.py status --json` не ответил | `pilot.py` на хосте нет | `testnet/pilot/pilot.py:489-498`; второго опроса `/stats` нет (10.7) |
| `host.clock` | как в 3.1 | | | | | |

**Инвариант с `pilot.sh status`.** Сервисный вердикт `doctor` не может быть лучше кода выхода `pilot.sh status`: при
`STATUS=DEGRADED` вердикт не `ok`. Оба судят по одному отчёту (2.7), тест проверяет это на одних и тех же фикстурах.

**Журналы.** `doctor` не печатает строки журнала (раздел 5). Для журнала `next_action` отсылает к
`qaspa-operator journal` или `pilot.sh logs`.

## 4. Тексты «следующего действия»

- **Одно место на артефакт.** У хелпера — `operator/helper/src/doctor/catalog.rs`, у бандла —
  `services/release-bundle/doctor_catalog.json`. Для каждого `id` и статуса там хранятся шаблон `reason`, текст
  `next_action`, раздел документа и, для `not_applicable`, факт-основание. Проверки двух артефактов не пересекаются
  (кроме `host.clock`), поэтому один и тот же совет не хранится дважды. Тексты `host.clock` берутся из общих фикстур
  контракта и сверяются тестом.
- **Cockpit** (D3) показывает `next_action` из JSON и своих текстов для проверок `doctor` не заводит.
- **Существующие тексты страницы** (`recoveryText`, `runningBinaryText`, `qaspa.js:366-467`) этот план не переносит:
  перенос — отдельная задача после D3 (10.9). Тексты `doctor` по тем же ситуациям (`node.install`, `bridge.binary`)
  ссылаются на тот же раздел RUNBOOK, а не пересказывают его.
- **Язык** — английский, как у остальных сообщений хелпера и страницы.
- **Тест** проверяет, что у каждого `warn`, `fail` и `unavailable` каждого `id` есть непустой `next_action` и раздел,
  существующий в установленном документе.

## 5. Модель безопасности

- **Права.** Хелперу root не нужен, под root он только видит больше (2.3). `doctor.py` работает от имени владельца
  `QASPA_HOME` и отказывается работать под root: `geteuid() == 0` → отказ с причиной (код 2). Так root никогда не
  исполняет файлы другого пользователя.
- **Только чтение.** Ни одна из реализаций ничего не создаёт и не меняет. Хелпер открывает `<state_dir>/lock` так же,
  как `status`, с разделяемой блокировкой `flock(LOCK_SH)` и без создания файла (`main.rs:465-473`). Сервисный путь
  (`ops.sh services_report`, `pilot.sh status`, `pilot.sh doctor`) после переноса `mkdir` (2.7) ничего не пишет. Тест:
  снимок дерева `QASPA_HOME` и `state_dir` (пути, размеры, mtime) до и после `doctor` и `pilot.sh status` совпадает,
  в том числе для хелпера под root.
- **Что не читается никогда:** кошелёк, содержимое журналов. `doctor.py` сам `services.env` не читает. Отчёт сервисов
  наследует от `cmd_status` `load_services_env` (`pilot.sh:255`, окружение для `indexer_py`); значения оттуда в отчёт
  не попадают. Нужен ли `load_services_env` отчёту вообще, проверяется при переносе; если нет — вызов убирается.
- **Редакция.** Одна функция на артефакт. В бандле расширяется существующий `preflight.redact` (`preflight.py:45-51`):
  сейчас он заменяет пароль в userinfo и `?password=`/`&password=`; добавляются весь `userinfo` (имя пользователя
  тоже), `sslpassword=` и `passfile=`. `doctor.py`, `services_report.py` и `preflight.py` пользуются ею; второй
  функции нет. В хелпере — одна функция в `doctor`, с тем же набором правил и общими тест-векторами из фикстур
  контракта. stderr дочерних процессов в вывод не пересылается. Тела HTTP-ответов, которые `pilot.sh status` сейчас
  печатает кусками (`body[:120]`, `body[:160]`, `pilot.sh:287, 307`), в отчёт не входят: остаются код и разобранные
  поля. Трейсбеки Python в вывод не попадают. Адреса выплат Bridge в `observation` остаются, как и в `status`
  (`operator/README.md:279`): они публичны и уже показываются страницей.
- **Дедлайн в Python.** `concurrent.futures.ThreadPoolExecutor` при выходе ждёт свои потоки, поэтому по общему дедлайну
  `doctor.py` печатает результат, сбрасывает stdout и завершается через `os._exit(code)`. Дочерние процессы
  (`ops.sh services_report`, `timedatectl`) запускаются с `start_new_session=True` и убиваются группой.
- **Тест на секреты.** В `DATABASE_URL` кладётся неверный пароль-маркер и имя пользователя-маркер, источники
  заставляются падать (недоступная БД, исключение в RPC, ответ API с маркером в теле). Маркеров нет ни в JSON, ни в
  текстовом выводе, ни в stderr `doctor` и `pilot.sh status`.

## 6. Тест-план

**Модульные тесты судей** (хелпер — `cargo nextest` в `ci.yaml` на каждом PR; бандл — `services-python.yml`):
- таблица фикстур: для каждого `id` случаи всех его статусов из каталога;
- **свойство «неизвестное не `ok`»:** для каждой фикстуры `ok` каждое объявленное поле-зависимость по очереди заменяется
  на отсутствующее, `null` или `unavailable`. Ни одна проверка не должна остаться `ok` и не должна стать
  `not_applicable` или `info`; вердикт не должен стать `ok`. Для бандла в перебор входят поля отчёта сервисов;
- `not_applicable` выдаётся только при факте-основании из каталога (тест на каждое правило из 2.3);
- проверка, у которой список зависимостей пуст, валит тест полноты каталога;
- вердикт и коды выхода для смесей статусов, включая код 1 при исключении вне проверки;
- вывод обеих реализаций валиден по `doctor.v1.schema.json`;
- полнота каталога и разделов документов (раздел 4).

**Сборщик и существующие команды:**
- снимки `status.v1` по фикстурам до и после перехода на `observe::collect` совпадают;
- текст `pilot.sh status` по фикстурам до и после переноса heredoc совпадает, включая `STATUS=` и коды;
- `listening_ports` при нечитаемой таблице: install и `bridge setup` отказывают с причиной, `status` даёт `null`;
- `Config`: снимок списка полей и чтение образца `operator/config/operator.json` (2.5).

**Дедлайн:** заглушки `systemctl`, `timedatectl` и HTTP, которые спят; gRPC-сервер, который принимает TCP и молчит;
Bridge, отдающий ответ по байту; дочерний процесс с потомком. Общее время ≤ дедлайна + 1 с, потомков не осталось,
`doctor.py` завершается, даже если поток застрял.

**Сценарии поломок из задания.** Для каждого: фикстура, ожидаемые `id`, статус и ключ `next_action` из каталога. Текст
сверяется по ключу, чтобы правка формулировки не требовала правки теста.

| Сценарий | Ожидаемо (`id`: статус → ключ действия) | Где |
|---|---|---|
| Узел не синхронизирован | `node.sync`: warn → `wait_for_sync`; `services.nodes`: warn → `wait_for_sync` | модульный (фикстура); fit |
| Чужая цепь | `node.identity`: fail → `wrong_chain_check_profile`; `services.nodes`: fail → то же | fit: `contract_checks.sh` уже поднимает simnet-узел (`operator/fit/contract_checks.sh:186-208`); модульный для бандла |
| Диск почти полон | `node.disk`: fail → `free_disk_appdir`; `services.disk`: warn → `free_disk_services` | модульный; fit через небольшой loop-раздел под appdir |
| Индексер отстаёт | `services.lag`: fail → `indexer_behind` | `services/release-bundle/pilot_rehearse.sh`: `READY_MAX_DAA_LAG` в фикстуре понижен (переменная окружения API), индексер остановлен, намайнено больше порога |
| `kill -9` узла (systemd) | до рестарта: `node.unit` warn/fail → `wait_restart`; после рестарта: `node.restarts` info | fit с детерминированными точками: `kill -9`, проверка до истечения `RestartSec=5` (`qaspa-node.service:27-28`), затем после `active` |
| `kill -9` узла пилота | `services.nodes`: fail → `pilot_node_down` | `services/release-bundle/pilot_rehearse.sh`: проверка между `kill-all` и рестартом, для этого в скрипте добавляется точка остановки (`pilot_rehearse.sh:208-215`) |
| Остановленный Bridge | `bridge.unit`: fail → `start_bridge` | fit `bridge_checks.sh` |
| Нет root у хелпера | `node.binary`: unavailable (permission), вердикт `incomplete`, код 12 | модульный; fit без sudo |
| Контейнер без `timedatectl` | `host.clock`: not_applicable, вердикт не `incomplete` | модульный (и `systemd-detect-virt`, и маркер файла) |
| Хост без `timedatectl` и без признака контейнера | `host.clock`: unavailable (error), вердикт `incomplete` | модульный |
| 0 внешних воркеров Bridge | `bridge.workers`: info, вердикт не меняется | модульный |
| Секреты | маркеров нет | модульный + `pilot_rehearse.sh` |

**CI:**
- `operator-fit.yml` сейчас запускается только вручную и при push в `feat/operator-onboarding` (`operator-fit.yml:8-24`)
  и PR не защищает. Решено: запускать и на PR с фильтром `paths: operator/**` (10.10); правка workflow входит в D0.
- `services/release-bundle/pilot_rehearse.sh` не проверяет `STATUS=OK` (`pilot_rehearse.sh:62-69`). Добавляются вызовы `pilot.sh doctor` в
  точках с известным состоянием: после старта — `ok`; узел убит — `fail`; после рестарта — `ok`.
- **Только на нативном x86_64:** fit (systemd, Cockpit, реальная VM) и бандл сервисов. Модульные тесты судей от
  платформы не зависят. Arm64-прогоны квалификацией не считаются (`OPERATOR_ONBOARDING_GOAL.md:168`).

**Ручная приёмка (задание §5 п.6):**
- Человек, который не писал код, на чистой Ubuntu 24.04 x86_64 VM ставит узел по `operator/RUNBOOK.md`.
- Он запускает `qaspa-operator doctor` без sudo и с sudo, затем воспроизводит сценарии «остановленный узел», «диск почти
  полон» и «остановленный Bridge».
- Отдельно на хосте сервисов запускает `pilot.sh doctor` или шаг `doctor` из RUNBOOK.
- PASS: по каждому сценарию человек называет причину и действие только по выводу, не открывая исходники.
- Evidence записывается в `operator/fit/DOCTOR_ACCEPTANCE.md`. До назначения исполнителя — NOT RUN.

## 7. Этапы и PR

| Этап | Содержание | Строк (оценка) |
|---|---|---|
| D0a | Исправление из приложения А: `.ok()` в `install.rs:183` и `bridge.rs:274` отказывают при ошибке `systemctl`; `listening_ports` → `Result`, вызывающие отказывают. Отдельный PR по своему issue. | 100-180 |
| D0 | Контракт `doctor.v1` (схема, фикстуры, владелец). Хелпер: `observe::collect` с дедлайном для `status` и `doctor`, снимки `status.v1`; `doctor` для роли N: судья, каталог, коды выхода, текст на TTY и JSON для не-TTY или по `--json`, убийство групп процессов, `not_applicable` по фактам; тест `Config`; `operator-fit.yml` на PR по `paths: operator/**`. | 750-1000 |
| D1 | Роль B: `bridge.*`, сценарии в fit. | 200-300 |
| D2 | Бандл: `services_report.py` и `ops.sh services_report`, `pilot.sh status` поверх отчёта с тестом неизменности текста, перенос `mkdir`, расширение `preflight.redact`, `doctor.py` и каталог, `pilot.sh doctor`, шаг RUNBOOK, инвариант, проверки в `pilot_rehearse.sh`. | 650-800 |
| D3 | Cockpit: кнопка «Diagnose», вывод проверок узла и `next_action` из JSON. RUNBOOK, README, PILOT.md, STATUS.md. | 200-300 |

**Итого по `doctor` (D0-D3): ~1800-2400 строк**, сложность 6/10. Это совпадает с оценкой ревью для плана с правками 1 и
3 и выше предварительной оценки задания (1000-2000). Почему именно так:
- правки 1 и 3 убирают вторые реализации: у хелпера нет отдельных «ограниченных по времени» вариантов источников (один
  `observe::collect`), у бандла нет Python-копии `service_state`, `bundle_processes` и heredoc (один `services_report`).
  Без них план вырастал бы до 2500-3500 строк;
- взамен добавляются перевод `status()` на общий сборщик со снимками `status.v1` (D0) и перенос heredoc с тестом
  неизменности текста `pilot.sh status` (D2). Перенос в основном переставляет существующие строки, поэтому в D2 он
  стоит меньше нового наблюдателя;
- сюда не входит D0a (100-180 строк): это исправление существующих дефектов по своему issue (приложение А), которое
  ревью просит оформить отдельно. Оно идёт до D0 и принимается само по себе. С D0a общий объём 1900-2580.

Каждый этап принимается отдельно. D0a и D0 полезны и без остальных.

## 8. Совместимость и документация

- Форма `status.v1`, его поля и код выхода 0 не меняются; сборщик получает дедлайн (2.4), что проверяется снимками.
- `install` и `bridge setup` после D0a отказывают там, где раньше ошибочно считали unit или порты свободными. Это
  исправление, а не регрессия; отмечается в `operator/README.md`.
- `operator.json` не меняется (2.5).
- `pilot.sh status`: текст, последняя строка `STATUS=OK|DEGRADED` и коды выхода 0/1/2 сохраняются (`PILOT.md:75-76`).
  Меняется только то, что он больше не создаёт каталоги.
- Документы: `operator/README.md` (таблица команд, коды выхода `doctor`), `operator/RUNBOOK.md` §6 (таблица диагностики
  начинается с `doctor`), `services/release-bundle/RUNBOOK.md` (шаг `doctor`), `PILOT.md` (`pilot.sh doctor`),
  `docs/product/STATUS.md` (сейчас не упоминает ни хелпер, ни диагностику). Evidence: отчёт fit с вердиктами по сценариям
  и `DOCTOR_ACCEPTANCE.md`.

## 9. Риски

- **Ложное `ok`.** Закрывается чистыми судьями, тестом свойства (включая «пропажа данных не даёт `not_applicable`») и
  инвариантом с `pilot.sh status` на одном отчёте.
- **Расхождение двух реализаций.** Общая схема с одним владельцем, общие фикстуры и непересекающиеся каталоги.
- **Расхождение `doctor` и `status`.** Один сборщик в хелпере и один отчёт в бандле.
- **Повышение привилегий и запись.** Сервисный `doctor` отказывается работать под root; `mkdir` убран из пролога; тест
  снимка дерева.
- **Изменение поведения install и `bridge setup`** (D0a): отказ при ошибке `systemctl` или таблицы портов. Отдельный PR,
  отдельное ревью.
- **Рост в мониторинг.** Нет демона, истории, алертов и записи состояния.
- **Пороги, придуманные исполнителем.** Не вводятся: все пороги взяты из констант или из принятых решений (раздел 10);
  где данных нет (время в `syncing`, дрейф часов, fail для `services.disk`), порога нет.

## 10. Решения

Все 15 вопросов закрыты. Источник: ответы в ревью редакции 2 и уточнение к ним в #123. Вопросы, которые ревью помечало
«В», владелец поручил решить ревьюеру; эти решения приняты и здесь больше не считаются открытыми. Отдельно остаются
только пороги, для которых нет данных (они не вводятся, см. п. 4 и 6).

1. Разделение на две реализации — подтверждено, с общим отчётом сервисов (2.7).
2. Коды 0 / 10 / 11 / 12 и 2 — подтверждены; 1 — внутренняя ошибка `doctor`.
3. `NRestarts > 0` — максимум `info`, `warn` не вводится: счётчик сбрасывается только рестартом unit. В ответах ревью
   этот пункт записан как «после 4.5 лучше `info`», в уточнении — «порог 4.5 (старые версии и т.п.): `info`». Раздела
   или проверки с номером 4.5 нет ни в задании, ни в редакциях 1-3 плана, поэтому план применяет решение к вопросу 3
   (единственному, где стоял выбор `warn`/`info`). Других проверок «старая версия → warn» в каталоге нет: версия
   сравнивается только с установленной (п. 8), а расхождение с ней — `fail` или, у Bridge до рестарта, `warn`
   `restart_required` с действием «перезапустить».
4. Окно старта 120 с. Порог времени в `syncing` не вводится, пока нет данных.
5. appdir: fail 2 GiB, warn = 2 × fail = 4 GiB. `QASPA_HOME`, `backups`, `logs`: warn при остатке < 5 % тома или
   < 1 GiB, fail не вводится.
6. Часы: проверяется только `NTPSynchronized`. Числа дрейфа нет; порог появится, только когда C/N задаст его из
   параметров консенсуса.
7. 0 внешних воркеров Bridge — `info`. Программные майнеры — через существующий `pilot.py status --json`
   (`pilot.py:489-498`), второго опроса `/stats` нет.
8. Только «запущено установленное». «Ожидаемая» версия не добавляется до решения по опубликованному манифесту.
9. Перенос текстов Cockpit — отдельной задачей после D3.
10. `operator-fit.yml` запускается и на PR с фильтром `paths: operator/**` (D0).
11. Одноузловая раскладка — закрыт, поддерживается (2.6).
12. Без root — `incomplete`, `sudo` не требуется.
13. Общий дедлайн 15 с, внутренние HTTP-таймауты 10 с (как `pilot.sh:264`).
14. Минимум пиров 1, уточнить после Testnet.
15. `services.db_disk` — `not_applicable`, `services.env` не читается; место под БД — отдельной задачей в `/ready`.

## 11. История ревью

**Редакция 1 → 2.** Независимый ревьюер, вердикт «needs rework»: 3 critical, 8 major, 9 minor.

| # | Замечание | Что изменено |
|---|---|---|
| 1 | critical: раздел `services` в `operator.json` ломает старт узла хелпером старого релиза | `operator.json` не меняется, добавлен тест совместимости (2.5) |
| 2 | critical: root исполняет файлы пользователя сервисов, `pilot.sh` пишет при `status` | сервисный `doctor` в бандле, отказывает под root; тест снимка дерева (2.1, 5) |
| 3 | critical: роли не соответствуют раскладкам | две реализации, таблица раскладок (2.6), одноузловой RUNBOOK поддерживается |
| 4 | major: вердикт лучше `pilot.sh status` | `services.nodes` и инвариант с тестом (3.3) |
| 5 | major: контракт между артефактами без версии | общая схема `doctor.v1` и фикстуры (2.1) |
| 6 | major: дедлайн не реализуем | параллельные источники, бюджеты, убийство групп, выход без ожидания потоков (2.4) |
| 7 | major: таймаут в общей `unit_properties` меняет `install` и `bridge` | в редакции 2 — отдельные функции; в редакции 3 заменено (см. ниже, п. 1) |
| 8 | major: без root всегда `warn` | вердикт `incomplete` и код 12, `cause: permission` (2.3) |
| 9 | major: порты без владельца и пустой список при ошибке | в редакции 2 — новый читатель; в редакции 3 исправляется `listening_ports` (см. ниже, п. 5) |
| 10 | major: сценарии без `next_action`, неверное ожидание для `kill -9` | ключи действий в таблице; точки до и после рестарта (6) |
| 11 | major: версия сервисов не проверяется | `services.bundle` (3.3) |
| 12-20 | minor: непокрытые состояния, асимметрия `unavailable`, придуманные пороги, `activeWorkers` с CPU-майнером, место под БД, ссылки, тест секретов, вывод, дорогая фикстура, ручная приёмка | строки каталога 3.1-3.3, правило identity, вопросы 10.12-10.15, `workers.len()`, `services.db_disk`, полные пути и `flock(LOCK_SH)`, тест секретов, TTY/`--json`, пониженный `READY_MAX_DAA_LAG`, конкретная ручная приёмка |

**Редакция 2 → 3.** Ревью владельца (777genius, #123), вердикт «можно вливать после правок». Каждая ссылка ревью
сверена с master `05f09c97`.

| # | Замечание | Сверка с кодом | Что изменено |
|---|---|---|---|
| 1 | P1: один сборщик с дедлайном вместо двух; `.ok()` в install/bridge — отдельный issue | подтверждено: `status()` `main.rs:1189-1220`, `systemctl` без таймаута `observe.rs:64-66`, `.ok()` `install.rs:183`, `bridge.rs:274` | `observe::collect` с `Result` для `status` и `doctor` (2.4); черновик issue — приложение А, исправление — D0a до D0 |
| 2 | P1: сервисный doctor не может дать `ok` из-за `services.db_disk`; то же для `host.clock` в контейнере | подтверждено | статус `not_applicable` только по факту-основанию (2.3); `services.db_disk` и `host.clock` в контейнере (3.1, 3.3) |
| 3 | P1: второй наблюдатель сервисов; `mkdir` снять в самом `pilot.sh`; `ops.sh` при source не пишет | подтверждено: heredoc `pilot.sh:256-311`, `service_state` `ops.sh:176-191`, `bundle_processes` `ops.sh:262-277`, `ops.sh` на верхнем уровне только присваивания (`:3-21`) | общий отчёт `services_report` (2.7); `mkdir` из пролога в `configure`, `start` и `reset`. Уточнение: ревью называет `configure`/`start`, но `reset` тоже пишет в `$BACKUPS` (`pilot.sh:370`); в редакции 2 строка `mkdir` была указана неверно (`:35` вместо `:34`) |
| 4 | без root — `unavailable(permission)`, а не `warn` | подтверждено (две строки каталога) | `node.other_ports`, `bridge.stratum` (3.1, 3.2) |
| 5 | исправить `listening_ports`, а не заводить второй | подтверждено: `unwrap_or_default` `install.rs:763`; вызывающие `install.rs:786`, `bridge.rs:415, 541` | `Result`, вызывающие отказывают (2.4, D0a) |
| 6 | тегов прошлого node-bin нет | подтверждено: в репозитории только унаследованные теги upstream | тест «`Config` и образец `operator.json` не изменились» (2.5) |
| 7 | пороги диска и `NRestarts` — решение владельца | подтверждено: 2 GiB — проверка install (`install.rs:790`) | `node.disk` и `node.restarts` помечены «В», restarts — `info` (3.1, 10.3, 10.5) |
| 8 | у схемы нет владельца | — | владелец W+S, единственный writer, путь зафиксирован (2.1) |
| 9 | оценка занижена | — | 1950-2730, без D0a 1850-2550 (7); в редакции 4 заменено (см. ниже, п. 9) |
| 10 | расширить `preflight.redact`; `os._exit` по дедлайну | подтверждено: `preflight.py:45-51` уже маскирует `?password=` | одна функция в бандле (5); `os._exit` (5) |
| 10.x | ответы на 15 вопросов | — | раздел 10 |

Расхождений ревью с кодом не найдено, кроме уточнения про `reset` в п. 3.

**Редакция 3 → 4.** Уточнение к ревью в #123 с принятыми решениями по пунктам «В» и повторная сверка редакции с
замечаниями 1-10. Ссылки сверены с `origin/master` `05f09c97`.

| # | Замечание | Что изменено |
|---|---|---|
| 1 | один сборщик с `Result` и дедлайном для `status` и `doctor`; `.ok()` — отдельный issue | без изменений по сути (2.4); `.ok()` и `listening_ports` — D0a вне оценки `doctor` (7, приложение А); ссылка на вызов из `main.rs` уточнена (`worker_unit_alive`, `:474-477`) |
| 2 | сервисный `doctor` должен достигать `ok`; `host.clock` в контейнере и CI | `services.db_disk` — `not_applicable`; признак контейнера с запасным маркером файла для CI-образов без `systemd-detect-virt`; в список `not_applicable` добавлен `services.miners` без `pilot.py`, который был только в каталоге (2.3, 6) |
| 3 | общий модуль отчёта вместо копии на Python; `mkdir` из пролога | без изменений по сути (2.7); пути к `pilot_rehearse.sh` исправлены на `services/release-bundle/` |
| 4 | без root — `unavailable(permission)` | без изменений (2.3, 3.1, 3.2) |
| 5 | один читатель портов | явно: `doctor` пользуется исправленным `listening_ports()` (2.4) |
| 6 | тест «`Config` и образец не изменились» | без изменений (2.5) |
| 7 | пороги диска и `NRestarts` | приняты решения: 2/4 GiB, 5 % или 1 GiB, `NRestarts` без `warn` (3.1, 3.3, 10) |
| 8 | владелец схемы | Artem (`artemrootman`) — единственный writer, обоснование и путь (2.1) |
| 9 | оценка | ~1800-2400 строк на D0-D3 с объяснением; D0a 100-180 отдельно (7) |
| 10 | `preflight.redact`, `os._exit` | без изменений (5) |
| 10.x | решения «В» | раздел 10 переписан как список решений; пометки «В» из каталога убраны; `bridge.workers` при 0 — `info`; дрейф часов без числа; версия только против установленной |

## Приложение А. Черновик issue: `.ok()` скрывает ошибку `systemctl`

> **operator: `inspect_host` and `bridge::ownership` treat a failed `systemctl show` as "no unit"**
>
> `install::inspect_host` (`operator/helper/src/install.rs:183`) and `bridge::ownership`
> (`operator/helper/src/bridge.rs:274`) call `observe::unit_properties(...).ok()`. Any error — `systemctl` missing,
> a non-zero exit, a D-Bus failure — becomes `None`, which both read as "the unit is not loaded". The foreign-unit
> checks behind them (`FragmentPath` differs from ours) are then skipped, so install and `bridge setup` proceed over a
> unit they could not inspect. The same applies to `install::listening_ports` (`install.rs:760-773`): an unreadable
> `/proc/net/tcp*` yields an empty list, so the port check in install (`:786`) and `bridge setup` (`bridge.rs:415`)
> sees every port as free.
>
> **Expected.** An inspection error refuses the operation with its reason ("cannot inspect unit X: ...",
> "cannot read the port table: ..."); only a successful read that shows no loaded unit or no listener counts as free.
>
> **Why now.** The doctor plan (#123) gives `unit_properties` a deadline; with `.ok()` a hung `systemctl` would also
> pass as "no unit". This fix lands before that change.
>
> **Tests.** A `systemctl` stub that fails and one that hangs past the deadline: install and `bridge setup` refuse and
> name the unit. An unreadable port table: both refuse. A `systemctl` reporting `LoadState=not-found`: unchanged.
