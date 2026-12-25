# Spike: wallet-core on iOS/Android via UniFFI

Status: research evidence from a spike agent, not an owner decision. Date: 20 Dec 2026. Source revision: master 2e192a382. iOS simulator and Android emulator only, no physical devices.

---

# Spike: wallet-core через Expo Modules + классический UniFFI (2026-12-20), ЧАСТИЧНО

Статус: шаги 1-2 выполнены, шаг 3 (запуск в симуляторе/эмуляторе, скриншоты) НЕ завершён: главный диск Mac стал 100% полным (363 MiB -> 0), tooling перестал запускать команды. Всё ниже, что не помечено "проверено", не проверено.

Worktree: /Volumes/Transcend/qaspa-spike-r2/spike-uniffi/repo (detached origin/master 2e192a382; Cargo.toml/Cargo.lock/crypto/hashes/build.rs изменены ТОЛЬКО там). Крейт: repo/spike/qwallet-ffi (lib.rs ~190 строк). Expo-модуль: /Volumes/Transcend/qaspa-spike-r2/spike-shell/apps/app/modules/qwallet (app/index.tsx заменён, оригинал в spike-uniffi/index.tsx.orig). Логи: spike-uniffi/logs.

## 1. Фасад (проверено: компилируется)
UniFFI 0.33.0 (stable, proc-macros, bindgen swift+kotlin), tokio-рантайм через `async_runtime="tokio"`. `QWallet` (uniffi::Object, opaque handle): open_or_create(name,password) (пароль уходит в Rust один раз, хранится как Secret внутри), connect(url), balance, new_address(op), key_count, list_operations, generate_keys, send -> прямые вызовы Wallet::pq_*; 0 платёжной логики в фасаде. Типизированный WalletError (UnsupportedPlatform, WrongPassword, NotConnected, ConnectFailed, InvalidInput, InsufficientFunds, Storage, Other) -> Exception/CodedException с кодом ERR_* в Swift/Kotlin.
Находки по контракту:
- Gate не доходит до pq_send без ключей: ключи создаёт pq_generate_keys -> PaymentKey::generate, он уже закрыт gate. На iOS/Android/macOS нельзя создать ни одного ключа, значит new_address/send недостижимы; чистая ошибка будет на generate_keys. Дальше gate в pq_send виден только при наличии ключей с UTXO (сначала pq_balance требует ноду).
- wallet-core сплющивает MlDsaError в Error::Custom(String): тип ошибки gate определяется только по тексту сообщения ("PQ payment signing requires the native Linux x86_64..."). Нужен типизированный вариант в wallet-core.
- Хранилище: `set_default_storage_folder` = process-global `static mut`, один раз до любого вызова => один профиль-каталог на процесс (в фасаде OnceLock).
- Метод `close` конфликтует с Kotlin AutoCloseable.close() (Conflicting overloads); переименован в `shutdown`.

## 2. Кросс-компиляция wallet-core (default-features=false, + wRPC client + LocalStore), rustc 1.97.1, release thin-LTO/strip=true профиль репозитория, холодный кэш на медленном Transcend (4.5 MB/s, цифры завышены)
| цель | результат | время | размер |
|---|---|---|---|
| aarch64-apple-ios-sim | OK | 46 мин (холодно); инкрем. пересборка фасада 7 мин | .a 270 МБ (статик, до линковки), .dylib 16.2 МБ stripped |
| aarch64-apple-ios | OK | 18 мин | .a 270 МБ, .dylib 16.2 МБ |
| aarch64-linux-android (NDK 27.1, api24) | OK | 31 мин | .so 17.8 МБ stripped |
| x86_64-linux-android | FAIL без правки; OK с одной строкой | 3.5 мин до отказа; 26 мин после правки | .so 19.3 МБ |
Блокер x86_64-android (единственный): crypto/hashes/build.rs `"linux" =>` -> `"linux" | "android" =>` (1 строка, применена только в worktree).
Блокеров по C-зависимостям НЕТ: secp256k1-sys, ring, blake/keccak собираются Apple clang и NDK clang; tokio rt-multi-thread, getrandom (apple-other / linux_android), std::fs пути, wRPC WebSocket client (TLS) компилируются без правок. Рантайм-проверка TLS/WebSocket не делалась. Замечание: default-features (wasm32-sdk) на мобильные цели НЕ проверялись; default=false достаточно. Граф тащит wasm-bindgen/js-sys/web-sys/indexed_db_futures (мёртвый груз, ~часть 16-18 МБ). bindgen работает по stripped .dylib (метаданные UniFFI сохраняются при strip=true).
Один раз rustc 1.97.1 упал ICE на aarch64-android при пересборке (query optimized_mir `console::utils::style`) после правки build.rs; повтор был запущен, результат неизвестен.
ICE и холодные времена: на нормальном SSD ожидаются кратно меньше.

