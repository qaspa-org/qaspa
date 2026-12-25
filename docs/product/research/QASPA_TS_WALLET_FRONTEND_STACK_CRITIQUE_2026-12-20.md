# Independent critique of the frontend stack proposal (20 Dec 2026)

Status: critic report (read-only Opus review), findings not yet acted on. Not an owner decision.

---

# Критика: frontend-stack-proposal.md (2026-12-20)

Объект: `.../scratchpad/research/frontend-stack-proposal.md` (далее P). Источники сверены: spike-shell.md, spike-ffi.md, spike-wasm-pq.md, mobile-signing-bridge.md, wallet-native.md, critical-t3-electron-rnweb.md, styling-deep.md, cross-platform.md, plugin-order-registry-isolation.md, код спайка `spike-shell/`, логи `spike-shell/ios-build5.log`/`ios-build6.log`, а также репозиторий Qaspa (`crypto/mldsa/src/payment.rs`, `docs/product/...`).
Метки: VERIFIED = прочитал сам; ASSUMPTION = мой вывод. Severity P0-P3, уверенность 1-10.

## Ранжированные находки

### 1. P0 (9/10). Живые обновления UI на web/Electron идут в тот же JS-realm, где есть мост к vault/подписи; инвариант "критичные экраны не заменяются" в одном realm не обеспечить
- VERIFIED P:6 "плагины и живые обновления только для UI; ... критичные экраны (подтверждение отправки, бэкап, мнемоника) не заменяются"; P:18 "Живые обновления: LMU browser-адаптер на web и Electron, mobile выключено флагом".
- VERIFIED critical-t3-electron-rnweb.md:73: "никакого удалённого кода в окне подписи, статическая загрузка бандла из подписанного asar".
- VERIFIED plugin-order-registry-isolation.md:153: "для плагинов в одном JS realm ... error boundary это защита от ошибок, а не от злоумышленника. Плагин в том же realm может переписать прототипы ...".
- VERIFIED spike-shell.md:71: "доступ к vault может получить любой код, исполняющийся в нашем app:// origin".
- Суть: подменённый "некритичный" модуль может пропатчить React/роутер/экран подтверждения или напрямую вызвать `window.vault.get`/подпись. Флаг "mobile off" не спасает web и Electron, где и лежат мосты. Live-update также ломает смысл fuses `OnlyLoadAppFromAsar`/ASAR integrity (код не из подписанного asar).
- Fix: на Electron live-updates для окна с мостом запрещены (только подписанный asar + подписанный апдейт приложения); live-контент, если нужен, только в отдельном окне/iframe без preload-моста. На web: без отдельного origin для подписи инвариант невыполним; честно записать это как ограничение tier. Нужна запись решения владельца, а не флаг.

### 2. P0 (9/10). "Ключи только в Rust-ядре" не выполняется на пути хранения: секрет в покое проходит через JS на всех трёх платформах
- VERIFIED `spike-shell/apps/desktop/src/main.ts:95-98`: `ipcMain.handle('vault:get', ...) ... safeStorage.decryptString(...)` возвращает plaintext в renderer.
- VERIFIED wallet-native.md:68: порт `get(id, ...): Promise<Uint8Array>` отдаёт секрет в JS; P:11 повторяет эту форму ("expo-secure-store", "WebCrypto non-extractable + IndexedDB").
- VERIFIED spike-ffi.md:31: "`fromSeed` кладёт seed в JS-память (ArrayBuffer не зануляется): для production seed получать из keystore нативно/в Rust".
- VERIFIED docs/product/DECISION_REGISTER.md:7: инвентарь Wallet #37 "currently bounded 1,024-key inventory" (случайные ключи, RQ-13) - т.е. при каждом запуске/подписи через JS может проходить до 1024 seed.
- Противоречие: P:6 "подпись и ключи только в Rust-ядре" vs P:11 "секреты только в main" vs фактический API get/set.
- Fix: перевернуть порт. Rust владеет шифрованием инвентаря (AEAD-blob), JS видит только id ключа и непрозрачный handle; ключ-обёртка хранится в Keychain/Keystore и читается нативной частью модуля прямо в Rust (Swift/Kotlin -> Rust без JS), на Electron в main/UtilityProcess (safeStorage -> napi в том же процессе). На web: wrapping-key WebCrypto non-extractable, unwrap внутри worker, секрет не возвращать в UI-realm. Это durable-формат пользовательских данных: решать до первого кода (см. п.8).

