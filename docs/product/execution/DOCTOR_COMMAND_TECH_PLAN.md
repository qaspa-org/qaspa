# Технический план: единая диагностика узла и сервисов (`doctor`)

**Статус:** технический план к заданию `DOCTOR_COMMAND_PLAN.md` (раздел 7). Кода нет. Реализация начинается только
после независимого ревью этого плана и ответов владельца на вопросы раздела 10. Все ссылки `файл:строка` даны на master
`05f09c97`.

## 0. Поправки к заданию

Инвентаризация нашла расхождения с разделом 2 задания. План исходит из фактического кода.

| Задание | Код |
|---|---|
| `status` отдаёт `qaspa.operator.result.v1` | `status` отдаёт отдельную схему `qaspa.operator.status.v1` (`operator/helper/src/main.rs:1199`). `result.v1` это конверт остальных команд: `op`, `act`, `config set`, `install`, `update`, `bridge setup` (`main.rs:541-548`). Cockpit принимает только `status.v1` (`operator/cockpit/qaspa/qaspa.js:516-519`). |
| Три источника статуса | Их больше. Кроме названных: лаунчер C/N `testnet/pilot/pilot.py status --json` (единственный, кто читает `/stats` программных майнеров, `pilot.py:489-497`), API `/ready` (`services/api/cmd/api/ready.go:141-276`), Socket.IO `/ready` (`services/socket/main.py:35-50`) и `preflight.py` с проверками 1-10 (`services/release-bundle/preflight.py:153-250`). |
| `pilot.sh status` покрывает сервисы | Только в раскладке пилота: без `pilot.env` и трёх узлов команда отказывает (`services/release-bundle/pilot.sh:21-25`). В одноузловой раскладке `RUNBOOK.md` есть только шаг `check`. |
| Источники дают вердикт | Вердикта нет ни у кого, кроме `pilot.sh status` (0 = OK, 1 = DEGRADED). `qaspa-operator status` всегда завершается с 0, если конфиг прочитан (`main.rs:1286`). Уровня `warn` и поля «следующее действие» нет нигде. |

## 1. Инвентаризация

Полная таблица «проверка → источник → роль → поведение при недоступности». Роли: N — узел, B — узел + Bridge, S —
сервисы.

| Проверка | Источник сегодня | Роль | Если данных нет | Чего не хватает |
|---|---|---|---|---|
| Unit узла | `status.service`, `systemctl show` (`observe.rs:63-126`) | N | `{status:unavailable, reason}` | вердикта; `systemctl` без таймаута (`observe.rs:64`) |
| Identity цепи | `status.chain.identity` (`observe.rs:196-238`); `/ready` `chain`, `node_chain` (`ready.go:174-196`); `preflight` 3 | N, S | `chain.state=unavailable` | — (есть, нужен только вердикт) |
| Синхронизация | `chain.state` synced/syncing по флагу узла `is_synced` (`observe.rs:197-201`) | N | `unavailable` | порога по времени в `syncing` |
| Пиры | `chain.peers` (`observe.rs:214-221`) | N | `unavailable` | минимума |
| Порты узла | нет в status; занятость проверяет только install (`install.rs:784-789`) | N | — | **нет источника** |
| Stratum Bridge | `bridge.stratum.listening` по `/proc/net/tcp` (`bridge.rs:539-543`) | B | `null` | — |
| Часы | нет нигде | N, S | — | **нет источника** |
| Место (appdir) | `status.disk`, `statvfs` (`observe.rs:130-154`) | N | `unavailable` | порога в status (есть только 2 GiB install, `install.rs:39`) |
| Место (сервисы: БД, `logs`, `backups`) | нет | S | — | **нет источника** |
| Версия бинарника против записанной | `install.running.matches_record` (`install.rs:750-758`), `bridge.binary.state` (`bridge.rs:326-364`) | N, B | `unavailable` без root | — |
| Версия против «ожидаемой» | нет; `/health` отдаёт зашитое `1.0.0` (`services/api/cmd/api/main.go:210`) | N, B, S | — | **нет источника «ожидаемой»** |
| Отставание индексера | `/ready.freshness` с `READY_MAX_DAA_LAG`=600 (`ready.go:198-209`, `config.go:96`); блоки cursor→sink в `pilot.sh status`, только для информации (`pilot.sh:294-300`) | S | `freshness: unknown` | числа отставания в `/ready` нет, считается как `node_virtual_daa_score − cursor_daa_score` |
| `/ready` API | `pilot.sh status` (`:280-293`) | S | нет ответа = DEGRADED | — |
| Процессы сервисов | `service_state` (`ops.sh:176-191`) через `pilot.sh status` | S (пилот) | `unverified` | одноузловой раскладки |
| Socket.IO, Explorer | `pilot.sh status` (`:301-310`) | S | DEGRADED | — |
| Bridge | `status.bridge` (`bridge.rs:517-554`) | B | `stats` unavailable при остановленном unit | вердикта |
| Майнеры через Bridge | DTO `/api/stats` как есть (`bridge.rs:487-514`) | B | — | правил «нет воркеров», «давно не видели» |
| Программные майнеры | только `testnet/pilot/pilot.py` (C/N) | пилот | — | вне W+S, см. 10.7 |
| Перезапуски (`kill -9`) | `service.restarts` = `NRestarts` (`observe.rs:122`) | N | — | правила |

