# Технический план: единая диагностика узла и сервисов (`doctor`)

**Статус:** технический план к заданию `DOCTOR_COMMAND_PLAN.md` (раздел 7), редакция 2 после независимого ревью
(раздел 11). Кода нет. Реализация начинается только после ревью этой редакции и ответов владельца на вопросы раздела 10.
Ссылки `файл:строка` даны на master `05f09c97`.

## 0. Поправки к заданию

Инвентаризация нашла расхождения с разделом 2 задания. План исходит из фактического кода.

| Задание | Код |
|---|---|
| `status` отдаёт `qaspa.operator.result.v1` | `status` отдаёт отдельную схему `qaspa.operator.status.v1` (`operator/helper/src/main.rs:1199`). `result.v1` это конверт остальных команд: `op`, `act`, `config set`, `install`, `update`, `bridge setup` (`main.rs:541-548`). Cockpit принимает только `status.v1` (`operator/cockpit/qaspa/qaspa.js:516-519`). |
| Три источника статуса | Их больше. Кроме названных: лаунчер C/N `testnet/pilot/pilot.py status --json` (единственный, кто читает `/stats` программных майнеров, `pilot.py:489-497`), API `/ready` (`services/api/cmd/api/ready.go:141-276`), Socket.IO `/ready` (`services/socket/main.py:35-50`) и `preflight.py` с проверками 1-10 (`services/release-bundle/preflight.py:153-250`). |
| `pilot.sh status` покрывает сервисы | Только в раскладке пилота: без `pilot.env` и трёх узлов команда отказывает (`services/release-bundle/pilot.sh:21-25`). В одноузловой раскладке `RUNBOOK.md` есть только шаг `check`. |
| Источники дают вердикт | Вердикта нет ни у кого, кроме `pilot.sh status` (0 = OK, 1 = DEGRADED). `qaspa-operator status` всегда завершается с 0, если конфиг прочитан (`main.rs:1286`). Уровня `warn` и поля «следующее действие» нет нигде. |
| Только чтение | `pilot.sh` при любой подкоманде, включая `status`, выполняет `mkdir -p "$RUN" "$LOGS" "$BACKUPS"` (`pilot.sh:35`). Повторно использовать его путь как есть нельзя. |

## 1. Инвентаризация

Роли: N — узел под systemd (раскладка оператора, `operator/`), B — N + Bridge, S — сервисы (бандл сервисов: пилот или
одноузловой RUNBOOK). На хосте пилота узлы запускает лаунчер C/N как обычные процессы, а не unit systemd
(`pilot.sh:2-5`). Значит, роли N/B и S живут в разных артефактах и, как правило, на разных раскладках.

