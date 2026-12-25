# DX слотов и точек расширения при большом числе вкладов (отчёт агента, 2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. The source lists not verified: react-slot-fill, Module Federation, Strapi/Payload, Kubernetes; Eclipse only partly.

Проверено по первичным источникам: VS Code, Backstage, Grafana, Medusa, WordPress add_action; Eclipse частично; не проверено: react-slot-fill, Module Federation, Strapi/Payload, Kubernetes.

## Факты

VS Code (https://code.visualstudio.com/api/references/contribution-points, https://code.visualstudio.com/api/references/activation-events)
- Вклады и события активации декларируются в package.json. Порядок внутри группы меню: суффикс `@<number>` (`"group": "myGroup@1"`), `navigation` всегда сверху. Видимость: `when`-выражения. С 1.74 события активации выводятся из `contributes` автоматически. Событие `*` рекомендуют только если ничего другого не подходит.

Backstage, новая frontend-система (https://backstage.io/docs/frontend-system/architecture/extension-blueprints, .../extensions, .../building-apps/app-visualizer)
- Вклад создаётся blueprint-ом: `PageBlueprint.make({ params: { path, loader: () => import(...) } })`. Свой blueprint: `createExtensionBlueprint({ kind, attachTo: { id, input }, output, factory })`. Типизированные data refs: `createExtensionDataRef<string>().with({ id })`. Формат id: `[<kind>:][<namespace>][/][<name>]`, namespace по умолчанию id плагина. Расширение attach-ится ровно к одному input. Дубли id: ошибка или override. Включение через конфиг ставит расширение в конец списка. Есть app-visualizer (tree/graph/detailed/text). Документация помечает систему alpha.

Grafana (https://grafana.com/developers/plugin-tools/how-to-guides/ui-extensions/register-an-extension.md, .../create-an-extension-point)
- Вклад: `new AppPlugin().addLink({ title, targets: [PluginExtensionPoints.DashboardPanelMenu], path })`, `.addComponent(...)`. Потребитель: `usePluginLinks({ extensionPointId, context, limitPerPlugin })`. Id точки с префиксом владельца (`grafana/` или `{plugin-id}/`). Вклады надо перечислять в plugin.json (дрейф кода и метаданных). Контекст иммутабелен. API ломали несколько раз (extensionPointId -> targets, getPluginExtensions удалён в Grafana 12).

Medusa admin (https://docs.medusajs.com/learn/fundamentals/admin/widgets)
- `defineWidgetConfig({ zone: "product.details" })`, id по умолчанию выводится из пути файла; префикс против коллизий рекомендован. Суффиксы зон `.before/.after` deprecated с v2.17.2: виджеты встают в конец зоны, позицию меняет пользователь через Layout Configurations.

WordPress (https://developer.wordpress.org/reference/functions/add_action/): приоритет по умолчанию 10, равные по порядку добавления.

## Что масштабируется / что болит
- Масштабируется: декларация вкладов без запуска кода; автогенерация служебных деклараций; префиксы владельца в id; blueprint на вид вклада; типизированный payload через ref; dev-визуализатор дерева.
- Болит: порядок (Backstage: в конец списка; Medusa отказалась от before/after); коллизии id; дрейф метаданных и кода (Grafana); частые breaking-изменения API; лимиты вкладов на плагин (`limitPerPlugin`).
- Мнение агента (не проверено первоисточником): WordPress страдает от строковых хуков без типов, числовых приоритетов (все берут 10 или 9999) и скрытой связности.

## Рекомендации поверх @extension-foundation/core (мнение агента)
1. Типизированные `defineSlot` / `contribute` (~150-300 строк).
2. Lint манифестов в CI: уникальность id, существование точки, совместимость ревизии (~200-400).
3. `explain()` - текстовый дамп "точка -> вклады -> кто отклонён и почему" (~100-250); UI-оверлей позже.
4. Contract test kit при 10-20 вкладах (~150-300).
Избегать: числовых приоритетов как основного механизма; кодогенерации id раньше typed refs; permission-модели до сторонних плагинов; параллельных старого и нового API.