Пересечения: identity цепи проверяют четыре места, `/ready` читают два, процессы сервисов — одно (только пилот).

## 2. Владелец контракта и архитектура

**Решение (на ревью):** новая подкоманда `qaspa-operator doctor` в существующем Rust-хелпере и новая схема
`qaspa.operator.doctor.v1`.

- **Наблюдатель один.** `doctor` вызывает те же функции `observe::*`, `bridge::status_view`, `install::status_view`,
  что и `status`, и собирает тот же объект `status.v1`. Второго наблюдателя нет.
- **Судья отдельно.** `doctor::judge(&observation) -> Vec<Check>` это чистая функция без ввода-вывода. Её можно
  проверить таблицей фикстур и свойством «неизвестное никогда не `ok`» (раздел 6).
- **`status.v1` не меняется.** Cockpit опрашивает его каждые 5 с (`qaspa.js:6`). Вердикт и проверки сервисов в каждом
  опросе добавили бы нагрузку на БД (`/ready` ходит в PostgreSQL) и сломали бы строгую проверку схемы в странице.
- **Почему не `result.v1`.** Это конверт результата операции (`recorded`, `refused` и т.д.) с кодами выхода операций
  (`main.rs:531-539`). Диагностика операцией не является.

Форма результата:

```json
{ "schema": "qaspa.operator.doctor.v1", "helper_version": "...", "observed_at": "...",
  "verdict": "ok | warn | fail",
  "roles": ["node", "bridge", "services"],
  "checks": [ { "id": "node.identity", "role": "node", "status": "ok | warn | fail | unavailable",
                "reason": "коротко, что увидели", "next_action": "что сделать, или null при ok",
                "doc": "operator/RUNBOOK.md#6-diagnose" } ],
  "observation": { "...": "объект status.v1, по которому вынесен вердикт" },
  "deadline_ms": 20000, "elapsed_ms": 0 }
```

`observation` лежит рядом с вердиктом, чтобы поддержка видела, на основании чего он вынесен.

**Сервисы.** Сервисы не роль хелпера (`main.rs:172-177`). Логика состояния процессов живёт в `ops.sh` (pid + boot_id +
starttime, `ops.sh:123-191`). Повторять её в Rust значит завести второй источник. Поэтому:

1. `pilot.sh status --json` (этап D2) отдаёт машинный отчёт. Текстовый вывод строится из него же, так что у `pilot.sh
   status` и `doctor` один источник.