| Проверка | Источник сегодня | Роль | Если данных нет | Чего не хватает |
|---|---|---|---|---|
| Unit узла | `status.service`, `systemctl show` (`observe.rs:63-126`) | N | `{status:unavailable, reason}` | вердикта; `systemctl` без таймаута (`observe.rs:64`) |
| Identity цепи | `status.chain.identity` (`observe.rs:196-238`); `/ready` `chain`, `node_chain` (`ready.go:174-196`); `preflight` 3 | N, S | `chain.state=unavailable` | вердикта |
| Синхронизация | `chain.state` synced/syncing по флагу узла `is_synced` (`observe.rs:197-201`) | N | `unavailable` | порога по времени в `syncing` |
| Пиры | `chain.peers` (`observe.rs:214-221`) | N | `unavailable` | минимума |
| Порты узла | в status нет; занятость проверяет только install (`install.rs:784-789`) | N | — | **нет источника**; `listening_ports()` при ошибке чтения отдаёт пустой список, а не ошибку (`install.rs:760-773`) |
| Stratum Bridge | `bridge.stratum.listening` (`bridge.rs:539-543`) на том же `listening_ports()` | B | `null` | владельца сокета |
| Часы | нет нигде; `chain.dag.past_median_time_ms` отдаётся, но ни с чем не сравнивается (`observe.rs:210`) | N, S | — | **нет источника** |
| Место (appdir) | `status.disk`, `statvfs` (`observe.rs:130-154`) | N | `unavailable` | порога в status (есть только 2 GiB у install, `install.rs:39`) |
| Место (`QASPA_HOME`, `backups`, `logs`, PGDATA) | нет | S | — | **нет источника** |
| Версия узла/Bridge против записанной | `install.running.matches_record` (`install.rs:750-758`), `bridge.binary.state` (`bridge.rs:326-364`) | N, B | `unavailable` без root (`install.rs:735`) | — |
| Версия сервисов против установленной | нет; есть `$B/release-manifest.json`, проверенная печать бандла (`ops.sh:59-121`), `/proc/<pid>/exe` | S | — | **нет проверки** |
| Версия против «ожидаемой» | нет; `/health` отдаёт зашитое `1.0.0` (`services/api/cmd/api/main.go:210`) | все | — | **нет источника «ожидаемой»** |
| Отставание индексера | `/ready.freshness` с `READY_MAX_DAA_LAG`=600 (`ready.go:198-209`, `services/api/internal/platform/config/config.go:96`); блоки cursor→sink в `pilot.sh status`, только для информации (`pilot.sh:294-300`) | S | `freshness: unknown` | числа в `/ready` нет: `node_virtual_daa_score − cursor_daa_score` |
| Узлы пилота | `pilot.sh status`: недоступный узел даёт DEGRADED (`pilot.sh:268-276`) | S (пилот) | DEGRADED | identity и синхронизации |
| `/ready` API | `pilot.sh status` (`:280-293`) | S | нет ответа = DEGRADED | — |
| Процессы сервисов | `service_state` (`ops.sh:176-191`) | S | `unverified` | — |
| Socket.IO, Explorer | `pilot.sh status` (`:301-310`) | S | DEGRADED | — |
| Bridge | `status.bridge` (`bridge.rs:517-554`) | B | `stats` unavailable при остановленном unit | вердикта |
| Майнеры через Bridge | DTO `/api/stats` как есть (`bridge.rs:487-514`); `activeWorkers` включает внутренний CPU-майнер (`bridge/src/prom.rs:1442`) | B | — | правил |
| Программные майнеры | только `testnet/pilot/pilot.py` (C/N) | пилот | — | вне W+S, вопрос 10.7 |
| Перезапуски | `service.restarts` = `NRestarts` (`observe.rs:122`) | N | — | правила |

## 2. Архитектура

### 2.1 Две реализации, один контракт

- **N и B:** подкоманда `qaspa-operator doctor` в Rust-хелпере (node-bin).
- **S:** `doctor` в бандле сервисов: новый `services/release-bundle/doctor.py` и вход `pilot.sh doctor`.
  `RUNBOOK.md` получает одноимённый шаг для одноузловой раскладки. Работает от имени владельца `QASPA_HOME`, без
  `operator.json`.
- **Общий контракт** `qaspa.doctor.v1`: описание и JSON Schema лежат в `docs/product/contracts/doctor.v1.schema.json`
  (путь уточнит реализация). Обе реализации проверяют свой вывод против неё в тестах и общего файла фикстур.

**Почему не одна команда.** Ревью показало, что сервисную часть нельзя запускать из хелпера:
- сервисы не роль хелпера (`main.rs:172-177`), а их хост не имеет `operator.json`;
- узлы пилота работают не под systemd;
- Cockpit вызывает хелпер с `superuser:"try"` (`qaspa.js:66, 523`), а тогда root исполнял бы `pilot.sh`, `ops.sh`,
  `pilot.env` и `services.env` из каталога другого пользователя. Это локальное повышение привилегий.

Две команды с одной схемой дают каждой раскладке свой путь к `ok` (2.6) и не связывают выпуски node-bin и бандла сервисов.

**Почему не расширять `status.v1`.** Cockpit опрашивает его каждые 5 с (`qaspa.js:6`) и строго проверяет форму.
Вердикт нужен по запросу, а не в каждом опросе. `status.v1` не меняется.

**Почему не `result.v1`.** Это конверт операции с её кодами выхода (`main.rs:531-539`). Диагностика операцией не является.

### 2.2 Форма результата

```json
{ "schema": "qaspa.doctor.v1", "tool": "qaspa-operator 0.x | services-bundle <commit>",
  "observed_at": "...", "deadline_ms": 15000, "elapsed_ms": 0,
  "verdict": "ok | warn | fail | incomplete",
  "checks": [ { "id": "node.identity", "status": "ok | warn | fail | unavailable",
                "cause": "null | permission | deadline | error | not_applicable",
                "reason": "коротко, что увидели", "next_action": "что сделать, или null при ok",
                "doc": "operator/RUNBOOK.md §6" } ],
  "observation": { "...": "сырые данные, по которым вынесен вердикт: status.v1 у хелпера, отчёт сервисов у бандла" } }
```