## 3. Expo-модуль: ЗАПУСК ПРОВЕРЕН (iOS sim arm64, Android emulator arm64 API 36, release-сборки)
Скриншоты: /Volumes/Transcend/qaspa-spike-r2/spike-uniffi/shots (ios-1..4, and-1..4). Приложение само прогоняет сценарий при старте; Rust-код один и тот же на обеих платформах.
Результаты (одинаковы на iOS и Android):
- Создание профиля в песочнице: initStorage + open OK (iOS 237 мс, Android 652 мс), wasCreated=true, каталог в app-sandbox (iOS Application Support/qwallet, Android files/qwallet).
- generate_keys: типизированная ошибка code=ERR_UNSUPPORTED_PLATFORM ("PQ payment signing requires the native Linux x86_64 ..."), keyCount остаётся 0. newAddress до этого: ERR_OTHER "No covered Receive payment key". send с невалидным адресом: ERR_INVALID_INPUT (до gate не доходит).
- connect к ws://127.0.0.1:9: ERR_CONNECT_FAILED ("Connection refused", 3-8 мс), без падения; isConnected=false; balance без ноды: ERR_OTHER (RPC "WebSocket is not connected"; типизации нет, надо ConnectionLost/NotConnected).
- Персистентность: после kill (simctl terminate / am force-stop) и повторного запуска wasCreated=false на обеих платформах (профиль и пароль подхвачены). Ключей нет, поэтому сохранность ключей/операций не проверена.
- Background/foreground: iOS процесс тот же (pid 40244 до и после ухода на springboard); Android после HOME и возврата pid тот же (4072). Остановка/убийство ОС в фоне и async-задачи в фоне не проверялись.
- Из прежних данных: UniFFI async-вызовы (connect/balance) работают через tokio на обеих платформах.
Что пришлось исправить в обвязке (не в Rust): iOS: единственный modulemap в hdr/ (xcframework без Headers, убрать HEADER_SEARCH_PATHS, user_target_xcconfig SWIFT_INCLUDE_PATHS для app-таргета, старый XCFrameworkIntermediates с Headers чистить); CocoaPods-скрипт не копирует library-xcframework (нужен .a в XCFrameworkIntermediates вручную или vendored_libraries). Android: R8 в release требует -dontwarn java.awt.** для JNA + keep com.sun.jna.**, uniffi.**. Устаревшие биндинги (Swift/Kotlin) были причиной ложных ошибок после переименования close->shutdown; метаданные UniFFI есть только в dylib, не в stripped Android .so (генерировать из iOS dylib). Подход: скрипт обязан регенерировать биндинги из актуальной сборки.
Размеры: Android release APK 47.4 МБ (arm64 only, включая RN/Hermes, .so 17.8 МБ); iOS .dylib 16.2 МБ.
Не проверено: x86_64 Android в запуске, физические устройства, цепочка с реальной нодой (devnet), watch/callback, обнуление секретов, память/потребление батареи, iOS release на устройстве (только simulator), подпись.

## 4. Архитектурные выводы (рассуждение + код, не измерения)
- Async: UniFFI-async + tokio feature создаёт один глобальный tokio-рантайм на процесс внутри dylib; Swift/Kotlin ждут future без блокировки потока. Wallet::start() поднимает внутренние задачи (utxo processor, rpc client) на этом же рантайме. wallet-core использует workflow-core/async-channel, поэтому колбэки/watch (pq_watch принимает FnMut) в UniFFI нужно оборачивать в callback-interface или опрос; в спайке не сделано.
- Секреты: пароль -> Secret внутри Rust (opaque QWallet), наружу только DTO со строками/числами; seed ключей не экспортируется. Остаточное: пароль проходит через JS-строку при open (нужен ввод напрямую в нативный экран или передача из secure-store нативным кодом); обнуление Secret при drop не проверялось.
- Размер: +16-18 МБ на ABI в приложение (stripped), .a 270 МБ только промежуточный.
- Gate: блокер №1 остаётся; как ошибка проявляется чисто (типизированно), но распознаётся по тексту.

## Что нужно дальше
1. Освободить главный диск (он был 99-100% и сейчас 0: я не удалял чужое, сам не смог проверить кто заполнил; возможно кэши Xcode/Gradle/cargo на внутреннем диске).
2. Допустить xcodebuild ARCHS=arm64, gradle assembleRelease, запустить, снять скриншоты, перезапуск/kill, persist.
3. Типизированная ошибка gate в wallet-core; решение по watch-колбэкам; prepare/sign split.
