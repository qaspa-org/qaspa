# Spike: real wallet-core in Electron via napi-rs (Linux x86_64)

Status: research evidence from a spike/design agent, not an owner decision. Date: 20 Dec 2026. Source revision: master 2e192a382 unless stated.

---

# Spike: существующий Rust wallet-core в Electron main через napi-rs (2026-12-20)

Метки: [Ф] проверено прогоном, [М] мнение, [Н] не проверено. База: origin/master 2e192a382. Репозиторий Qaspa (рабочее дерево, gate, консенсус, D05, форматы) не менялся, коммитов и записей в GitHub нет.

## 0. Вердикт
**Доказано [Ф]: тезис подтверждён для Linux x86_64.** Существующие `Wallet::pq_*` (wallet/core) встраиваются в Electron main (Electron 45.8.2, Node 24.24.0, ABI 150) через napi-rs без второго платёжного движка. Вся логика (выбор UTXO, change, комиссия, подпись ML-DSA, журнал, reconcile/resume) исполняется в Rust-ядре, фасад ~250 строк только сериализует JSON. Happy path и kill -9 в трёх точках журнала (Preparing, Signed, Submitting) прошли и в plain Node, и в Electron main под xvfb: без двойной траты, входы удержаны/освобождены корректно. Блокеров для Linux x86_64 нет; есть 5 недоделок/подводных камней (п.5-6).

## 1. Что собрано
- Spike-crate `spike/napi-wallet` (`qaspa-napi-spike`, cdylib, napi 3.17 + napi-derive 3, napi-build 2) добавлен path-member в worktree (правка корневого Cargo.toml только в worktree). Локально: `/Volumes/Transcend/spike-napi-20261220/wt` (git worktree detached на origin/master; регистрация в .git/worktrees основного репо - единственный след), скрипты `/Volumes/Transcend/spike-napi-20261220/scripts`. Linux: `/srv/workers/spike-napi-20261220` (workers-fsn1-01; wt/, target/ 2.3G, cargo-home 883M, run/, electron/). Toolchain: Rust 1.93.0 из pilot rustup (read-only использование), свой CARGO_HOME/TARGET_DIR.
- Фасад (JSON-строки, суммы строками): `start(url, network)`, `stop()`, `open_wallet(name)`, `balance()`, `new_address(op)`, `payout_address()`, `send(dest, amount, max_fee)`, `list_operations()`, `operation(id, reconcile)`, `resume(id)`, `cancel(id)` + spike-setup `create_wallet_with_keys`, `extend_keys`.
- Рантайм: фасад владеет своим `tokio::Runtime` (2 воркера, поток `qaspa-core`), создаёт его в `start`, все вызовы wallet-core идут через `rt.spawn` (не на runtime napi), `stop` делает close -> wallet.stop/disconnect с таймаутом 5 с на шаг -> `Runtime::shutdown_timeout(5s)` в отдельном потоке. Повторный `start` после `stop` в одном процессе (reopen) работает [Ф].
- Секрет: читается внутри Rust из файла/env (`QASPA_SPIKE_SECRET_FILE`), в JS не передаётся. Это спайковый шорткат; в продакшене секрет приходит из ОС-хранилища/ввода пользователя, поэтому тезис "секрет не проходит через JS" надо решать так: handle-дизайн. `unlock(profile)` в Rust сам запрашивает у ОС (Electron safeStorage/keychain недоступны из Rust напрямую; варианты: (a) main читает из safeStorage и один раз передаёт `Buffer` в `unlock`, Rust копирует в zeroize-память и возвращает непрозрачный `handle` (u64/External), Buffer затирается; (b) Rust использует keyring-crate; (c) пароль вводится в нативном диалоге без JS). Дальше все методы принимают только handle; `lock(handle)` затирает секрет. Для (a) секрет кратко живёт в JS-куче: честное ослабление, не "никогда". [М]

## 2. Контролируемая сеть
Нашлось `kaspad --pq-devnet --utxoindex --enable-unsynced-mining --nologfiles --disable-upnp --nodnsseed --appdir --rpclisten --rpclisten-borsh --listen` + `miner-agent --node-url grpc://... --payout-address ... --threads 2 --target-bps 1` (так же делает wallet/e2e/run.sh; там Docker+CLI, я его не использовал). Свой узел на портах 26910/27910/26911 (appdir run/node), отдельный от пилота; маинер платил на payout-адрес spike-кошелька A (100 с -> 99 coinbase по 44 QASPA, coinbase_maturity 10), затем на кошелёк B (получатель, он же приёмник блоков для подтверждений). Только devnet-деньги. Узел после прогона остановлен (по exe-пути).
Примечание: до первых блоков `pq_balance` падает "the connected node is not synced" (ожидаемо).