- `observation` лежит рядом с вердиктом, чтобы поддержка видела, на основании чего он вынесен. Перед выводом он проходит
  редакцию (раздел 5).
- `doc` указывает на раздел документа, который установлен на хосте вместе с артефактом
  (`/usr/local/share/qaspa/RUNBOOK.md`, `$B/services/release-bundle/RUNBOOK.md`), а не на путь в репозитории.

### 2.3 Вердикт и коды выхода

- `fail`, если есть хотя бы один `fail`;
- иначе `incomplete`, если есть `unavailable` (любой `cause`, кроме `not_applicable`);
- иначе `warn`, если есть `warn`;
- иначе `ok`.

`unavailable` никогда не превращается в `ok` и не смешивается с `warn`: «есть предупреждения» и «не всё проверено» —
разные исходы (приёмка §5 п.3).

| Код | Значение |
|---|---|
| 0 | ok |
| 2 | неверный конфиг или аргументы (как остальные команды хелпера и как clap) |
| 10 | warn |
| 11 | fail |
| 12 | incomplete |

Коды 1, 3-6 у хелпера заняты операциями (`main.rs:531-539`) и для `doctor` не используются. Вопрос 10.2.

**Права.** Без root у хелпера `node.binary` и `bridge.binary` получают `unavailable` с `cause: permission`, и вердикт
становится `incomplete` (12), а не `warn`. Документированный путь для полного ответа — `sudo qaspa-operator doctor`.
Вопрос 10.12.

### 2.4 Дедлайн

- Общий дедлайн по умолчанию 15 с (вопрос 10.13). Каждый источник получает бюджет, и сумма бюджетов параллельных групп
  меньше общего.
- Источники опрашиваются параллельно: у хелпера — в отдельных потоках, у `doctor.py` — в `concurrent.futures` с
  таймаутами на каждый RPC и HTTP-вызов.
- Каждый дочерний процесс (`systemctl`, `timedatectl`, `pg_isready` и т.п.) запускается в своей группе процессов. По
  таймауту убивается вся группа (`kill(-pgid)`), а проверка получает `unavailable` с `cause: deadline`.
- По истечении общего дедлайна результат печатается, и процесс завершается сразу, не дожидаясь застрявших потоков
  (например, в D-state чтении).
- **Существующие функции не меняются.** `observe::unit_properties` вызывают `install::inspect_host` (`install.rs:183`),
  `bridge::ownership` (`bridge.rs:274`) и учёт резервации (`main.rs:476`). Там ошибка трактуется как «unit не загружен»
  (`.ok()`), так что таймаут в общей функции открыл бы проверки при зависании. Для `doctor` пишутся отдельные
  ограниченные по времени варианты, а `status`, `install`, `bridge` и `act` ведут себя как раньше.

### 2.5 Конфигурация

- `operator.json` **не меняется**. `Config` читается с `deny_unknown_fields` (`main.rs:305`), а `ExecCondition` узла
  запускает `activation-check` хелпера из node-bin (`operator/systemd/qaspa-node.service:21`). Новое поле сделало бы
  конфиг нечитаемым для хелпера предыдущего релиза, и узел не стартовал бы при откате.
- Тест совместимости: `operator.json` после этой работы читается хелпером предыдущего релиза (сборка из тега прошлого
  node-bin).
- У `doctor.py` всё, что нужно, уже есть в `ops.sh` (фиксированная loopback-топология, `ops.sh:8-15`) и, для пилота,
  в `pilot.env`. Значения из `pilot.env` он читает как данные (разбор `KEY=VALUE`), не выполняя `source`.

### 2.6 Как каждая раскладка получает `ok`

| Раскладка | Команда | Роли | Без root |
|---|---|---|---|
| Оператор: узел под systemd | `qaspa-operator doctor` | N | `incomplete` (12), пока бинарник не проверен; `sudo` даёт полный ответ |
| Оператор: узел + Bridge | `qaspa-operator doctor` | N, B | так же |
| Пилот сервисов | `pilot.sh doctor` | S + узлы пилота (только RPC, identity и синхронизация) | полный ответ: root не нужен |
| Одноузловой RUNBOOK | шаг `doctor` в `RUNBOOK.md` | S + узел на `NODE_RPC` (только RPC) | полный ответ |