### 3. P0 (9/10). Подпись в браузере (wasm) поставлена основным путём, хотя репозиторий её явно отвергает, а гейт RNG/ml-dsa охватывает все не-linux-x86_64 таргеты
- VERIFIED `crypto/mldsa/src/payment.rs:88-90` `require_signing_platform` (только linux x86_64), вызывается в `generate()` и `sign()` (hedged: RNG нужен на каждой подписи, не только на keygen).
- VERIFIED `docs/product/research/QASPA_OPERATOR_WEB_FIRST_PLAN_2026-12-11.md:263`: "ARM, Android/iOS, macOS/Windows or browser signing; unsupported targets are rejected".
- VERIFIED spike-wasm-pq.md:51-52: "Память wasm не защищена от JS (любой код на странице читает `memory.buffer`)", "wasm не даёт гарантий constant-time"; mobile-signing-bridge.md:81 ml-dsa 0.1.2 advisory CVE-2026-22705 (timing); :99 "Самая слабая модель угроз"; :103 порядок матрицы "wasm последним".
- P:5 подаёт web как "wasm в воркере" без снижения заявления; wallet-native.md:184 рекомендует для web "watch-only + подпись внешним устройством". Worker не граница против XSS: тот же origin может прислать сообщение "подпиши".
- Fix: первая поставка web = watch-only/verify + приём/адреса; подпись на web только после явного решения владельца по D05 (опция B "OS RNG без Category 2 claim") с видимым tier и лимитами. Матрица квалификации по mobile-signing-bridge.md:103: Linux x86_64 -> desktop (Electron main) -> iOS/Android -> wasm.

### 4. P1 (8/10). Слепая подпись: TS-ядро собирает транзакцию, Rust подписывает непрозрачные байты; подтверждение вне атакуемого realm не спроектировано
- VERIFIED spike-ffi.md:16 API `sign(msg)`; P:4 "Пакет headless на чистом TS (контроллеры и состояние...)"; wallet-native.md:169 "`wallet.sign(txDraftId)` с подтверждением в main-окне, а не `getSeed()`".
- ASSUMPTION: при компрометации UI/зависимости npm атакующий формирует любые байты, а экран подтверждения рисуется тем же JS. Для Electron это прямо снимает выгоду изоляции main.
- Fix: Rust API уровня транзакции: `prepare(draft) -> {sighash, summary}`, `sign(prepared_id)`; summary (адрес, сумма, комиссия, сеть/chain-id) вычисляет Rust; на Electron подтверждение нативным диалогом/отдельным окном main без live-кода; на mobile через биометрию, привязанную к ключу (wallet-native.md:94).

### 5. P1 (9/10). "~85% общего кода" арифметически неверно; "12-20k строк" - мнение без замера
- VERIFIED spike-shell.md:23-32: core 54 + ports 18 + ui 115 + app 112 = 299 строк без Electron; общих 215. 215/299 = 72%, не 85%. "из ~480" тоже не сходится (с Electron 439). Сам спайк: "на таком малом срезе проценты показательны слабо".
- VERIFIED P:22 выносит "~85% ... общие" в "Что подтверждено спайками".
- VERIFIED critical-t3-electron-rnweb.md:151-153: оценка "~12-20k строк UI + 2-3k оболочка" помечена "[Мнение]", "без ядра". P:28 сравнивает 12-20k с 25-40k, выбрасывая оболочку, адаптеры портов, FFI-слой, CI подписи/нотаризации.
- Fix: убрать 85% из "подтверждено"; опираться на Bluesky ~5.2% строк в платформенных файлах (critical-t3:112) как внешний ориентир с оговоркой "соцсеть без desktop". Оценку давать по компонентам: UI 12-20k (мнение), Electron 1.5-3k, порты/адаптеры, Rust FFI + сборка, CI.