## 3. Результаты
Happy path (plain Node): open, balance, address, send (1 вход 44 QASPA, комиссия 15 940 sompi, change сохранён), reconcile -> mempool `submitted`, после майнинга `accepted` [Ф].
kill -9 (счётчик клиентских запросов через TCP-прокси, держит N-й запрос после старта send; номера чанков: 1-5 до подписи, 6 первый запрос после попытки подписи, 7-8 verify/dag info, 9 = submit_transaction 4017 байт):
| точка | состояние журнала после рестарта | входы | recover (reconcile+resume) | итог |
|---|---|---|---|---|
| чанк 5 и 6 (сканирование в prepare, до подписи) | `preparing`, attempts 0 | не зарезервированы | resume готовит заново и отправляет | accepted, 1 раз |
| чанк 7 и 8 (после подписи, до маркера) | `signed`, txid уже есть | зарезервированы (баланс показывает reserved) | resume отправляет ТЕ ЖЕ подписанные байты (txid совпал) | accepted, 1 раз |
| чанк 9 (submit удержан) | `submitting`, attempts 1 | зарезервированы | resume attempts=2, тот же txid | accepted, 1 раз |
Те же 3 точки в Electron main (xvfb, `--no-sandbox`): те же результаты. Сводка получателя B: 10 платежей (в т.ч. 7 с kill) = 10 разных сумм по одному UTXO каждая, сумма 95 QASPA ровно как отправлено; повторных трат нет; после майнинга reserved_utxos пусты. После kill -9 Electron осиротевших процессов не осталось. Не проверено [Н]: потерянный ответ при дошедшей транзакции (drop-reply из hold_proxy.py), kill во время записи файла кошелька, параллельный второй процесс на том же профиле, reorg.

## 4. Метрики
- Сборка: холодная, 20 ядер, `-j 12`, release: deps+spike ~1м25с до первой компиляционной ошибки + инкремент ~1-2 мин; kaspad+miner-agent поверх общего target 3м14с (34 мин CPU). Инкрементальная пересборка addon после правок ~40-60 с.
- Размер `.node`: 19.9 MB (release, debug=0; `strip` почти не меняет, 19.9 MB). Тяжело из-за wasm32-sdk default features и всего зависимого графа [М: можно урезать `default-features = false` у wallet-core, не пробовал].
- Старт процесса + open + balance + stop: ~0.2 с на локальном узле.

## 5. Подводные камни async/runtime [Ф, кроме оговорённого]
1. `Wallet::stop()` зависает недетерминированно: 25-50% вызовов не завершаются за 5 с (порядок stop/disconnect не влияет: 3/12 и 6/12). Гипотеза [Н]: `task_ctl.signal(())` ждёт ответа задачи UtxoProcessor, которая застряла (handle_connect/sync_proc.stop), wallet/core/src/utxo/processor.rs:1137, wallet/mod.rs:2403. Обход: таймаут + `shutdown_timeout` + новый `Wallet` при reopen. Без таймаута процесс висел до 120 с.
2. Имя `Error` в `napi::bindgen_prelude::*` конфликтует с `kaspa_wallet_core::error::Error` (ловится компилятором).
3. Runtime нельзя дропнуть внутри async-контекста (паника): drop в отдельном потоке.
4. wallet-core при создании ждёт tokio-контекст (KaspaRpcClient/utxo processor спавнят задачи) - создание делается внутри `rt.spawn`.
5. Вывод ошибок: napi `Error::from_reason(to_string)` теряет тип; нужен код ошибки.
6. Электрон: нужен `--no-sandbox` на этом хосте (chrome-sandbox без suid), dbus-шум в stderr; N-API ABI-стабилен, пересборка под Electron не понадобилась (Electron 45/Node 24 загрузил addon, собранный cargo, без electron-rebuild).
7. Рабочая папка кошелька: LocalStore берёт домашнюю директорию (`HOME`) / `default_storage_folder`; `set_default_storage_folder` помечена `unsafe`, спайк изолировался через HOME на процесс. В Electron нужен явный путь в `userData`.