Unit-проверки systemd (`node.unit`, `node.restarts`) делаются только хелпером и только в раскладке оператора. Сервисный
`doctor` узлы пилота по unit не судит.

## 3. Каталог проверок

Пороги взяты из существующих констант. Где их нет, стоит «владелец» и вопрос в разделе 10. Каждая проверка объявляет
поля наблюдения, от которых зависит, — это нужно тесту из раздела 6.

### 3.1 Узел (хелпер)

| id | ok | warn | fail | unavailable | Порог и откуда |
|---|---|---|---|---|---|
| `node.unit` | `running` | `starting`, `stopping` | `stopped`, `fault`, `not_installed`, `unknown` | systemctl недоступен или не уложился в бюджет | `observe.rs:75-88` |
| `node.restarts` | `NRestarts = 0` | `NRestarts > 0`, с подписью «с момента запуска unit» | — | нет значения | состояние между запусками не хранится (вопрос 10.3) |
| `node.identity` | `match` | `unavailable` в окне старта (unit `starting` или `active_since` моложе окна) | `identity_mismatch`; `unavailable` вне окна старта, если unit не подтверждён как `stopped` | unit подтверждён как `stopped` | окно старта — владелец, вопрос 10.4; профиль из конфига, `observe.rs:48-56` |
| `node.sync` | `synced` | `syncing` | — | `unavailable`; при `identity_mismatch` — `not_applicable` | порог времени в `syncing` — вопрос 10.4 |
| `node.peers` | `connected ≥ N` | `< N` | — | `unavailable` | N — владелец, вопрос 10.14 |
| `node.rpc_port` | 16610 подтверждён успешным RPC с совпавшей identity | — | — | RPC не ответил (причину даёт `node.identity`) | `NODE_PORTS`, `install.rs:38` |
| `node.other_ports` | под root: 16611 и 17610 в LISTEN у сокетов процесса узла (inode → `/proc/<MainPID>/fd`) | без root: порт в LISTEN, владелец не проверен | порт не слушается при `running` | таблица не читается | новый читатель `/proc/net/tcp*` возвращает ошибку, а не пустой список |
| `node.disk` | ≥ warn | < warn | < 2 GiB | `statvfs` не удался | fail = `MIN_DATA_BYTES` (`install.rs:39`); warn — вопрос 10.5 |
| `node.binary` | `matches_record` | — | бинарник не совпадает с записью | `cause: permission` без root | `install.rs:750-758` |
| `node.install` | `stage = final`, обновления нет | `install.update` идёт | `update.stage` = `restoring` или `failed`; `install.stage ≠ final` | запись не читается | `install.rs:144-155, 326`; `operator/README.md:227-236` |
| `node.operation` | последняя операция `final` | `pending` | `uncertain` | запись не читается | `main.rs:351-379, 1192` |
| `host.clock` | `NTPSynchronized=yes` | `no` | — | `timedatectl` недоступен | `timedatectl show -p NTPSynchronized --value`; порог дрейфа и сравнение с `past_median_time_ms` — вопрос 10.6 |

### 3.2 Bridge (хелпер)

| id | ok | warn | fail | unavailable | Порог и откуда |
|---|---|---|---|---|---|
| `bridge.ownership` | `owned` | — | `foreign` | — | `not_set_up`: вся роль B получает `not_applicable` (`bridge.rs:519-523`) |
| `bridge.unit` | `running` | `starting` | `fault`, `stopped` | — | `bridge.rs:517-554` |
| `bridge.binary` | `current` | `restart_required`, `next_start_unverified` | `unverified` | `cause: permission` без root | `bridge.rs:326-364` |
| `bridge.stratum` | под root: слушает процесс Bridge; без root: порт в LISTEN, владелец не проверен — `warn` | см. ok | не слушает при synced узле | таблица не читается | до синхронизации узла это не ошибка (`bridge.rs:550-551`) |
| `bridge.workers` | внешних воркеров ≥ 1 (`workers.len()`, без `internalCpu`) | 0 | — | `stats` недоступны | порог `lastSeen` и сама необходимость `warn` при 0 — вопрос 10.7 |

