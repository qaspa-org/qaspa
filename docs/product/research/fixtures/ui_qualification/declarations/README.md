# Изоляция ошибок деклараций

Результаты и границы — [сводка](../../../QASPA_TS_WALLET_UI_QUALIFICATION_RESULTS_2026-12-21.md). Это не исправление шаблона. Снимок оригинального lock сохранён как `template-pnpm-lock.yaml`; сам шаблон и его файлы не изменять.

На Linux x86_64 использовались Node 26.12.1, pnpm 11.28.10. Получить официальную версию `npm pack expo-template-blank-typescript@58.0.40`, распаковать её в пустой `<scratch>/expo-clean`. Она лицензирована 0BSD. В каждом каталоге `profiles/` сохранены фактические `package.json` и отдельный lock. `profiles.ts` генерирует варианты из исходного `expo-clean`; исходный шаблон уже задаёт Expo 58.1.4, React 19.3.0, RN 0.88.2 и TS 6.0.3. `router` добавляет Router и его нужные peer-пакеты, `web` — React DOM и RN Web, `tamagui` — Tamagui и config, варианты `*-types` добавляют реальные `@types/react-dom`. `ts7` меняет только TypeScript. Их `probe.ts` добавляет явный импорт соответствующего слоя: подсчёты показывают ошибки всей получившейся комбинации, а не математическую разницу дефектов пакетов.

В каждой независимой папке выполнить первоначальную установку без lifecycle scripts, затем повторить frozen offline с отдельным store и сохранить lock:

```sh
pnpm install --ignore-scripts --store-dir "$SPIKE_STORE"
pnpm install --frozen-lockfile --offline --ignore-scripts --store-dir "$SPIKE_STORE"
pnpm exec tsc --noEmit --skipLibCheck false --lib ESNext --pretty false
pnpm exec tsc --noEmit --skipLibCheck false --lib ESNext,DOM --pretty false
pnpm exec tsc --noEmit --pretty false
```

Последний запуск использует `skipLibCheck` из Expo. Native-подобный `lib ESNext` — диагностический контроль, не свидетельство работающего нативного приложения. Ошибки и lockfile этих запусков находятся в `logs/` и `profiles/`. Для реального снимка шаблона сначала выполнить frozen install и `pnpm build`, затем команду из §9. Без предварительной сборки его внутренних пакетов наблюдаются четыре дополнительные ошибки их разрешения, сохранённые отдельно.
