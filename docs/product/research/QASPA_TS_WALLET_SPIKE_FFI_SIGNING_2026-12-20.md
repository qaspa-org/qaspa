# Spike: Rust FFI signing for Expo and React Native

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# Spike: ML-DSA Qaspa через UniFFI / uniffi-bindgen-react-native (2026-12-20)

Каталог: `.../scratchpad/spike-ffi/` (qpq-ffi/, gen/, ubrn-probe/). Основное дерево Qaspa не тронуто. Крейт зависит от копии `spike-wasm/repo/crypto/mldsa` (fc86494d8; платформенный гейт в payment.rs снят ТОЛЬКО в копии). Билды лежат на `/Volumes/Transcend/spike-ffi-target*` (внутренний диск был 98-100%).

## Итог
GO на следующий шаг (валидация на реальном устройстве) с оговорками. Крейт собирается под iOS device/sim и Android arm64, работает на Android arm64 эмуляторе и iOS simulator, KAT репозитория проходит на Android. Сгенерированный TS API сохраняет opaque-handle. НЕ проверено: RN/Expo-приложение целиком, реальное устройство, Hermes WebAssembly.

## 1. Окружение
- rustc 1.97.1 (тулчейн симлинком на /Volumes/Transcend). `rustup target add` падал с "Cross-device link" (tmp на внутреннем диске); обошёл временной подменой ~/.rustup/tmp на симлинк на Transcend (затем восстановлено). Установлены для 1.97.1: aarch64-apple-ios, aarch64-apple-ios-sim, aarch64-linux-android, x86_64-linux-android.
- Xcode 26.3, simctl работает.
- Android SDK в ~/Library/Android/sdk пустой (ndk/27.0.12077973 пустая папка, emulator и system image выгружены). Поставил в `/Volumes/Transcend/android-sdk-spike`: NDK 27.0.12077973, emulator, platform-tools, system-image android-34 google_apis arm64-v8a (sdkmanager в конце падает NoClassDefFoundError JAXB на Java 21, но пакеты распакованы и рабочие). AVD собрал руками в `/Volumes/Transcend/android-avd-spike`.
- node 26.11.0; `pnpm` сломан (corepack: нет pnpm.cjs), использовал npm.
- npm latest: expo 58.1.4, react-native 0.89.1, hermes-compiler 260318099.0.9, create-react-native-library 0.64.0, uniffi-bindgen-react-native (ubrn) 0.31.0-8. Все релизы ubrn вида 0.31.0-N (по semver prerelease; противоречит правилу "без pre-release", альтернативы нет). ubrn 0.31 требует uniffi 0.31 (пинил =0.31.0; cargo latest 0.33.0).

## 2. FFI-крейт (70 строк: lib.rs 52, examples/bench.rs 14, tests/rt.rs 4)
`PaymentKeyHandle` (`uniffi::Object`): constructors `generate()`, `from_seed(Vec<u8>)`; методы `public_key()`, `commitment()`, `sign(msg)`; свободные `verify`, `commitment_of`. Ключ внутри Rust (PaymentKey), `seed()` не экспортирован, ошибки без деталей (enum QpqError). Cargo: staticlib+cdylib+lib, release lto, opt3, cgu=1, panic=abort, strip=symbols.
Команда: `cargo build --release --lib --target T` (CARGO_TARGET_DIR вне дерева, RUSTUP_TOOLCHAIN=1.97.1). Холодный кэш:
| цель | время | артефакт |
|---|---|---|
| host macOS (cargo test --release) | 95 с | round-trip ok |
| aarch64-apple-ios | 54 с | .a 31.3 МБ (статик-архив до линковки приложения), .dylib 438 КБ |
| aarch64-apple-ios-sim | 39 с | .a 31.3 МБ, .dylib 441 КБ |
| aarch64-linux-android (NDK 27, api24 clang) | 145 с | .so 482 296 Б (stripped) |
| x86_64-linux-android | FAIL, 25 с | см. ниже |
Блокер x86_64-android: `crypto/hashes/build.rs` для target_os=android падает `unimplemented!("Unsupported OS")` (есть ветки только macos/linux/windows). Нужен `"linux" | "android"` (1 строка, не применял). Arm64-эмулятору на Apple Silicon не мешает; мешает x86_64 эмуляторам/CI.
kaspa-hashes тащит wasm-bindgen/workflow-wasm и т.д. в мобильный граф: лишний вес, лучше вынести commitment-хэш в лёгкий крейт или feature.