2. `doctor` запускает его с дедлайном, если в конфиге хелпера есть необязательный раздел `services` (`qaspa_home`). Без
   этого раздела роль `services` отсутствует в `roles`, и вердикт её не касается. Это явно, а не молчаливое `ok`.
3. Дедлайны `pilot.sh status` сейчас 60 с на каждый RPC-вызов (`services/indexer/tests/live_check.py:21-23`). Для
   `--json` вводится общий дедлайн.

Альтернатива: `doctor` сам читает `/ready` по HTTP и pid-файлы. Отвергнута как второй источник для процессов. Вопрос 10.1.

**Вердикт:** `fail`, если есть хотя бы один `fail`; иначе `warn`, если есть `warn` или `unavailable`; иначе `ok`.
`unavailable` никогда не превращается в `ok`. У некоторых проверок `unavailable` сам по себе `fail`, например identity
при работающем unit (раздел 3).

**Коды выхода.** У хелпера уже заняты 0-6 (`main.rs:531-539`). Предложение: `doctor` возвращает 0 = ok, 10 = warn,
11 = fail. 2 остаётся «неверный конфиг», как у остальных команд. Вопрос 10.2.

**Человекочитаемый вывод.** Хелпер сейчас печатает только JSON (`main.rs:1331-1336`). Для `doctor` добавляется флаг
`--text`: таблица «проверка, статус, причина, действие», построенная из того же JSON. По умолчанию остаётся JSON,
чтобы Cockpit и скрипты не зависели от флага.

## 3. Каталог проверок

Пороги взяты из существующих констант. Где их нет, стоит «владелец» и вопрос в разделе 10.

| id | Роль | ok | warn | fail | unavailable | Порог и откуда |
|---|---|---|---|---|---|---|
| `node.unit` | N | `running` | `starting`, `stopping` | `stopped`, `fault`, `not_installed` | systemctl недоступен | — |
| `node.restarts` | N | `NRestarts` не вырос с прошлого запуска `doctor` | вырос | — | нет значения | нужна память между запусками; без неё только `warn` при `NRestarts>0` с подписью «с момента запуска unit». Вопрос 10.3 |
| `node.identity` | N | `match` | — | `identity_mismatch` | **fail**, если unit `running`; иначе `unavailable` | профиль из конфига, `observe.rs:48-56` |
| `node.sync` | N | `synced` | `syncing` | — | `unavailable` | время в `syncing` без порога, вопрос 10.4 |
| `node.peers` | N | `connected > 0` | `0` | — | `unavailable` | минимум 1 предложен как очевидный; иной порог — владелец |
| `node.ports` | N | 16610, 16611, 17610 в LISTEN у процесса узла | — | порт не слушается при `running` | `/proc/net/tcp` не читается | `NODE_PORTS`, `install.rs:38` |
| `node.disk` | N | ≥ warn | < warn | < 2 GiB | `statvfs` не удался | fail = `MIN_DATA_BYTES` (`install.rs:39`); warn — владелец, вопрос 10.5 |
| `node.binary` | N | `matches_record` | — | бинарник не совпадает с записью | без root | `install.rs:750-758` |
| `node.update` | N | обновления нет | `install.update` в процессе или прерван | — | запись не читается | `install.rs:144-155` |
| `host.clock` | N, S | `NTPSynchronized=yes` | `no` | — | `timedatectl` недоступен | `timedatectl show -p NTPSynchronized --value`; порог дрейфа — владелец, вопрос 10.6 |
| `bridge.unit` | B | `running` | — | `fault`, `stopped` при настроенном Bridge | — | `bridge.rs:517-554` |
| `bridge.binary` | B | `current` | `restart_required`, `next_start_unverified` | `unverified` | без root | `bridge.rs:326-364` |
| `bridge.stratum` | B | `listening` | — | не слушает при synced узле | `null` | `bridge.rs:539-543`; до синхронизации узла это не ошибка (`bridge.rs:550-551`) |
| `bridge.workers` | B | `activeWorkers > 0` | `0` | — | `stats` недоступны | порог `lastSeen` — владелец, вопрос 10.7 |
| `services.processes` | S | все четыре `running` | — | `stopped`, `unverified` | отчёт не получен за дедлайн | `ops.sh:176-191` |
| `services.ready` | S | `/ready` ready | — | `not_ready`: в причину идёт конкретный `checks.*` | нет ответа | `ready.go:141-276` |
| `services.chain` | S | `chain` и `node_chain` ok | — | `wrong_chain` | `unknown`, `unverified` | `ready.go:174-196` |
| `services.lag` | S | `freshness: ok` | — | `stale` (> 600 DAA) | `unknown` | `READY_MAX_DAA_LAG`, `config.go:96`; warn ниже 600 не вводится без решения владельца |
| `services.schema` | S | `ok` | — | `outdated`, `newer_than_supported` | БД недоступна | `ready.go:154-161` |
| `services.socket` | S | handshake и `/ready` 200 | — | иначе | нет ответа | `pilot.sh:301-307` |
| `services.explorer` | S | `GET /` 200 | — | иначе | нет ответа | `pilot.sh:308-310` |
| `services.disk` | S | ≥ warn | < warn | < fail | нет данных | `statvfs` для `$QASPA_HOME`, `backups`, `logs`; пороги — владелец, вопрос 10.5 |
| `services.bundle_resident` | S | нет процессов из бандла | есть | — | — | `pilot.sh:251-254` |