### 3.3 Сервисы (бандл)

| id | ok | warn | fail | unavailable | Порог и откуда |
|---|---|---|---|---|---|
| `services.processes` | все четыре `running` | — | `stopped`, `unverified` | pid-файлы не читаются | `ops.sh:176-191` |
| `services.bundle` | каждый процесс сервиса запущен из `$B` (`/proc/<pid>/exe`, а для Python и Node — `cwd`/argv); `source.txt` бандла = коммит `release-manifest.json` | — | процесс из другого каталога или с другим коммитом | `/proc` не читается | `ops.sh:59-121`; «ожидаемая» версия — вопрос 10.8 |
| `services.bundle_resident` | нет посторонних процессов из бандла | есть | — | — | `pilot.sh:251-254` |
| `services.nodes` | каждый настроенный узел отвечает по RPC, identity совпадает с бандлом, `is_synced` | `syncing` | недоступен; чужая identity | — | пилот: три узла из `pilot.env`; RUNBOOK: `NODE_RPC` |
| `services.ready` | `/ready` ready | — | `not_ready`: в причину идёт конкретный `checks.*` | нет ответа | `ready.go:141-276` |
| `services.chain` | `chain`, `node_chain` ok | — | `wrong_chain` | `unknown`, `unverified`; `unconfigured` — `fail` с действием «настроить» | `ready.go:174-196` |
| `services.lag` | `freshness: ok` | — | `stale` (> `READY_MAX_DAA_LAG`) | `unknown` | 600 DAA по умолчанию; `node_behind_index` — `fail` с действием «узел отстал от индекса, проверить узел» |
| `services.schema` | `ok` | — | `outdated`, `newer_than_supported` | БД недоступна | `ready.go:154-161` |
| `services.socket` | handshake и `/ready` 200 | — | иначе | нет ответа | `pilot.sh:301-307` |
| `services.explorer` | `GET /` 200 | — | иначе | нет ответа | `pilot.sh:308-310` |
| `services.disk` | ≥ warn | < warn | < fail | нет данных | `statvfs` для `QASPA_HOME`, `backups`, `logs`; пороги — вопрос 10.5 |
| `services.db_disk` | — | — | — | всегда `unavailable` с причиной, пока владелец не решит, как узнавать PGDATA (удалённая или контейнерная БД) | вопрос 10.15 |
| `host.clock` | как в 3.1 | | | | |

**Инвариант с `pilot.sh status`.** Сервисный вердикт `doctor` не может быть лучше кода выхода `pilot.sh status`: при
`STATUS=DEGRADED` вердикт не `ok`. Это проверяется тестом на одних и тех же фикстурах.

**Журналы.** `doctor` не печатает строки журнала, потому что в них может оказаться что угодно (раздел 5). Для журнала
`next_action` отсылает к `qaspa-operator journal` или `pilot.sh logs`.

## 4. Тексты «следующего действия»

- **Одно место на артефакт.** У хелпера — `operator/helper/src/doctor/catalog.rs`, у бандла —
  `services/release-bundle/doctor_catalog.json`. Для каждого `id` и статуса там хранятся шаблон `reason`, текст
  `next_action` и раздел документа. Проверки двух артефактов не пересекаются (кроме `host.clock`), поэтому один и тот же
  совет не хранится дважды. Тексты `host.clock` берутся из общего файла фикстур контракта и сверяются тестом.
- **Cockpit** (D3) показывает `next_action` из JSON и своих текстов для проверок `doctor` не заводит.
- **Существующие тексты страницы** (`recoveryText`, `runningBinaryText`, `qaspa.js:366-467`) этот план не переносит:
  это экран обновления, а не диагностика. Тексты `doctor` по тем же ситуациям (`node.install`, `bridge.binary`)
  ссылаются на тот же раздел RUNBOOK, а не пересказывают его. Перенос текстов страницы — вопрос 10.9.
- **Язык** — английский, как у остальных сообщений хелпера и страницы.
- **Тест** проверяет, что у каждого не-`ok` статуса каждого `id` есть непустой `next_action` и раздел, существующий в
  установленном документе.

## 5. Модель безопасности

- **Права.** Хелперу root не нужен, под root он только видит больше (2.3). `doctor.py` работает от имени владельца
  `QASPA_HOME` и отказывается работать под root: `geteuid() == 0` → отказ с причиной. Так root никогда не исполняет
  файлы другого пользователя.
