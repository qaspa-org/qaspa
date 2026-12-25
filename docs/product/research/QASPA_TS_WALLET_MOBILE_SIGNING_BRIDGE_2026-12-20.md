# Mobile signing bridge options and the platform gate

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# Вызов Rust PQ-подписанта из Expo/RN, web, Electron + смысл гейта платформы (2026-12-20)

Легенда: [Ф] факт с источником/путём; [Н] не проверено в этой сессии; [М] моё мнение.

## 0. Главный вывод
[М] Рекомендация: один UniFFI-слой над одним Rust-крейтом с opaque-handle API (ключ остаётся в Rust), и uniffi-bindgen-react-native (ubrn) как основной мост для RN. Он же покрывает Node и Electron (@ubjs/node, @ubjs/electron), а у wasm2 есть web-режим. Fallback: Expo Modules API (Swift/Kotlin) + классический UniFFI Swift/Kotlin. Web оставить на wasm-bindgen. Главный риск не мост, а политика: гейт `require_signing_platform` сейчас блокирует все платформы кроме linux x86_64, и без решений владельца включать iOS/Android/wasm нельзя (раздел B).

## A. Мосты

### A0. Hermes и WebAssembly (проверка прежнего вывода "Hermes не поддерживает wasm")
[Ф] Прежний вывод устарел частично. Блог инженера Hermes Т. Миков (февраль 2026): Hermes компилирует и исполняет Wasm, транслируя его в байткод Hermes. Поддержка: Wasm 1.0, память/таблицы/импорты, exception handling, bulk memory, полный JS API, AOT `hermesc --wasm`. Не поддержаны: SIMD, threads, нативный i64. "We are focusing on correctness first, not performance." "Wasm support is not yet ready for production use." https://tmikov.blogspot.com/2026/02/webassembly-comes-to-hermes_01829874520.html
[Ф] Callstack-рассылка связывает это с RN 0.83/0.84 и Expo SDK 55, версия и способ включения не указаны: https://www.callstack.com/newsletters/react-native-evals-expo-sdk-55-and-webassembly-in-hermes. Заметка RN 0.84 (Hermes V1 по умолчанию) в найденных фрагментах Wasm не упоминает: https://reactnative.dev/blog/2026/02/11/react-native-0.84
[Ф] Старый issue facebook/hermes#429 остаётся открытым; в нём требовался кастомный билд. Midnight-js issue #1857: "работает ли Wasm в релизном Hermes" не подтверждено.
[Н] Доступен ли `WebAssembly.*` в релизном Hermes внутри RN/Expo приложения: не подтверждено; проверять на устройстве за 1 час в споке. Даже если да: интерпретатор, "early preview", секретный ключ в JS-куче wasm-памяти. Не использовать для денег сейчас.
[Ф] Polygen (Callstack incubator): wasm->C (wasm2c)->JSI glue, AOT без JIT, Wasm 2.0, только new arch, RN 0.75+, "pre-release / use at own risk", релизов нет, 250 звёзд, Expo не упомянут. https://github.com/callstackincubator/polygen
[Ф] Прочие (react-native-wasm, wasm3-binding, react-native-webassembly): не проверялись, [Н] считать заброшенными/нишевыми до проверки.
JSC: на RN-iOS Hermes по умолчанию; JSC-вариант вынесен в community-пакет [Н]. WebView со своим wasm: см. A5.