## 6. Что нужно менять в wallet-core (список, не применялось)
1. **Разрезать `pq_send` на prepare/sign/submit**: сейчас intent -> Preparing -> выбор+подпись -> Signed -> Submitting в одном вызове (payments.rs:882, 1010-1135); показать пользователю итоговую комиссию/change до подписи невозможно; фасад `prepare_payment` в спайке не реализуем без этого (документировано). ~150-250 строк.
2. Исправить/объяснить зависание `Wallet::stop()` (см. 5.1), сделать stop детерминированным.
3. Точки отказа для тестов: хук/`cfg(test)` fault-injection в журнале (сейчас kill ловился только внешним TCP-прокси по счётчику запросов - хрупко).
4. Типизированные ошибки (код + данные) вместо строк; сериализуемые `PaymentOperation`/`PqBalance` (serde) вместо ручного JSON в фасаде.
5. API для лимитов ключей: change-ключ одноразовый, один на операцию. 4 change-ключа в первой партии кончились на 5-й отправке ("No covered Change payment key is available: generate a new batch and verify its backup"). Для клиента нужно: показ остатка ключей, предупреждение, авто-партия + бэкап/custody в UI-потоке.
6. Возможность открыть кошелёк по handle без передачи `&Secret` в каждый метод (держать расшифрованную сессию с zeroize), либо принять обёртку на стороне фасада.
7. Прогресс/события вместо поллинга (`pq_watch` принимает FnMut, нужен threadsafe-callback в napi).
8. Урезание default features (wasm32-sdk) для native-addon; размер 19.9 MB.

## 7. Точные блокеры
- Для Linux x86_64 desktop: нет. Всё работает на существующем API.
- Для macOS/Windows/Linux arm64 Electron: platform gate `require_signing_platform()` (crypto/mldsa/src/payment.rs:88) - спайк на Mac не запускался и не может подписывать.
- Для UX подтверждения комиссии: нужен разрез prepare/sign (п.6.1), иначе первое показание суммы комиссии = уже подписанная транзакция.
- Для продакшен-секрета: решение по handle/safeStorage (п.1) - требует решения владельца.
- Уровень 44 -> 87 (константы консенсуса, формат commitment) повлияет на фасад только если типы уровня протекут в JSON; фасад ничего не хардкодит.

## 8. Файлы
Rust: `/Volumes/Transcend/spike-napi-20261220/wt/spike/napi-wallet/src/lib.rs` (253 строк), Cargo.toml там же. Скрипты: `/Volumes/Transcend/spike-napi-20261220/scripts/{worker.cjs,main.cjs,harness.cjs,proxy.cjs,scen.sh,summ.py}`. Копия на хосте: `/srv/workers/spike-napi-20261220/{wt,scripts,run}`.

---
# Дополнение 2026-12-20 (follow-up владельца): stop-hang, sandbox, renderer, full_hash, lost-reply, параллельный процесс, kill при записи

Все прогоны на devnet, свой узел/майнер (остановлены), репозиторий Qaspa не менялся. Патч wallet-core (трассировка + фикс) только в spike-worktree: `/Volumes/Transcend/spike-napi-20261220/wallet-core-trace-and-fix.diff` (90 строк; в репо не применялся).

## A. Корень зависания Wallet::stop() [Ф]
Корень: **два таска делят один приёмник stop-запроса**. `Wallet::start_task` (wallet/core/src/wallet/mod.rs ~2319-2398) спавнит (1) `DelegationExpiryWatcher`-таск и (2) основной таск кошелька; оба слушают `task_ctl_receiver.clone()` (один и тот же `async_channel` с `oneshot()`, то есть конкурирующие потребители). `Wallet::stop()` -> `stop_task()` -> `task_ctl.signal(())` отправляет ОДИН запрос и ждёт ответа (workflow-core `DuplexChannel::signal`: send + `response.recv().await`). Запрос достаётся случайному из двух. Если его забрал watcher, он делает `break`, а основной таск не получает запрос, никогда не шлёт ответ, и `signal` ждёт вечно.
Доказательство: инструментировал stop-путь (TRACE за `QASPA_SPIKE_DEBUG`). UtxoProcessor-часть (sync_proc.stop, signal, handle_disconnect: guard/unregister/notify/cleanup, stop response) завершается ВСЕГДА; wRPC-клиент и event-pipeline не виноваты. В 8 прогонах: 3 зависания и 5 успехов, и строка `wallet.task: sending stop response` присутствует ровно в успешных прогонах (корреляция 8/8). Вероятность ~50% (в оригинальных выборках 3/12, 6/12 = 25-50%). Побочно: в успешном исходе watcher-таск остаётся жить (утечка таска до закрытия multiplexer).
Фикс (проверен в worktree): watcher не слушает stop-запрос, а завершается, когда основной таск дропает свой конец `watcher_alive` (`async_channel::bounded::<()>(1)`; ~6 строк в start_task). 40/40 прогонов stop без таймаутов (до фикса ~50% висело). Предложение для PR: этот фикс + (опц.) возвращать из `Wallet::stop` ошибку по таймауту вместо вечного await; тест "start/stop 100 раз". [М] Правильнее вообще заменить `signal` на отдельные каналы на каждый таск.