- **Только чтение.** Ни одна из реализаций ничего не создаёт и не меняет. Хелпер открывает `<state_dir>/lock` так же,
  как `status`, с разделяемой блокировкой `flock(LOCK_SH)` и без создания файла (`main.rs:465-473`). `doctor.py` не
  вызывает `pilot.sh` и `ops.sh` и не выполняет `mkdir`. Тест: снимок дерева `QASPA_HOME` и `state_dir` (пути, размеры,
  mtime) до и после `doctor` совпадает, в том числе для хелпера под root.
- **Что не читается никогда:** кошелёк, содержимое журналов. `services.env` `doctor.py` разбирает только ради
  `DATABASE_URL` для проверки места и не печатает его. Если владелец решит, что `doctor` не должен касаться
  `services.env` вовсе, проверка БД берётся только из `/ready` (вопрос 10.15).
- **Редакция.** Любая строка из источника перед выводом проходит через одну функцию: в URL заменяется весь `userinfo`,
  а не только пароль, как в `preflight.redact` (`preflight.py:45-51`); `password=` в строке запроса тоже маскируется.
  stderr дочерних процессов в вывод не пересылается. Тела HTTP-ответов, которые `pilot.sh status` печатает кусками
  (`body[:120]`, `body[:160]`, `pilot.sh:281, 306`), `doctor` не печатает. Трейсбеки Python в вывод не попадают.
  Адреса выплат Bridge в `observation` остаются, как и в `status` (`operator/README.md:279`): они публичны и уже
  показываются страницей.
- **Тест на секреты.** В `DATABASE_URL` кладётся неверный пароль-маркер, источники заставляются падать (недоступная БД,
  исключение в RPC, ответ API с маркером в теле). Маркера нет ни в JSON, ни в текстовом выводе, ни в stderr `doctor`.

## 6. Тест-план

**Модульные тесты судей** (хелпер — `cargo nextest` в `ci.yaml` на каждом PR; бандл — `services-python.yml`):
- таблица фикстур: для каждого `id` случаи ok, warn (если есть), fail и unavailable;
- **свойство «неизвестное не `ok`»:** для каждой фикстуры `ok` каждое объявленное поле-зависимость по очереди заменяется
  на отсутствующее, `null` или `unavailable`. Ни одна проверка не должна остаться `ok`, вердикт не должен стать `ok`.
  Для бандла в перебор входят и поля отчёта сервисов;
- проверка, у которой список зависимостей пуст, валит тест полноты каталога;
- вердикт и коды выхода для смесей статусов;
- вывод обеих реализаций валиден по `doctor.v1.schema.json`;
- полнота каталога и разделов документов (раздел 4).

**Дедлайн:** заглушки `systemctl`, `timedatectl` и HTTP, которые спят; gRPC-сервер, который принимает TCP и молчит;
Bridge, отдающий ответ по байту; дочерний процесс с потомком. Общее время ≤ дедлайна + 1 с, потомков не осталось.

**Сценарии поломок из задания.** Для каждого: фикстура, ожидаемые `id`, статус и ключ `next_action` из каталога. Текст
сверяется по ключу, чтобы правка формулировки не требовала правки теста.

| Сценарий | Ожидаемо (`id`: статус → ключ действия) | Где |
|---|---|---|
| Узел не синхронизирован | `node.sync`: warn → `wait_for_sync`; `services.nodes`: warn → `wait_for_sync` | модульный (фикстура); fit |
| Чужая цепь | `node.identity`: fail → `wrong_chain_check_profile`; `services.nodes`: fail → то же | fit: `contract_checks.sh` уже поднимает simnet-узел (`operator/fit/contract_checks.sh:186-208`); модульный для бандла |
| Диск почти полон | `node.disk`: fail → `free_disk_appdir`; `services.disk`: warn/fail → `free_disk_services` | модульный; fit через небольшой loop-раздел под appdir |
| Индексер отстаёт | `services.lag`: fail → `indexer_behind` | `pilot_rehearse.sh`: `READY_MAX_DAA_LAG` в фикстуре понижен (переменная окружения API), индексер остановлен, намайнено больше порога |
| `kill -9` узла (systemd) | до рестарта: `node.unit` warn/fail → `wait_restart`; после рестарта: `node.restarts` warn → `check_journal` | fit с детерминированными точками: `kill -9`, проверка до истечения `RestartSec=5` (`qaspa-node.service:27-28`), затем после `active` |
| `kill -9` узла пилота | `services.nodes`: fail → `pilot_node_down` | `pilot_rehearse.sh`: проверка между `kill-all` и рестартом, для этого в скрипте добавляется точка остановки (`pilot_rehearse.sh:208-215`) |
| Остановленный Bridge | `bridge.unit`: fail → `start_bridge` | fit `bridge_checks.sh` |
| Нет root у хелпера | `node.binary`: unavailable (permission), вердикт `incomplete`, код 12 | модульный; fit без sudo |
| Секреты | маркера нет | модульный + `pilot_rehearse.sh` |