### A1. uniffi-bindgen-react-native (jhugman, Mozilla/Filament)
- [Ф] Генерирует TS + JSI C++ + TurboModule из UniFFI-крейта; цели: Android, iOS, Web (wasm-bindgen и новый wasm2 без shim-крейта), Node (N-API через libffi). https://jhugman.github.io/uniffi-bindgen-react-native/
- [Ф] Документация: "This project is still in early development, and should not yet be used in production." Тот же текст отмечен в нашем docs/product/research/QASPA_WALLET_CLIENT_OPTIONS_2026-12-11.md (строка про ubrn).
- [Ф] Версия: 0.31.0-8 (2026-11-24) — все релизы ветки 0.31 с суффиксом -N (pre-release тег), ломающие изменения почти в каждом (Date->Date_, wasm2 регенерация, N-API+@ubjs/node апгрейдить вместе). Свежие: @ubjs/electron (utility process + порт для sandboxed страницы), @ubjs/worker, `jsi2` flavour (@ubjs/react-native, 0.31.0-6, 2026-09-25). https://api.github.com/repos/jhugman/uniffi-bindgen-react-native/releases
- [Ф] Репозиторий: 582 звезды, 393 коммита, лидер James Hugman при поддержке Filament; Mozilla указана как funder/инвестор Filament, не как пользователь. Mozilla применяет сам uniffi-rs в продакшене (bookmarks/history sync, Suggest, telemetry), но не RN-мост. https://hacks.mozilla.org/2024/12/introducing-uniffi-for-react-native-rust-powered-turbo-modules/
- [Ф] Реальные потребители: Breez SDK Spark (@breeztech/breez-sdk-spark-react-native, "bindings generated using UniFFI Bindgen React Native", нужен dev build, не Expo Go), bdk-rn (Bitcoin Dev Kit), react-native-matrix-sdk (Unomed), Fedimint client, Whip, ChessTiles. https://www.npmjs.com/package/@breeztech/breez-sdk-spark-react-native , https://bitcoindevkit.github.io/bdk-rn/
- [Ф] Expo config plugin: в README/доках не упомянут. Практика (Breez): Expo prebuild + dev build, RN-часть собирается как обычный autolinked пакет с podspec/CMake. [Н] нужна ли ручная обвязка под EAS.
- Ключи: [М] opaque handle = UniFFI `Object` (Arc, `PaymentKey` не покидает Rust); в JS идёт handle, сообщение вниз (ArrayBuffer/Uint8Array), подпись вверх. Seed наружу только через явный encrypted-export метод, как в payment.rs `seed()` (borrow для AEAD-границы). Это ключевое свойство UniFFI и оно подходит.
- Размер: [М] .so/.a ML-DSA-44 + glue порядка 0.5-1.5 МБ на ABI после strip (wasm 136 KB для сравнения), [Н] измерить.
- Triples: aarch64-linux-android, armv7-linux-androideabi (по желанию), x86_64-linux-android (эмулятор), aarch64-apple-ios, aarch64-apple-ios-sim, x86_64-apple-ios (опц.).
- CI: macOS-раннер для xcframework (дорого), cargo-ndk/NDK для Android; кэш cargo. [М] 1-2 дня настройки, затем +10-20 мин на PR/релиз.
- Bus factor: [М] высокий риск (один основной автор + одна компания, pre-release теги, частые breaking). Смягчение: пин точной версии, сгенерированный код в репо/артефакт, UniFFI-слой остаётся валидным для fallback A3 (Swift/Kotlin генерируются из того же UDL/proc-macro).

### A2. Nitro Modules + Rust (C ABI/cbindgen/cxx)
- [Ф] Nitro: Margelo, статические JSI-биндинги, nitrogen codegen; 0.37.0 от 2026-08-20; MMKV v4 переписан на Nitro. https://github.com/mrousavy/nitro , https://nitro.margelo.com
- [Ф] Официальной Rust-интеграции не найдено; есть сообщество react-native-nitro-crypto (Rust-крипто для Node-API аналога) в awesome-списке. Есть крейт expo-modules-rs 0.1.1 (JSI через cxx) — ранний.
- [М] Работает: Rust -> staticlib + cbindgen header -> Nitro HybridObject в C++ (Nitro поддерживает C++ напрямую). Opaque handle легко. Но весь glue (C ABI, ArrayBuffer-копирование, ошибки, async) пишем сами: ~600-1200 LOC плюс сборка xcframework/.so. Нет Node/Electron-ветки: для неё отдельный napi-rs.
- Bus factor: средний (Margelo-команда, активно), но Rust-слой наш.