### 6. P1 (8/10). Часть "подтверждённого"/фактического в P не подтверждается источниками
- TS 7: P:17 "Спайк: `tsc --noEmit` на 7.1.2 прошёл" vs VERIFIED spike-shell.md:12 "TS 7 в Expo-приложении НЕ применён ..., не проверял, ломается ли"; `spike-shell/apps/app/package.json:33` `"typescript": "~6.0.3"`. 7.1.2 стоял только в packages/desktop. Утверждение про "typescript-eslint < 6.1.0" ни в одном отчёте не найдено.
- iOS: P:25 "Expo 58 требует 26.4+, нужен macOS 26.2; найден патч в 2 строки" - в отчётах нет источника про 26.4/macOS 26.2. VERIFIED `spike-shell-r2-jsi-slot.patch` меняет ~3 строки; после него `ios-build5.log`/`ios-build6.log` всё равно падают ("failed to emit precompiled module ... exited with error code 65"). Т.е. патч не доказан даже до стадии компиляции.
- wasm 136 КБ: VERIFIED spike-wasm-pq.md:34 "Функциональность opt.wasm отдельно не прогонялась".
- axe: VERIFIED spike-shell.md:43 только `/send`, desktop viewport, Chromium.
- ORG-правило "TS >= 7.0.2" в репозитории Qaspa не нашёл (ASSUMPTION: правило из стандарта организации, проверить ссылку).
- Fix: перенести эти пункты в "НЕ подтверждено", дать ссылки на логи. По TS: Metro/Babel не используют tsc, версия TS влияет только на typecheck/редактор - отдельный typecheck-таргет на TS 7 для всех пакетов (включая app через `moduleSuffixes`) и осознанное принятие предупреждения `expo doctor`; проверить реальным прогоном.

### 7. P1 (8/10). ubrn 0.31.0-8 prerelease в цепочке подписи противоречит правилу владельца "без alpha/beta/RC/pre-release" и документу репозитория; bus factor =1 у трёх опорных библиотек
- VERIFIED spike-ffi.md:13 "Все релизы ubrn вида 0.31.0-N (по semver prerelease; противоречит правилу "без pre-release", альтернативы нет)" - P:5 упоминает "prerelease" без признания конфликта.
- VERIFIED `docs/product/research/QASPA_WALLET_CLIENT_OPTIONS_2026-12-11.md:112`: "should not yet be used in production".
- VERIFIED mobile-signing-bridge.md:41,58: Expo Modules API + классический UniFFI - "зрелый", "самый низкий риск зависимостей", ~500-900 LOC.
- Bus factor: VERIFIED styling-deep.md:75 (Unistyles, jpudysz ~85% коммитов), :86 (RNW, zoontek 173 из ~190), mobile-signing-bridge.md:30 (ubrn). P отмечает риск только для Unistyles.
- Fix: production-путь mobile = Expo Modules + UniFFI Swift/Kotlin (стабильный uniffi), ubrn только как спайк/DX. Для RNW: пин SDK-версий, план форка. Unistyles не брать до появления реальной потребности (свой `useStyles` уже в P:14 - хорошо).

### 8. P1 (8/10). Самое необратимое решение (один RN-UI на всех платформах + Expo) принимается при нулевом native-доказательстве
- VERIFIED P:25: iOS-сборка падает, "Android в Expo-приложении не запускался"; spike-shell.md:67 "Риск номер один: native-сторона ... не подтверждена ... до принятия решения "одна кодовая база на native""; spike-ffi.md:34 "Полное RN/Expo-приложение НЕ собирал"; ubrn с RN 0.88/Expo 58 не проверен (spike-ffi.md:32,50).
- Что труднее всего откатить (ASSUMPTION, ранжировано): (1) формат и граница хранения ключей (durable пользовательские данные, миграция средств) - п.2; (2) общий UI на RN-примитивах + Expo Router (откат = переписать все экраны); (3) FFI-мост (обратим за opaque API).
- Спайк первым (1-2 дня): Expo dev build на реальном iPhone и среднем Android с Rust-модулем (Expo Modules+UniFFI и ubrn jsi2 параллельно), экраны send/confirm на RN, ключ-обёртка из Keychain/Keystore прямо в Rust, sign x100 median/p95, KAT, `typeof WebAssembly`, отказ RNG. Критерии из mobile-signing-bridge.md:69 (a-g).