**CI:**
- **`operator-fit.yml` сейчас запускается только вручную и при push в `feat/operator-onboarding`**
  (`operator-fit.yml:8-24`) и PR не защищает. Предложение: запускать его на PR с изменениями `operator/**`. Это дорогая
  VM-работа, вопрос 10.10.
- `pilot_rehearse.sh` не проверяет `STATUS=OK` (`pilot_rehearse.sh:62-69`). Добавляются вызовы `pilot.sh doctor` в
  точках с известным состоянием: после старта — `ok`; узел убит — `fail`; после рестарта — `ok`. Хелпер в этом
  задании CI не нужен, потому что сервисный `doctor` его не использует.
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
| D0 | Контракт `doctor.v1` (схема, общие фикстуры). Хелпер: `doctor` для роли N, судья, каталог, коды выхода, текстовый вывод по умолчанию на TTY и JSON для не-TTY или по `--json`, параллельные источники с бюджетами и убийством групп процессов, новый читатель портов, тест совместимости `operator.json`. | 700-950 |
| D1 | Роль B: `bridge.*`, сценарии в fit. | 200-300 |
| D2 | Бандл сервисов: `doctor.py`, каталог, `pilot.sh doctor`, шаг RUNBOOK, инвариант с `pilot.sh status`, проверки в `pilot_rehearse.sh`. | 500-750 |
| D3 | Cockpit: кнопка «Diagnose», вывод проверок узла и `next_action` из JSON. RUNBOOK, README, PILOT.md, STATUS.md. | 200-300 |

Итого 1600-2300 строк. Это немного выше оценки задания (1000-2000). Причины: вторая реализация в бандле, параллельные
источники и тест совместимости, которых требует ревью. Каждый этап принимается отдельно. D0 полезен и без остальных.

## 8. Совместимость и документация

- `status.v1`, его поля и код выхода 0 не меняются. `observe::unit_properties` и прочие общие функции не меняются
  (2.4), поэтому поведение `status`, `install`, `bridge setup` и `act` прежнее.
- `operator.json` не меняется (2.5), тест совместимости с хелпером предыдущего релиза входит в D0.
- `pilot.sh status` не меняется: последняя строка `STATUS=OK|DEGRADED` и коды выхода 0/1/2 сохраняются
  (`PILOT.md:75-76`).
- Документы: `operator/README.md` (таблица команд, коды выхода `doctor`), `operator/RUNBOOK.md` §6 (таблица диагностики
  начинается с `doctor`), `services/release-bundle/RUNBOOK.md` (шаг `doctor`), `PILOT.md` (`pilot.sh doctor`),
  `docs/product/STATUS.md` (сейчас не упоминает ни хелпер, ни диагностику). Evidence: отчёт fit с вердиктами по сценариям
  и `DOCTOR_ACCEPTANCE.md`.

## 9. Риски

- **Ложное `ok`.** Закрывается чистыми судьями, тестом свойства и инвариантом с `pilot.sh status`. Каждая проверка
  обязана объявить свои поля-зависимости, иначе тест полноты падает.
- **Расхождение двух реализаций.** Общая схема, общие фикстуры и непересекающиеся каталоги.
- **Повышение привилегий и запись.** Сервисный `doctor` отказывается работать под root. Тест снимка дерева.
- **Рост в мониторинг.** Нет демона, истории, алертов и записи состояния.
- **Пороги, придуманные исполнителем.** Не вводятся: всё, чего нет в коде, вынесено в раздел 10.

## 10. Вопросы владельцу

