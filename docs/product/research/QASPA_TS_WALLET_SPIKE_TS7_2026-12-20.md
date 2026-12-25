# Spike: full TypeScript 7.1.2 in the Expo app

Status: research evidence, not a decision. Date: 20 Dec 2026. Produced by a spike subagent; native Xcode/Gradle builds not rerun.

---

# Spike: полный TypeScript 7.1.2 для Expo SDK 58 (2026-12-20)

Каталог: /Volumes/Transcend/qaspa-spike-r2/spike-ts7 (копия spike-shell без node_modules и билд-артефактов; pnpm-lock.yaml удалён и сгенерирован заново). Lint-эксперимент с eslint: /Volumes/Transcend/qaspa-spike-r2/spike-ts7-eslint. Репозиторий Qaspa и GitHub не трогались.
Окружение: node v26.15.1, pnpm 12.30.1 (corepack-шим сломан, запуск напрямую `~/.cache/node/corepack/v1/pnpm/12.30.1/pnpm`, `--store-dir /Volumes/Transcend/qaspa-spike-r2/.pnpm-store`), expo 58.1.4, react-native 0.88.2, expo-router 58.1.1.
Исходный спайк уже имел typescript 7.1.2 во всех пакетах кроме apps/app (~6.0.3), то есть два TS в lock. Замена: `sed 's/~6.0.3/7.1.2/' apps/app/package.json`, `pnpm install` (8m16s, 537 пакетов, без overrides).

## 1. tsc 7.1.2 --noEmit
- `apps/app/node_modules/.bin/tsc -v` -> `Version 7.1.2`.
- Конфиг по умолчанию (moduleSuffixes [".web",".native",""]): `tsc --noEmit` -> exit 0, ошибок 0. Проверен через `--listFilesOnly`: берётся Select.web.tsx, vault.web.ts.
- tsconfig.native.json (extends + moduleSuffixes [".native",""]): exit 0, 0 ошибок; в списке Select.native.tsx и vault.native.ts (вместо Select.web.tsx).
- apps/desktop `tsc --noEmit` -> exit 0.
- Реальных type-ошибок нет, правок кода не потребовалось.

## 2. Экспорт
- `CI=1 npx expo export -p web --output-dir dist-web` -> OK, 7 бандлов (entry 1.1MB), 4с.
- `npx expo export -p ios --output-dir dist-ios` -> OK, Hermes `entry-*.hbc` 2.5MB, 8с.

## 3. expo start smoke
- `npx expo start --web --port 8197`; curl /send -> 200; Playwright: страница "Send" со всеми полями (Recipient, Amount, Asset combobox QSP, кнопка Send), консоль 0 errors / 0 warnings.
- Дополнительно: `app.config.ts` (TypeScript-конфиг) грузится: `npx expo config --json` -> name из ts-конфига. Expo 58 (`@expo/require-utils` typescript.js) имеет явную ветку под TS 7.1 API (`typescript/sync`, `API.transpileModule`) - то есть поддержка есть из коробки.
- Обратите внимание: `require('typescript')` в TS 7 возвращает только `version`/`versionMajorMinor`; старого JS API (createProgram, transpileModule) нет. Это ключ ко всему пункту 7-8.

## 4. expo-doctor (expo-doctor@1.21.9)
До: `17/20 checks passed`. По TypeScript:
```
✖ Check that packages match versions required by installed Expo SDK
❗ Major version mismatches
package     expected  found
typescript  ~6.0.3    7.1.2
```
Остальные 2 падения не про TS (.expo не в gitignore; native-папки + prebuild-поля в app.json).
Обход: в apps/app/package.json `"expo": {"install": {"exclude": ["typescript"]}}` -> doctor `18/20` (TS-жалоба исчезла), `npx expo install --check` -> "Skipped checking dependencies: typescript ... Dependencies are up to date".

## 5. Typed routes
`experiments.typedRoutes: true`. Удалил `.expo/types`, запустил dev-сервер -> `.expo/types/router.d.ts` сгенерирован заново, байт-в-байт как раньше (diff пуст), содержит "/send". Проверка: временный файл `<Link href="/nope-route">` -> tsc 7 ошибка TS2322 (route union), `/send` ок. Работает.

## 6. Без глобального override / pnpm
Overrides не использованы вообще. Один pnpm-lock.yaml в корне, `typescript@7.1.2` единственная версия в lock (`pnpm ls -r --depth Infinity typescript`: везде 7.1.2; `pnpm why`: "Found 1 version of typescript"). Peer-ы expo-пакетов (`@expo/require-utils`: `typescript ^5 || ^6 || ^7`, `2g`: `>=5.8.0`) принимают 7. Сломалось только: (а) expo-doctor/`expo install --check` (лечится exclude), (б) `pnpm peers check`: единственная жалоба `@react-native/metro-config` 0.89.1 vs 0.88.2 - не про TS, была и в исходном спайке. Exact-версии: typescript "7.1.2" без caret во всех package.json.

## 7. Линтинг
### typescript-eslint 8.76.0 (latest) + eslint 10.17.0
- Вариант A/B/C: только typescript@7.1.2 -> eslint падает при загрузке конфига (даже без type-aware и с `projectService.EXPERIMENTAL_backend: 'tsgo'`):
  `Error: typescript-eslint does not support TS 7.0. ... See also .../issues/10940 for tracking typescript-eslint's support for TS >=7.1`. Peer: `typescript >=4.8.4 <6.1.0` (`pnpm peers check` -> unmet peer).