**Чего нет в каталоге намеренно:**
- «Ожидаемая» версия бандла: источника нет. Первый этап проверяет только «запущено то, что записано». Вопрос 10.8.
- Журналы: `doctor` не печатает строки журнала, потому что в них может оказаться что угодно (раздел 5). Для журнала
  `next_action` отсылает к `qaspa-operator journal`.

## 4. Тексты «следующего действия»

- **Одно место:** таблица `operator/helper/src/doctor/catalog.rs`. Для каждого `id` и статуса там хранятся шаблон
  `reason`, текст `next_action` и якорь в документации.
- **Cockpit** показывает `next_action` из JSON и своих текстов для проверок `doctor` не заводит.
- **Существующие тексты страницы** (`recoveryText`, `runningBinaryText`, `qaspa.js:366-467`) этот план не переносит:
  это экран обновления, а не диагностика. Чтобы не было двух копий одного совета, тексты `doctor` по тем же ситуациям
  (прерванное обновление, `restart_required`) ссылаются на тот же раздел RUNBOOK, а не пересказывают его. Перенос
  текстов страницы в каталог — отдельная задача, вопрос 10.9.
- **Язык** — английский, как у остальных сообщений хелпера и страницы.
- **Тест** проверяет, что у каждого не-`ok` статуса каждого `id` есть непустой `next_action` и существующий якорь.

## 5. Модель безопасности

- **Права.** `doctor` работает без root. Под root (Cockpit вызывает с `superuser: "try"`, `qaspa.js:523`) становятся
  доступны `node.binary` и `bridge.binary`; без root они `unavailable` с причиной «needs administrative access». Ничего
  не создаётся и не пишется: замок `<state_dir>/lock` открывается только на чтение, как в `status` (`main.rs:465-473`).
  Память для `node.restarts` (вопрос 10.3), если её примут, станет единственной записью, и тогда только в `state_dir`.
- **Что не читается никогда:** кошелёк, `services.env` (в нём учётные данные БД), содержимое журналов. `pilot.sh status
  --json` загружает `services.env` в своё окружение, как и сейчас (`pilot.sh:255`), но в отчёт его значения не попадают.
- **Редакция.** Любой URL в выводе проходит через удаление `userinfo` (по образцу `preflight.redact`,
  `preflight.py:45-51`). Адреса выплат Bridge в `observation` остаются, как и в `status` (`operator/README.md:279`):
  они публичны и уже показываются страницей.