Reopen после stop с таймаутом (старый addon, 10 циклов start/open/balance/stop в одном процессе, 5 из 10 stop завершились по таймауту 5 с): число потоков (27) и FD (25) не растут между циклами, баланс одинаков, профиль открывается повторно, файловая блокировка (`wa.wallet.lock`) освобождена. Tokio: async-таски дропаются при `shutdown_timeout`, продолжиться могут только `spawn_blocking`-задачи; в wallet-core не нашёл блокирующих задач в этом пути [Н: не искал полностью]. Утечек потоков/FD/локов не обнаружено; утечка = лишь живой watcher-таск в успешном stop, который умирает вместе с рантаймом.

## B. Electron с включённым sandbox [Ф]
Ubuntu 24.04.5: `kernel.apparmor_restrict_unprivileged_userns=1` (userns-песочница запрещена для неподписанного бинаря), chrome-sandbox из npm без setuid. Без `--no-sandbox` Electron падает: "SUID sandbox helper binary ... not configured correctly" (с `--disable-setuid-sandbox`: "No usable sandbox"). Что нужно: (a) `sudo chown root:root chrome-sandbox && sudo chmod 4755 chrome-sandbox` (я сделал только для своей копии), после этого Electron 45.8.2 стартует с песочницей, addon грузится и работает; ИЛИ (b) AppArmor-профиль, разрешающий userns для установленного бинаря (системная настройка, не делал); для .deb/rpm пакетов chrome-sandbox ставится setuid-root инсталлятором, AppImage на Ubuntu 24.04 без профиля не заработает. Важно: песочница Chromium защищает renderer/utility-процессы; main-процесс (с addon и ключами) не в песочнице никогда, граница = IPC (см. C). Побочно: падения Electron пишут core dump на `/` (apport, /var/lib/apport/coredump).

## C. Реальный renderer: BrowserWindow -> IPC -> main -> napi [Ф]
`scripts/ui-main.cjs`, `scripts/ui/{index.html,renderer.js,preload.cjs}`: окно с `contextIsolation:true, sandbox:true, nodeIntegration:false`, CSP `default-src 'none'; script-src 'self'`, preload экспонирует только `requestPayment`/`confirmPayment` (без generic invoke, без секретов, без addon), `setWindowOpenHandler` deny, навигация запрещена.
Поток: renderer `requestPayment(intent)` -> main выдаёт одноразовый token и сводку (получатель, сумма, потолок комиссии, spendable; точной комиссии нет: pq_send не разрезан); renderer показывает; `confirmPayment(token)` только запускает нативный `dialog.showMessageBox`, текст которого строится в main из СОХРАНЁННОГО в main интента (renderer не передаёт ни сумму, ни адрес при подтверждении); только `response==0` вызывает `addon.send`. 
Валидация отправителя в каждом handler: `e.sender === win.webContents && e.senderFrame.parent === null && e.senderFrame.url === file://.../index.html`; токен привязан к webContents.id, одноразовый.
Результаты: в renderer `require/process/ipcRenderer` = undefined, экспортировано 2 метода; неверный токен отклонён; второе окно (data: URL, тот же preload) и запрос, и кражу токена -> "untrusted sender"; до подтверждения операций не прибавилось (10 -> 10); deny -> `sent:false`, операций нет; повтор использованного токена отклонён; approve -> операция `submitted`, +1 операция; replay после отправки отклонён. Нативный диалог под xvfb кликнуть некому: в тесте стоит тест-шов `QASPA_TEST_DIALOG=approve|deny` (в продакшене его быть не должно; диалог не проверялся вживую). Ограничение: скомпрометированный renderer может сам запросить и вызвать confirm, т.е. вызвать диалог; защита только в том, что человек читает диалог, собранный в main. Не проверено [Н]: UI-клики реальной мышью, Playwright `_electron`, фокус-кража диалога.