1. ~~Сервисы через хелпер.~~ Снято ревью: сервисный `doctor` живёт в бандле (2.1). Подтвердить такое разделение.
2. Коды выхода `doctor`: 0 / 10 / 11 / 12, 2 — неверный конфиг. Подходит?
3. `node.restarts`: достаточно ли `warn` при `NRestarts > 0` с подписью «с момента запуска unit»? Хранить счётчик между
   запусками значит писать на диск, чего план избегает.
4. Окно старта узла, в котором недоступная identity — `warn`, а не `fail`, и порог времени в `syncing`.
5. Пороги места: warn для appdir (fail = 2 GiB из install); warn и fail для `QASPA_HOME`, `backups`, `logs`.
6. Часы: достаточно `NTPSynchronized`, или нужен порог дрейфа? Источник сравнения: `past_median_time_ms` (`observe.rs:210`)
   или допуск времени блока из параметров консенсуса (C/N).
7. Майнеры: `warn` при нуле внешних воркеров Bridge и порог `lastSeen`. Программные майнеры пилота видит только
   `testnet/pilot/pilot.py` (C/N): включать ли их и через какой интерфейс C/N.
8. «Ожидаемая» версия узла, Bridge и бандла: откуда её брать (опубликованный манифест, запись install, ничего)? До
   решения проверяется только «запущено установленное».
9. Переносить ли существующие тексты Cockpit (`qaspa.js:366-467`) в каталог отдельной задачей?
10. Запускать `operator-fit.yml` на PR с изменениями `operator/**`? Сейчас fit не защищает ни один PR.
11. ~~Одноузловая раскладка.~~ Поддерживается (2.6).
12. Без root хелпер даёт `incomplete` (12). Принять, или `doctor` должен требовать sudo?
13. Общий дедлайн: 15 с?
14. Минимум пиров для `node.peers`.
15. Место под PGDATA: как его узнавать (права `pg_read_all_settings`, путь в `pilot.env`, не проверять)? И может ли
    `doctor` читать `services.env` ради этого?

## 11. История ревью

**Редакция 1 → 2.** Независимый ревьюер, вердикт «needs rework»: 3 critical, 8 major, 9 minor.

| # | Замечание | Что изменено |
|---|---|---|
| 1 | critical: раздел `services` в `operator.json` ломает старт узла хелпером старого релиза | `operator.json` не меняется, добавлен тест совместимости (2.5) |
| 2 | critical: root исполняет файлы пользователя сервисов, `pilot.sh` пишет при `status` | сервисный `doctor` в бандле, без `pilot.sh`/`ops.sh`, отказывает под root; тест снимка дерева (2.1, 5) |
| 3 | critical: роли не соответствуют раскладкам | две реализации, таблица раскладок (2.6), одноузловой RUNBOOK поддерживается |
| 4 | major: вердикт лучше `pilot.sh status` | `services.nodes` и инвариант с тестом (3.3) |
| 5 | major: контракт между артефактами без версии | общая схема `doctor.v1` и фикстуры, отчёт внутри одного артефакта (2.1) |
| 6 | major: дедлайн не реализуем | параллельные источники, бюджеты, убийство групп, выход без ожидания потоков (2.4) |
| 7 | major: таймаут в общей `unit_properties` меняет `install` и `bridge` | отдельные функции для `doctor`, общие не меняются (2.4, 8) |
| 8 | major: без root всегда `warn` | вердикт `incomplete` и код 12, `cause: permission` (2.3) |
| 9 | major: порты без владельца и пустой список при ошибке | `node.rpc_port` по RPC, остальные под root по inode, новый читатель с ошибкой (3.1) |
| 10 | major: сценарии без `next_action`, неверное ожидание для `kill -9` | ключи действий в таблице; точки до и после рестарта (6) |
| 11 | major: версия сервисов не проверяется | `services.bundle` (3.3) |
| 12-20 | minor: непокрытые состояния, асимметрия `unavailable`, придуманные пороги, `activeWorkers` с CPU-майнером, место под БД, ссылки, тест секретов, вывод, дорогая фикстура, ручная приёмка | строки каталога 3.1-3.3, правило identity, вопросы 10.12-10.15, `workers.len()`, `services.db_disk`, полные пути и `flock(LOCK_SH)`, тест секретов по реальным путям утечки, TTY/`--json`, пониженный `READY_MAX_DAA_LAG`, конкретная ручная приёмка |