- **Тест на секреты.** В фикстуре в `services.env`, `node.env` и в DTO Bridge кладутся маркеры-секреты. Проверяется,
  что ни одного маркера нет ни в JSON, ни в `--text`, ни в stderr.
- **Дедлайны.** Общий дедлайн `doctor` — 20 с (предложение). Каждый внешний вызов (`systemctl`, `timedatectl`,
  хеширование `/proc/<pid>/exe`, `pilot.sh status --json`) получает свой таймаут внутри общего. Проверка, не уложившаяся
  в дедлайн, получает `unavailable: deadline`, команда не зависает. Попутно таймаут получают `systemctl show` и
  `journalctl` в `observe.rs:64, 263`: сейчас `status` может повиснуть на зависшем systemd. Это небольшое изменение
  поведения `status`, оно выносится отдельным коммитом с тестом.

## 6. Тест-план

**Модульные тесты судьи** (`cargo nextest`, `ci.yaml`, на каждом PR):
- таблица фикстур: для каждого `id` случаи ok, warn (если есть), fail и unavailable;
- **свойство «неизвестное не `ok`»:** для каждой фикстуры `ok` по очереди заменяется на `unavailable` или `null` каждое
  поле, от которого зависит проверка; ни одна проверка не должна при этом остаться `ok`, а вердикт не должен стать
  `ok`. Перебор полей формируется из списка зависимостей проверки в каталоге, а не вручную;
- вердикт и код выхода для смесей статусов;
- полнота каталога (раздел 4).

**Сценарии поломок из задания:**

| Сценарий | Ожидаемо | Где |
|---|---|---|
| Узел не синхронизирован | `node.sync` warn | модульный (фикстура) + fit |
| Чужая цепь | `node.identity` fail | fit `contract_checks.sh` уже поднимает simnet-узел (`operator/fit/contract_checks.sh:186-208`) |
| Диск почти полон | `node.disk` warn/fail | модульный; в fit через небольшой loop-раздел для appdir |
| Индексер отстаёт | `services.lag` fail | `pilot_rehearse.sh`: остановить индексер, намайнить больше 600 DAA |
| `kill -9` узла | `node.unit`/`node.restarts`; затем `services.ready` | `pilot_rehearse.sh:208-219` уже убивает процессы, добавить вызов `doctor` и проверку вердикта |
| Остановленный Bridge | `bridge.unit` fail | fit `bridge_checks.sh` |
| Секреты в выводе | маркеров нет | модульный + `pilot_rehearse.sh` |
| Зависший источник | `unavailable: deadline`, общее время ≤ дедлайна | модульный с заглушкой `systemctl`, которая спит |

**CI:**
- **`operator-fit.yml` сейчас запускается только вручную и при push в `feat/operator-onboarding`**
  (`operator-fit.yml:8-24`), поэтому PR он не защищает. Предложение: добавить его запуск на PR с изменениями в
  `operator/**`. Это дорогая VM-работа, вопрос 10.10.
- `pilot_rehearse.sh` сейчас не проверяет `STATUS=OK` (`pilot_rehearse.sh:62-69`). Добавляется проверка вердикта
  `doctor` в местах, где состояние известно: после старта — `ok`, после `kill -9` — `fail`, после рестарта — `ok`.
- **Только на нативном x86_64:** fit (systemd, Cockpit, реальная VM) и бандл сервисов. Модульные тесты судьи
  платформонезависимы. Arm64-прогоны квалификацией не считаются (`OPERATOR_ONBOARDING_GOAL.md:168`).

**Ручная приёмка из задания:** прогон на чистой VM по опубликованной инструкции человеком, который не писал код.
Это NOT RUN до назначения исполнителя.

## 7. Этапы и PR