## D. full_hash и байты подписанной транзакции [Ф]
Фасад отдаёт `full_hash` в каждой операции и `signed_tx(id)` (txid, full_hash, сериализованная tx hex). Сравнение до краша и после resume (kill на `submitting` и `signed`): `full_hash` и sha256 сериализованной подписанной tx идентичны (напр. op-12: ac78227c.../a150a786..., op-13: 5c3bcd4b.../1964d12e... до и после). На проводе: перехватил submit-кадр (размаскированный WebSocket-payload 4009 B) первой попытки и повторной после рестарта: различаются 8 байт в смещениях 1-8 (id запроса borsh), остальные 4001 байт (вся транзакция с witness) идентичны. Вывод: resume отправляет ровно оригинальные подписанные байты, повторного подписания нет (ML-DSA недетерминирован, поэтому совпадение full_hash = доказательство). Ограничение: сравнивает мой внешний код; в wallet-core проверка есть неявно (подписанные байты хранятся и переотправляются), явного assert "full_hash совпал" на resume я не нашёл [Н].

## E. Потерянный ответ [Ф]
Прокси пересылает submit-кадр ноде, затем рвёт канал и kill -9 клиента (режим fwd). После рестарта: состояние `submitting` (маркер), resume повторно шлёт те же байты, нода отвечает отказом "Rejected transaction ... (уже в mempool)", resume возвращает ошибку "was not confirmed by the node ... it stays pending", но операция остаётся pending и после майнинга reconcile даёт `accepted`, attempts=2, двойной траты нет (получатель получил сумму 1 раз). Замечание по API: resume для tx, уже находящейся в mempool, должен сам делать reconcile и возвращать Submitted без ошибки; сейчас клиент видит ошибку при успешном исходе (тот же эффект для каждой пере-resume `submitted` операции). Предложение: в pq_submit при отказе "already in mempool/known" приводить к Submitted.

## F. Параллельный процесс и kill при записи кошелька [Ф]
- Второй процесс на том же профиле при живом первом: отказ "Wallet profile is in use by another writer: .../wa.wallet.lock", данные первого не затронуты. Файл блокировки после kill -9 не мешает (рестарты проходили).
- kill -9 внутри окна атомарной записи (существует `wa.wallet.<nonce>.tmp`: tmp+fsync+rename, wallet.rs ~119-160): удалось попасть в 1-4-ю запись send. K=1: новой операции нет (старый файл целиком); K=2: `preparing`; K=3: `signed`; K=4: `submitting`; каждый раз recover продолжает без двойной траты. Итог по всему спайку: 23 операции A = 23 платежа B = 400 QASPA, дубликатов 0, все `accepted`. Не удалось: убить между rename и fsync каталога (нет strace/fault-injection на хосте, ставить системные пакеты не стал), симуляция сбоя диска/частичной записи. Замечание: после kill остаётся `wa.wallet.<nonce>.tmp` (копия зашифрованного файла); open/recover его не удалял (1 файл) - предложение: чистить `.tmp` при open.

## G. Не выполнено/не проверено
Реальный клик по нативному диалогу и Playwright `_electron`; AppArmor-профиль для userns (только setuid-вариант); kill между rename и fsync каталога; reorg; блокирующие задачи tokio полностью не просканированы; перенос фикса stop в отдельный PR/тест не делал (по условию).

## H. Что осталось на хосте workers-fsn1-01
Только `/srv/workers/spike-napi-20261220` (target 2.3G, cargo-home 883M, electron 290M, wt 54M, run 62M с devnet-данными и тестовыми кошельками, scripts). Мои процессы (kaspad, miner-agent, electron, node) остановлены, порты 26910/26911/27910/27920/27921 свободны. Единственное системное изменение: `chrome-sandbox` внутри моей папки electron стал root:root 4755 (sudo). Старые core-файлы Electron: `/var/lib/apport/coredump` (создаётся системой при падениях Electron без sandbox; мои уже чистые запуски их не пишут). Локально: `/Volumes/Transcend/spike-napi-20261220` (wt, scripts, diff) и запись git worktree в основном репозитории.
