# Spike: ML-DSA signing in WASM

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by research/spike subagents; primary sources where marked, not independently re-verified. See the Not verified notes inside.

---

# Spike: PQ-подпись Qaspa в WASM (2026-12-19)

Рабочая копия: `spike-wasm/repo` (git worktree origin/master fc86494d8, основное дерево не тронуто). Обёртка: `spike-wasm/wrapper`. Всё в `.../scratchpad/spike-wasm/`.

## 1. Крейты
- `crypto/mldsa` (`kaspa-mldsa`) - ML-DSA-44 (FIPS 204) через RustCrypto `ml-dsa =0.1.2` (features alloc, rand_core, zeroize). Wallet-путь: `PaymentKey::{generate, from_seed(32B), public_key, seed, sign}`, `verify_payment`, `payment_commitment` (keyed BLAKE2b-256 от suite||pk, домен QaspaPaymentKeyV1, через `kaspa-hashes`). Контекст подписи `Qaspa/PQPayment/v1`, hedged (рандомизированная) подпись.
- `crypto/addresses` - адрес: `Address::try_new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, commitment)` -> строка вида `qaspa-dev11q...` (bech32, префикс qaspa-dev1).
- Зависимости mldsa: kaspa-hashes (тащит wasm-bindgen, workflow-wasm, kaspa-utils), hkdf, sha3, getrandom 0.2 (js), rand. rayon/std::thread не мешают.
- В workspace уже есть `wasm/` (kaspa-wasm SDK), не исследовался.

## 2. Сборка в wasm32-unknown-unknown
Успешно, 56 с (rustc 1.97.1, rustup target поставился, сеть доступна). Блокеров по зависимостям нет.
Важные находки:
1. **Платформенный гейт**: `PaymentKey::generate/sign` возвращают `UnsupportedPaymentPlatform` везде кроме linux x86_64 (`require_signing_platform`, payment.rs). Для спайка я убрал гейт ТОЛЬКО в копии (`Ok(())`). Без этого на wasm/macOS/mobile подпись не работает вообще; это осознанное ограничение (entropy qualification). Для TS-кошелька нужно решение владельца: как квалифицировать wasm/Node/mobile RNG и снять гейт. `from_seed`/`verify_payment` гейтом не закрыты.
2. Workspace пинит `wasm-bindgen =0.2.100` (не последний 0.2.106); CLI пришлось ставить `cargo install wasm-bindgen-cli --version 0.2.100 --root spike-wasm/tools`. Глобальный wasm-bindgen 0.2.106 и wasm-pack 0.13.1 несовместимы по версии схемы.
3. Рандом: getrandom 0.2 с feature `js` (в workspace уже включён) -> crypto.getRandomValues / node crypto. Работает в Node и Chromium (generate_seed/sign проверены). `getrandom03` с `wasm_js` в workspace тоже есть.

Команды:
```
cd spike-wasm/wrapper; export CARGO_TARGET_DIR=$PWD/../target
cargo build --release --target wasm32-unknown-unknown      # opt3, lto, cgu=1, panic=abort
../tools/bin/wasm-bindgen --target nodejs --out-dir ../pkg-node ../target/wasm32-unknown-unknown/release/qpq_wasm.wasm
../tools/bin/wasm-bindgen --target web    --out-dir ../pkg-web  (то же)
cargo run --release --example bench      # native
node ../bench-node.js ; (cd ../pw && node run.mjs)          # Node 26.11.0 и Chromium 156 headless
```

## 3. Размер .wasm
| вариант | raw | gzip -9 | brotli |
|---|---|---|---|
| cargo output (с debug/names) | 748 478 | 182 867 | 116 696 |
| после wasm-bindgen (pkg) | 198 211 | 57 419 | 46 293 |
| + binaryen wasm-opt -O3 (npm binaryen) | 135 951 | 49 121 | - |
Функциональность opt.wasm отдельно не прогонялась. SIMD не включался.

## 4. Размеры
pk 1312 B, подпись 2420 B, seed 32 B, commitment 32 B; адрес `qaspa-dev11q...` (~67 символов). Verify на испорченной подписи -> false.

## 5. Бенчмарк (N=300, сообщение 200 B, прогрев 20; Apple M1 Max, arm64, macOS 24.6)
| операция | native Rust median / p95 | Node 26 wasm median / p95 | Chromium 156 wasm median / p95 |
|---|---|---|---|
| keygen_from_seed | 0.119 / 0.146 ms | 0.386 / 0.419 | 0.400 / 0.500 |
| sign (hedged) | 0.307 / 1.103 | 0.994 / 3.556 | 1.000 / 3.400 |
| verify | 0.093 / 0.095 | 0.280 / 0.298 | 0.300 / 0.400 |
| address (commitment+bech32) | 0.002 | 0.003 | - |
| generate_seed (RNG+keygen) | - | 0.389 / 0.423 | 0.400 / 0.500 |
Wasm ~3.1-3.3x медленнее native. Подпись имеет хвост (p95 ~3.5x median) из-за rejection sampling ML-DSA (max 6 мс). Chromium: таймер огрублён до 0.1 мс, цифры приблизительны. Это ничтожно мало для UX кошелька: подписать tx с 100 входами ~0.1-0.4 с в wasm на M1 Max.

## 6. Zeroize / память (наблюдения, не аудит)
- `PaymentKey` держит `ml_dsa::SigningKey` с feature zeroize (wipe seed и expanded key на drop) и `Zeroizing` для промежуточных seed; публичного Clone/Serde нет. `seed()` отдаёт borrow.
- Wasm linear memory: после `Key.from_seed(seed)` в памяти найдена 1 копия 32B seed, после `sign` - 1, после `key.free()` - 0 (скан `memscan.js`). Не различил копию ключа и копию аргумента wasm-bindgen; expanded key и промежуточные буферы подписи (стек/куча) не сканировались. Память wasm не защищена от JS (любой код на странице читает `memory.buffer`), mlock/страничной защиты нет, свопа/снимков памяти не контролируем. Копии на стороне JS (Uint8Array seed) вне контроля Rust.
- Constant-time: wasm не даёт гарантий constant-time (JIT/Liftoff/TurboFan могут менять тайминги); у ml-dsa 0.1.2 CT-свойства на wasm не проверялись. Не измерялось.

## 7. Мобильная производительность
НЕ ИЗМЕРЕНО (нет устройств, Hermes/JSC не запускал). Hermes не поддерживает WebAssembly вообще (мобильный RN потребует napi/uniffi native-модуль или JSC/V8-обёртку); iOS JSC wasm поддерживает, но без JIT в ряде режимов (интерпретатор) - существенно медленнее. Числа не оцениваю; для ориентира только факт: wasm на десктопе в ~3x от native, а слабые ядра телефонов и отсутствие JIT дадут дополнительный множитель, который надо мерить на устройстве.

## 8. Выводы для архитектуры
- Rust core -> wasm реалистичен: сборка без правок зависимостей, ~136-198 KB, десятки тысяч подписей-операций в минуту.
- Блокер не техника, а политика: гейт `UnsupportedPaymentPlatform` и отсутствие квалификации RNG для wasm/Node/mobile; нужно решение владельца (не изобретал).
- Вынести в отдельный wasm-крейт без kaspa-hashes/workflow-wasm возможно (сейчас они в графе из-за QaspaPaymentKeyHash), что уменьшит граф.
- Версия wasm-bindgen пинится workspace (0.2.100): зафиксировать в CI/доках.