- Вариант D (документированный side-by-side): `typescript@6.0.3` + `@typescript/native@npm:typescript@7.1.2` + `parserOptions.projectService: { EXPERIMENTAL_backend: 'tsgo' }` -> eslint запускается, `no-floating-promises` ловится. Нюансы: (1) обязательно ставить TS 6 как `typescript` - это нарушает правило "TS >= 7.0.2 везде"; (2) не подтверждал, что реально использовался tsgo-процесс, а не TS 6 (результат идентичен варианту E на TS 6); (3) по поиску: backend - PR #12803, не поддерживает `parserOptions.project`/`programs`. Источники: github.com/typescript-eslint/typescript-eslint/issues/10940, сообщение ошибки выше.
- Вывод: eslint с typescript-eslint на чистом TS 7 запустить нельзя.

### oxlint 1.98.0 + oxlint-tsgolint 7.1.2000 (latest stable)
`pnpm add -Dw oxlint@1.98.0 oxlint-tsgolint@7.1.2000`; `.oxlintrc.json` (plugins typescript, react; correctness=error + no-floating-promises, no-misused-promises, no-unnecessary-type-assertion).
- `oxlint <src dirs>` -> 0 замечаний.
- `oxlint --type-aware --tsconfig apps/app/tsconfig.json <src dirs>` -> работает, ~1.1с, находит 5 реальных замечаний (send.tsx unbound-method x2, settings.tsx no-floating-promises и no-misused-promises, Select.web.tsx no-unnecessary-type-assertion).
- `--type-check` тоже работает (дублирует tsc).
- Осторожно: без `ignorePatterns` для node_modules oxlint ходит по symlink-ам workspace в node_modules; нужен `**/node_modules/**`.
- Вывод: oxlint type-aware полностью работает на TS 7.1.2 без TS 6. Нет экосистемы eslint-плагинов (react-hooks, expo и т.д. - только частично через jsPlugins; не проверял).

## Jest (packages/core)
`jest@30.5.2 babel-jest@30.5.2 @babel/core@7.29.21 @babel/preset-env@7.29.20 @babel/preset-typescript@7.29.17 @types/jest @jest/globals`; `jest.config.cjs` (JS, не TS), `babel.config.cjs`. Тест `src/sendForm.test.ts` (validate): `pnpm test` -> 2 passed, 1.0s. `tsc --noEmit` на тесте с TS 7 -> exit 0.
Грабли: latest stable Babel 8.1.x не подходит - babel-jest 30 требует @babel/core 7 (peer); пришлось закрепить 7.29.x. Jest TS-конфиг (jest.config.ts) требовал бы ts-node/jiti - не использовал. Vitest 5.1.2 не пробовал.

## 8. Правило "TypeScript >= 7.0.2, включая embedded compiler APIs" для этого приложения
Факты по lockfile (`ls node_modules/.pnpm | grep -iE '^(ts-|tsx|jiti|typescript|@typescript)'`): только `typescript@7.1.2` и `@typescript/typescript-darwin-arm64@7.1.2`; ни одного TS < 7, ни ts-node/ts-jest/ts-morph. Babel (`@babel/plugin-transform-typescript`, preset-typescript) не зависят от пакета typescript. Metro/expo-пакеты не бандлят свой typescript; используют peer (`typescript` как peer у `@expo/require-utils`, `2g`) и корректно работают с TS 7.1 sync API.
Выполнимо для текущего набора: tsc, expo (export web/ios, start, typed routes, TS-конфиги), jest+babel-jest, oxlint type-aware.
Инструменты, которые НЕ удовлетворяют правилу (проверено / по peer-метаданным npm на 2026-12-20):
- typescript-eslint 8.76.0: падает на TS 7 (peer <6.1.0); работает только с TS 6 рядом - нарушение правила (проверено).
- ts-jest 29.4.15: peer `typescript >=4.3 <7` (по npm metadata, не запускал).
- ts-morph 28.0.0: зависит от `@ts-morph/common ~0.29.0`, который тащит собственный TS (встроенный compiler API на старой ветке; по метаданным, содержимое пакета не распаковывал) - несовместим с правилом.
- typedoc 0.28.20: peer TS 5.0-6.0.x.
- ts-node 10.9.2: peer `>=2.7`, но использует старый JS API, на TS 7 нерабочий (не проверял).
- Expo-doctor / `expo install --check` ожидают ~6.0.3 (лечится `expo.install.exclude`). Нужно следить, что Expo SDK 58 официально закрепляет TS 6.0.x: это "major mismatch" по версии, а не поломка.
Итог: правило выполнимо для приложения, если lint = oxlint (type-aware) а не typescript-eslint, тесты = jest+babel-jest (или vitest), а ts-morph/ts-jest/typedoc не используются.

## Риски
- Expo SDK 58 официально ожидает TS ~6.0.3; 7.1.2 работает, но это вне матрицы поддержки Expo (нужен exclude и ответственность за регрессии).
- Старый JS API у `require('typescript')` отсутствует: любые кастомные скрипты на compiler API нужно переписывать на `typescript/sync`/`async` (API помечен нестабильным в 7.1).
- oxlint/tsgolint (версия 7.1.2000) молодые; peer у oxlint `oxlint-tsgolint >=7.0.2008`.
- Тест экспорта iOS - только Hermes-бандл; нативные сборки (Xcode/Gradle) с TS 7 не запускались (TS в них не участвует, но не проверено).