| Этап | Содержание | Строк (оценка) |
|---|---|---|
| D0 | Таймауты для `systemctl`/`journalctl` в `observe.rs` отдельным коммитом. Каркас `doctor`: схема `doctor.v1`, судья, каталог, коды выхода, `--text`, дедлайн. Проверки узла: `node.*`, `host.clock`. Тесты судьи и свойство «неизвестное не ok». | 600-800 |
| D1 | Bridge и майнеры: `bridge.*`. Сценарии в fit. | 200-350 |
| D2 | Сервисы: `pilot.sh status --json` с общим дедлайном, текстовый вывод из него, `services.*` в `doctor`, раздел `services` в конфиге хелпера, проверки в `pilot_rehearse.sh`. | 400-650 |
| D3 | Cockpit: кнопка «Diagnose», вывод проверок и `next_action` из JSON. RUNBOOK, README, STATUS.md. | 200-300 |

Итого 1400-2100 строк, внутри оценки задания. Каждый этап принимается отдельно. D0 полезен и без остальных.

## 8. Совместимость и документация

- `status.v1`, его поля и код выхода 0 не меняются. Cockpit продолжает работать без изменений до D3. Единственное
  поведенческое изменение `status` — таймауты на `systemctl` и `journalctl` (D0).
- `pilot.sh status` без `--json` печатает то же, что сейчас: последняя строка `STATUS=OK|DEGRADED` и коды выхода 0/1/2
  сохраняются (`PILOT.md:75-76`).
- Документы: `operator/README.md` (таблица команд, коды выхода `doctor`), `operator/RUNBOOK.md` §6 (таблица диагностики
  начинается с `doctor`), `services/release-bundle/PILOT.md` (`status --json`), `docs/product/STATUS.md` (сейчас не
  упоминает ни хелпер, ни диагностику). Evidence: отчёт fit с вердиктами по сценариям.

## 9. Риски

- **Ложное `ok`.** Закрывается чистым судьёй и тестом свойства из раздела 6. Каждая новая проверка обязана
  объявить свои поля-зависимости, иначе тест полноты каталога падает.
- **Расхождение с `status` и `pilot.sh status`.** Наблюдение одно, судья читает его и не ходит за данными сам.
  Сервисы видятся только через `pilot.sh status --json`.
- **Рост в мониторинг.** Нет демона, истории, алертов. Единственное возможное состояние — счётчик перезапусков
  (вопрос 10.3).
- **Пороги, придуманные исполнителем.** Не вводятся: всё, чего нет в коде, вынесено в раздел 10.

## 10. Вопросы владельцу

1. Сервисы в `doctor` через `pilot.sh status --json` (рекомендуется, один источник). Или `doctor` сам читает `/ready` и
   pid-файлы?
2. Коды выхода `doctor`: 0 / 10 / 11 вместо занятых 1-6. Подходит?
3. `node.restarts`: хранить последнее увиденное `NRestarts` в `state_dir`? Это единственная запись `doctor`. Если нет,
   то только `warn` при `NRestarts>0` с подписью «с момента запуска unit».
4. Сколько `syncing` считать нормой перед `warn`, и нужен ли такой порог вообще?
5. Пороги места на диске: warn для appdir (fail = 2 GiB из install); warn и fail для `$QASPA_HOME`, `backups`, `logs`.
6. Часы: достаточно `NTPSynchronized`, или нужен порог дрейфа, и против какого источника?
7. Майнеры: порог `lastSeen` для воркеров Bridge. Программные майнеры пилота видит только `testnet/pilot/pilot.py`
   (C/N). Включать ли их, и через какой интерфейс C/N?
8. «Ожидаемая» версия бандла и узла: откуда её брать (опубликованный манифест, запись install, ничего)? До решения
   проверяется только «запущено записанное».
9. Переносить ли существующие тексты Cockpit (`qaspa.js:366-467`) в каталог `doctor` отдельной задачей?
10. Запускать `operator-fit.yml` на PR с изменениями `operator/**`? Сейчас fit не защищает ни один PR.
11. Одноузловая раскладка сервисов (`RUNBOOK.md`, без `pilot.env`) в первой версии: поддерживать или явно
    отказывать с причиной? По умолчанию предлагается отказ.