### 9. P2 (7/10). Цепочка выпуска Electron не спроектирована, хотя для кошелька это основная поверхность атак
- VERIFIED critical-t3:62 fuses по умолчанию небезопасны (`RunAsNode` Enabled, ASAR integrity Disabled); :76 проверка подписи апдейта на Linux (AppImage) слабая; wallet-native.md:36 Windows DPAPI "НЕ защищено от других приложений того же пользователя"; spike-shell.md:40,73 Linux safeStorage и auto-update не проверены.
- P:25 просто перечисляет "упаковка и подпись Electron, fuses" как открытое.
- Fix: обязательный чек-лист в CI (fuses, ASAR integrity, подпись/нотаризация, проверка подписи апдейта независимым ключом, а не только ОС-подписью), политика tier: Linux basic_text -> отказ, Windows -> пароль+KDF поверх DPAPI, регулярный апдейт Electron. На первый релиз можно сузить desktop до macOS+Windows.

### 10. P2 (7/10). Стилевой слой: Base UI на web получает третий, неопределённый способ стилизации; CSP ослаблен
- VERIFIED `spike-shell/packages/ui/src/Select.web.tsx:7-8,18-25`: Base UI стилизован inline `React.CSSProperties` - нельзя стилизовать `:hover`, `:focus-visible`, `[data-highlighted]`; там же жёсткий `id="select-label"` (дубль id при двух Select на экране).
- VERIFIED styling-deep.md:58 и :97: headless web-виджеты естественно стилизуются через className (StyleX/CSS), а P:14 StyleX отвергает; P:7 молчит, чем стилизовать.
- VERIFIED `spike-shell/apps/desktop/src/main.ts:16-17` `style-src 'self' 'unsafe-inline'`.
- Fix: для `.web.tsx` виджетов - CSS из тех же TS-токенов (сгенерированные CSS variables + статический CSS-файл, `useId` для id), это совместимо с `style-src 'self'`; проверить, остаётся ли runtime-инъекция RNW после `externalize-style.mjs` (в отчётах результат не записан).

### 11. P2 (6/10). Три разных генератора биндингов к одному подписанту = три поверхности квалификации
- VERIFIED P:5: web wasm-bindgen, Electron "napi", mobile ubrn/UniFFI; mobile-signing-bridge.md:85,91 требует векторы и негативные тесты "на каждом релизном таргете"; spike-ffi.md:25-26 kaspa-hashes `build.rs` без android и wasm-стек в мобильном графе.
- Fix: один FFI-крейт (UniFFI proc-macro) как единственный владелец контракта; бинды генерировать, KAT/Wycheproof гонять на каждом артефакте в CI; вынести commitment-хэш в лёгкий крейт без wasm-bindgen; исправить `build.rs` для `android`.

## Вердикт по 11 пунктам P
1 Платформы - go with changes (native не доказан, сначала спайк п.8). 2 Общий UI - go with changes (убрать 85%, решать после native-спайка). 3 Порты - go with changes (vault не должен отдавать секрет в JS, п.2). 4 Ядро - go with changes (транзакционный API и summary в Rust, п.4). 5 Подпись - no-go в текущем виде (браузерная подпись против репо, prerelease ubrn, гейт D05; go после решения владельца и смены моста). 6 Стили - go with changes (определить стилизацию web-виджетов). 7 Web-виджеты Base UI - go with changes. 8 Expo Router - go. 9 TypeScript - go with changes (утверждение спайка не подтверждено; отдельный TS7 typecheck). 10 Плагины/живые обновления - no-go для web/Electron-окна с мостом vault/подписи; go для mobile-off и для окон без моста. 11 "Не берём" - go.

Итог: go with changes, но только после двух решений владельца (D05/матрица платформ подписи, запрет live-кода в окне подписи) и native-спайка на реальных устройствах; до этого фиксировать архитектуру UI и формат хранения ключей нельзя.