### A3. Expo Modules API (Swift/Kotlin) + классический UniFFI (fallback)
- [Ф] Expo Modules API — официальный, поддерживаемый Expo путь (docs.expo.dev/modules); UniFFI Swift/Kotlin зрелый (используют Mozilla, Bitwarden: bitwarden-uniffi — mobile bindings для Swift и Kotlin, web через wasm-bindgen; https://contributing.bitwarden.com/architecture/sdk/language-bindings ; AOSP).
- [Ф] Готового примера "Expo module + UniFFI" не найдено; нужно собрать самим (UniFFI starter: https://github.com/ianthetechie/uniffi-starter).
- [М] Плюсы: нет JSI-glue, совместимо с config plugins/prebuild/EAS, самый низкий риск зависимостей. Минусы: два набора обёрток (Swift+Kotlin) + TS-слой над Expo Module, объём ~500-900 LOC, всё сериализуется как base64/number[] через мост (небольшие подписи 2.4 КБ, не критично). Handle = ID в нативной таблице. Сборка: те же triples.

### A4. napi-rs аналоги для RN
[Ф] Для RN аналога napi-rs нет; ближайшие: ubrn (UniFFI), Nitro (C++), expo-modules-rs (cxx). Для Electron: napi-rs в main/utility или ubrn @ubjs/electron (pre-release).
[М] Для Electron безопаснее зрелый napi-rs (v3, wasm тоже) или тот же UniFFI-крейт через napi-rs тонкий слой; ubrn-electron использовать после 1.0-подобной стабилизации.

### A5. Wasm в скрытом WebView/отдельном JS-движке
[М] Минусы: ключ в JS-куче WebView (JS-доступный, GC без zeroize), свежая поверхность атаки (инъекции, CSP, message passing), нет constant-time гарантий, зависимость от WebView версии, в гейте Qaspa "browser signing" вообще не поддержан. Допустим лишь как временный dev-режим без денег.

### A6. Прецеденты
[Ф] Breez SDK Spark RN (ubrn, выше). bdk-rn (BDK, UniFFI; RN-обёртка поверх bdk-ffi). Bitwarden: UniFFI Swift/Kotlin, не RN. Mozilla application-services: UniFFI Swift/Kotlin. [Н] libsignal (Swift/JNI/Neon, RN-моста у Signal нет), react-native-quick-crypto (C++/Nitro, OpenSSL, не Rust), Zcash/ECC (Swift/Kotlin SDK через FFI), Blockstream Green (Rust gdk, C++/JNI): не проверялись в этой сессии.

### Сводка
| Вариант | Зрелость | Сложность | Ключ в Rust | Electron | Bus factor |
|---|---|---|---|---|---|
| ubrn | pre-release, но в проде у Breez | средняя, сборка автоматизирована | да (Object) | да (pre-release) | высокий риск |
| Nitro+Rust | Nitro зрелый, Rust-часть наша | высокая | да | нет | средний |
| Expo Modules+UniFFI | зрелый | средняя, больше обёрток | да | нет (napi-rs отдельно) | низкий |
| Hermes wasm/Polygen | early/pre-release | низкая | нет (JS-куча) | n/a | высокий |
| WebView | - | низкая | нет | n/a | n/a |

### Рекомендация и спок
Рекомендуется (М): ubrn, с жёстким пином версии и готовым откатом на A3. Fallback: A3. 
Спок (2-4 дня, ~400-700 LOC включая CI):
1. Новый крейт `qaspa-pq-signer-ffi` (~150 LOC): UniFFI proc-macro, `Object PaymentKeyHandle { generate(), from_seed(Vec<u8>), public_key(), commitment(), sign(msg) }`, `verify_payment`. Поверх `crypto/mldsa/src/payment.rs`; в споке гейт через feature `qualification-spike` (не трогать продакшен-гейт).
2. `ubrn build android/ios` для aarch64 + эмулятора (~50 LOC конфиг), пустое Expo-приложение (SDK 55+, new arch, dev build) (~100 LOC).
3. Экран: generate -> sign 3 раза -> verify -> сверка commitment с fixture seed из tests/pq_payment_corpus.rs (~100 LOC).
4. Параллельно: тот же крейт через @ubjs/node в Node и через wasm2/wasm-bindgen в web (~100 LOC); проверка `typeof WebAssembly` в Hermes на устройстве (10 LOC).
5. Критерии: (a) известные NIST/ACVP KAT и fixture-подписи верифицируются на устройстве и в Node; (b) 100 подписей, все проходят `verify_payment`, разные (hedged); (c) время подписи <20 мс на среднем Android; (d) размер APK-прирост измерен; (e) seed/ключ не виден в JS (проверка API-поверхности); (f) EAS-сборка воспроизводима из чистого CI; (g) Rust RNG failure -> ошибка, а не детерминированный fallback.
Не мерджить в основной гейт до решений раздела B.

## B. Гейт `require_signing_platform` / `UnsupportedPaymentPlatform`

### Что в коде [Ф]
- /Users/belief/dev/projects/qaspa/crypto/mldsa/src/payment.rs:88-90: `fn require_signing_platform() { if cfg!(all(target_os="linux", target_arch="x86_64")) {Ok(())} else {Err(UnsupportedPaymentPlatform)} }`; вызывается в `PaymentKey::generate()` (стр. 33) и `PaymentKey::sign()` (стр. 68). `from_seed`, `verify_payment`, `payment_commitment` не гейтятся (verify детерминированный, без RNG, работает везде).
- error.rs:31-33: "The ordinary payment signer is qualified only on the declared native target"; тест на неподдерживаемой платформе payment.rs:248-254 (`#[cfg(not(linux x86_64))]`: generate и sign должны вернуть ошибку).
- Гейт компилируется по cfg: wasm32/iOS/Android падают в Err даже если крейт собирается. Для включения нужна не правка `cfg!`, а явный список qualified-таргетов с записью evidence. Заметка: OsRandom (стр. 122-144) идёт через getrandom (workspace Cargo.toml:199-200 включает feature "js" и "wasm_js" для wasm).

### ПОЧЕМУ гейт существует [Ф]
1. Квалификация RNG: FIPS 204 §3.6.1 требует свежий 256-бит seed от approved RBG, для ML-DSA-44 стойкостью не ниже 192 бит для категории 2; при approved RBG со стойкостью от 128 до <192 бит категория 2 -> 1; при стойкости <128 бит или неквалифицированном RBG (включая просто OS RNG) не заявляется и категория 1; "OS randomness is not a claim of approved-RBG certification" (payment.rs:30-31; PQ_WALLET_RECOVERY_CRYPTO_SECURITY_2026-12-07.md; OPEN_DECISIONS.md:228 опции A/B/C для D05/RNG; PQ_DEEP_REVIEW_KASPA_TRAJECTORY_2026-12-08.md §5.1).
2. Зависимость `ml-dsa =0.1.2` (RustCrypto) никогда не аудировалась независимо; были advisories: timing side-channel из-за variable-time деления на секретных данных (GHSA-hcp2-x6j4-29j7 / CVE-2026-22705), malleability, use_hint; платформо-зависимое поведение (деление/компилятор) требует проверки на каждом CPU/target (PQ_DEEP_REVIEW §5.1: "do not prove whole-operation constant time on every CPU ... or a qualified Windows/macOS/ARM signer").
3. Принцип "тест на одной платформе не сертифицирует другую": PQ_WALLET_RECOVERY... §9 "A macOS storage test does not certify Linux-only crypto as functioning on macOS"; "Test on every declared signing platform".
4. Контролируемый профиль: native Linux x86_64 devnet (docs/product/execution/README.md:33, CORE_FOUNDATION.md, MINING_NETWORK.md:6, SERVICES_RELEASE.md:11/218 "Do not silently add another platform").
5. Явно "unsupported targets are rejected": QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md:263 ("ARM, Android/iOS, macOS/Windows or browser signing" не поддержаны); QASPA_OPERATOR_ONBOARDING_STACK_2026-12-10.md:113 (Flutter native/web bindings неполные, подпись только Linux x86_64).
6. DECISION_REGISTER.md ~стр.162-166 (D05): "Offline/PSKT/native/WASM paths either use the same finalized contract and pass vectors, or are explicitly unsupported in the first release. Do not leave a generic classical signer as fallback." и "platform RNG qualification". PROTOCOL_BOUNDARIES.md:277 recipe PB-05: тест библиотеки на каждом релизном таргете, RNG-ошибки, "unsupported platforms report support boundary".

### Что нужно для включения wasm / Node / Electron / iOS / Android
Общие (одно решение владельца на все): 
- Решение по D05/RNG (OPEN_DECISIONS "Randomness", опции A/B/C): либо approved RBG профиль (≥192 бит) для заявления категории 2, либо B "OS RNG без Category 2 claim" с уменьшенным публичным заявлением. Fallback на детерминированную подпись запрещён (опция C: не silent).
- Явная запись заявленной платформенной матрицы (в DECISION_REGISTER/UPGRADE_COMPATIBILITY.md:165 "supported-platform qualification") и замена `cfg!` на матрицу с тестами.
- Для каждой платформы (PQ_WALLET_RECOVERY §9): generate -> seed export/import -> равенство public key и commitment -> hedged sign полного сообщения -> детерминированный verify -> реальное принятие нодой; негативные: RNG failure без утечки ключа/подписи, malformed seed, wrong context/chain.
- Корпус векторов: ACVP/KAT + Wycheproof + кросс-языковые векторы (fixtures в docs/product/research/fixtures/mldsa_native_receipt_2026-12-09.md; tests/pq_payment_corpus.rs), прогон на каждом таргете. Подпись недетерминирована (hedged), сравнивать верификацией, не байтами.
- Независимое криптографическое ревью ml-dsa 0.1.2 (key gen, rejection loop, zeroization, side-channel) либо миграция на ревьюенную версию (OPEN_DECISIONS §16).
- Побочные каналы/zeroization: проверка копий секрета (wasm-линейная память, JS-куча, Swift/Kotlin буферы) отдельно.

По платформам:
- Node (napi/ubrn): та же ОС x86_64 Linux уже квалифицирована; Node на macOS/Windows/arm64 — новый таргет. Источник RNG: getrandom (getrandom/getentropy), проверить отказ. Решение: какие Node-таргеты в матрице.
- Electron (main/utility через napi): Linux x86_64 покрыт; macOS arm64/x64, Windows нужны отдельные evidence. Preload/renderer не должен видеть ключ (только handle). 
- wasm (browser/Node-wasm): RNG = `crypto.getRandomValues` через getrandom `wasm_js` (уже в Cargo.toml:200); нужно решение, что WebCrypto RNG считается допустимым источником, constant-time поведение wasm не гарантируется (JIT/рантайм), ключ живёт в wasm-памяти без надёжного zeroize, нет mlock; поддержка браузерного хранения/блокировок вкладок отдельная (QASPA_OPERATOR_WEB_FIRST_PLAN:264). Самая слабая модель угроз; рекомендация [М]: wasm для verify и для подписи только если владелец явно принимает снижение заявления.
- iOS: RNG = `getentropy`/SecRandomCopyBytes, aarch64 (деление/timing на Apple Silicon отлично от x86_64, advisory CVE-2026-22705 относится к hardware division), Secure Enclave не поддерживает ML-DSA, хранение seed в Keychain; quarantine: app lifecycle, backup coverage (WALLET_RECOVERY.md).
- Android: `getrandom` syscall, aarch64/armv7 (armv7 лучше исключить), разнообразие SoC/OEM, Keystore не хранит ML-DSA, StrongBox не поможет; нужен device-farm.

Владельческие решения [М, формулировки]: (1) утвердить RNG-профиль и заявление категории; (2) утвердить матрицу первого релиза (рекомендую Linux x86_64 + Node/Electron на desktop-таргетах, затем iOS/Android, wasm последним); (3) выбрать единый подписной "signer owner" (docs: "C and W maintain one signer owner") — один Rust-крейт, а не реализации на Dart/JS/Kotlin; (4) принять/отклонить pre-release ubrn для денег; (5) бюджет на независимое ревью.

## C. Что не удалось подтвердить
Включён ли Wasm в релизном Hermes RN 0.83/0.84 и Expo SDK 55+; наличие Expo config plugin у ubrn; детали libsignal/Zcash/Blockstream Green/react-native-quick-crypto; возраст/активность react-native-wasm, wasm3-биндингов и react-native-webassembly; размеры бинарей.

## Источники
- Hermes Wasm: https://tmikov.blogspot.com/2026/02/webassembly-comes-to-hermes_01829874520.html ; https://github.com/meta/hermes/issues/429 ; https://www.callstack.com/newsletters/react-native-evals-expo-sdk-55-and-webassembly-in-hermes
- ubrn: https://github.com/jhugman/uniffi-bindgen-react-native ; https://jhugman.github.io/uniffi-bindgen-react-native/ ; https://jhugman.github.io/uniffi-bindgen-react-native/packages.html ; https://hacks.mozilla.org/2024/12/introducing-uniffi-for-react-native-rust-powered-turbo-modules/
- Nitro: https://github.com/mrousavy/nitro ; Polygen: https://github.com/callstackincubator/polygen ; expo-modules-rs: https://docs.rs/expo-modules-rs
- Bitwarden: https://contributing.bitwarden.com/architecture/sdk/language-bindings