## 3. ubrn
- `npm i uniffi-bindgen-react-native@0.31.0-8`; первый запуск сам собирает CLI на cargo (~3-4 мин). Подкоманды: checkout, build, generate (jsi, napi, jsi2, wasm, wasm2).
- Генерация (из каталога крейта): `ubrn generate jsi bindings --library --crate qpq_ffi --no-format --ts-dir ../gen/ts --cpp-dir ../gen/cpp <debug libqpq_ffi.dylib>`. Нужна НЕ stripped библиотека (метаданные uniffi в символах); release со strip=symbols не годится. Результат: qpq_ffi.ts 524 строки, qpq_ffi-ffi.ts 113, qpq_ffi.cpp 2334, .hpp 67.
- **Opaque handle держится**: класс `PaymentKeyHandle` с `static generate()/fromSeed(ArrayBuffer)`, `publicKey()`, `commitment()`, `sign(ArrayBuffer)`, `uniffiDestroy()` + GC-гвард; в JS идёт только указатель-handle. Ни метода, ни поля с seed/секретом (rg по seed/secret находит только InvalidSeed и параметр fromSeed). Остаточные риски: (a) `fromSeed` кладёт seed в JS-память (ArrayBuffer не зануляется): для production seed получать из keystore нативно/в Rust; (b) zeroize детерминирован только через `uniffiDestroy()`, иначе секрет живёт до GC.
- Expo: в документации ubrn Expo не упомянут. Туториал проверен на RN 0.75/0.76 и CRNL 0.35/0.42; RN 0.89 / CRNL 0.64 / Expo 58 не проверены. Мой вывод (НЕ проверено): turbo-module с нативным C++ -> Expo Go не подходит, нужен dev client / `expo prebuild` / EAS; отдельного config plugin у ubrn нет, autolinking подхватит. Есть вариант `jsi2` (один нативный модуль `@ubjs/react-native`, у библиотеки нет своего нативного кода) - потенциально проще для Expo, не пробовал.
- Бонус из CHANGELOG 0.31.0-8: тот же крейт даёт bindings для Node (napi), wasm2 и Electron. Аргумент за единую реализацию.
- Полное RN/Expo-приложение НЕ собирал: нужно >3 ГБ, внутренний диск был на 100%.

## 4. Запуск (ВАЖНО: НЕ реальные телефоны)
Android arm64 эмулятор и iOS simulator на Apple Silicon идут нативно на ядрах Mac, числа ~ хост. Это функциональная проверка, не оценка скорости телефона.
- Android emulator (android-34 google_apis arm64, `adb push` нативного бинарника, без RN), 100 подписей 256 Б: sign median 0.32-0.38 мс, p95 1.04-1.21 мс; verify median 0.09-0.10 мс (3 прогона). Хост macOS: sign median 0.31, p95 1.01. iOS simulator: sign median 0.41, p95 2.11.
- KAT: `kaspa-mldsa` тест `pq_payment_corpus` (3 теста: common corpus pq_payment_v1.json, независимые Python/OpenSSL фикстуры mldsa_payment_independent_v1.json) кросс-собран под aarch64-linux-android (8 мин 17 с, весь workspace-граф) и прошёл на эмуляторе: 3 passed.
- Экран RN с sign/verify и замер через JS-мост НЕ делал. Числа реальных телефонов (особенно средних Android) неизвестны, не угадываю.

## 5. Hermes и WebAssembly
`hermes-compiler` на npm содержит только `hermesc` (компилятор), VM-бинаря `hermes` нет, `typeof WebAssembly` локально не проверить. НЕ проверено. Моё знание, не верифицировано здесь: Hermes не поддерживает WebAssembly, значит wasm-вариант (spike-wasm-pq.md) на мобильном RN без WebView/другого движка не работает. Проверка: `typeof WebAssembly` в dev client на устройстве.

## 6. RNG
`kaspa-mldsa` берёт `getrandom 0.2.17` через `OsRandom` (`getrandom::getrandom(bytes)` -> ошибка при сбое); `generate_with_rng` и `sign_with_rng` возвращают Err, подписи/ключа нет, детерминированного/иного fallback в крейте нет (тест FailingRandom на хосте). Бэкенды (по исходникам): iOS `apple-other.rs`; Android (aarch64/x86_64) `linux_android_with_fallback`: syscall getrandom(2), при недоступности (ENOSYS) /dev/urandom после poll /dev/random; ошибки пробрасываются. Практически generate() и подпись работали на Android emulator и iOS sim. Отказ RNG на мобильных не симулировал. Production-гейт `require_signing_platform` блокирует generate/sign везде кроме linux x86_64: для мобилки нужно решение владельца по квалификации RNG.

## Блокеры / риски
1. Production-гейт платформы (UnsupportedPaymentPlatform): решение владельца.
2. ubrn только 0.31.0-N (prerelease), доки под RN 0.75/0.76; связка с RN 0.89 / Expo 58 не проверена.
3. Expo Go исключён; нужен dev client/prebuild.
4. kaspa-hashes build.rs без android (x86_64); wasm-стек в мобильном графе.
5. Seed в JS-памяти при fromSeed; zeroize по uniffiDestroy.
6. Внутренний диск Mac почти полон: RN/Xcode/Gradle сборки без переноса на Transcend невозможны. На Transcend осталось (можно удалить): android-sdk-spike (~6 ГБ), android-avd-spike, spike-ffi-target, spike-ffi-target-kat, emu.log, kat-build.log. Удалено мной: spike-wasm/target (995 МБ, кэш, пересобираем).

## Минимум для проверки на реальном устройстве
1. Освободить >=15 ГБ или работать на Transcend. 2. Expo 58 проект + dev client, ubrn (jsi или jsi2), xcframework (ios + sim) и jniLibs arm64-v8a. 3. Экран: generate, sign x100 (median/p95), verify, KAT по pq_payment_v1.json + независимой фикстуре, `typeof WebAssembly`. 4. Один средний Android и один iPhone. 5. Решить по гейту RNG и хранению seed (keystore -> Rust). Оценка: ~300-500 строк (экран, конфиг ubrn, скрипты сборки).
