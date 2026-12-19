# Плагины и слоты: порядок, типизированный реестр, изоляция сбоев (2026-12-19)

**Date:** 19 December 2026. **Status:** research evidence, not a decision. It does not approve an architecture, package, D-item, CI gate or implementation branch; owner decisions still need Decision Register entries. Direction context: [TS wallet direction](QASPA_TS_WALLET_DIRECTION_2026-12-19.md).

**How produced:** research subagents using primary sources (repository clones, `gh api`, `npm view`, official documentation); figures were collected on 19 December 2026 and were not independently re-verified. Labels for facts, opinions and unverified items are kept as in the source. Items labelled as general knowledge were not re-checked in this session.

Метки: [V] - проверено по первоисточнику (ссылка, дословная цитата в тексте); [К] - из общих знаний, в этой сессии НЕ перепроверено (Eclipse/OSGi, Drupal, Gatsby/Strapi/Payload, Android, browser extensions, Koa/Redux); [М] - моё мнение/предложение.

## 0. Что уже есть у нас (проверено по коду)

Источник: clone extension-foundation, `packages/core/src/features/contributions/`.
- `matchPointContributions(input, points)` проверяет только совместимость пакета contributions с точками владельца. Docstring: "Compatibility neither executes the four operations nor selects providers, orders wrappers, creates subscriptions, grants authority or owns runtime lifetime." [V] Значит порядок в ядре вообще не решается, и это правильно: место решения - над матчером.
- Envelope contribution строго фиксирован: ключи `contract,extensionPoint,id,operation,payload,required,schemaVersion` (schemaVersion === 2). Поля для порядка нет. [V]
- Точка владельца может иметь несколько ревизий одного id одновременно (`Map<id, Map<revision, point>>`); дубль (id, revision) -> `invalid-owner-points`; дубль contribution id в батче -> `duplicate-contribution-identity`. Контракты внутри точки: ключ `operation:id:revision`. [V]
- Id: `^[a-z][a-z0-9]*(?:[._/-][a-z0-9]+)*$`; id владельца (точки, контракта) обязан содержать хотя бы один разделитель (`ownerIdentity`, `+` вместо `*`). Лимит длины `contributionLimits.identityUnits`. [V]
- В docs/research/plugin-author-contracts-and-independent-development.md (probe-таблица): "17 | Retain: Add cardinality, order and conflict are point-owned"; "20 | Replace selects one permitted provider ... protected invariants and authorization are outside replaceable points"; "18 | Probe: Observe must not alter or hold the foreground result"; "19 | Decorate uses an explicit same-generation suffix"; "No universal ordering across unrelated points is inferred." [V] То есть принцип "порядок принадлежит владельцу точки" уже принят. Мои рекомендации его не нарушают, а уточняют форму.
- Get Modular (repo agent-teams-ai/get-modular, packages/core README): `defineModule({ moduleId: "example/app", implementationId: "example/app/default", owner: { authority: "example", path: ["app"] }, provides, slots })`, `required/optional/many`, детерминированный план + digest, "Repeated binding records for one consumer/slot are rejected with `binding.duplicate-record`; they are not merged or resolved by first/last wins." Id модуля - slash-путь, с явным `owner.authority`. [V] Диагностика "missing/ambiguous/cyclic slot failures" - probe 14 в плане extension-foundation, GM #289. [V]

Вывод: у нас уже есть (1) детерминированный компилятор плана с дайджестом, (2) slash-namespace для модулей, (3) принцип "порядок принадлежит точке". Не хватает: формы данных порядка, алгоритма, id-правил для точек/contribution, политики сбоев.

---

## A. ПОРЯДОК между contributions

### A.1 Что делает индустрия (факты)

| Система | Механизм | Источник / цитата |
|---|---|---|
| Rollup | Порядок = порядок массива plugins у пользователя; у хука `order: "pre"/"post"`. | rollupjs.org/plugin-development: "all of them will be run in the specified plugin order"; `order`: "either run this plugin first ("pre"), last ("post"), or in the user-specified position"; "If several plugins use "pre" or "post", Rollup runs them in the user-specified order." [V] |
| Vite | Фиксированные корзины (phases): alias, user `enforce:'pre'`, core, user без enforce, build, user `enforce:'post'`, post-build. Внутри корзины - порядок массива. | vite.dev/guide/api-plugin: "A Vite plugin can additionally specify an `enforce` property ... to adjust its application order." [V] |
| tapable (webpack) | `stage` (число, по умолчанию 0) + `before` (имя таппа). | github.com/webpack/tapable: "Taps with a lower stage run before taps with a higher stage. Taps with the same stage run in registration order."; "The tap is inserted before the named tap(s). Unknown names are ignored." [V] (пересказ fetch-инструмента README; дословность не гарантирую) |
| Babel | Позиционно: "Plugins run before Presets. Plugin ordering is first to last. Preset ordering is reversed (last to first)." | babeljs.io/docs/plugins [V] |
| VS Code menus | `group@order`; `navigation` всегда первая; группы сортируются лексикографически; внутри группы: "The order inside a group depends on the title or an order-attribute"; видимость - `when`. | code.visualstudio.com/api/references/contribution-points [V] |
| WordPress | Числовой priority, default 10, "Lower numbers correspond with earlier execution"; при равенстве - порядок добавления. | developer.wordpress.org/reference/functions/add_action/ [V] |
| systemd | `Before=/After=` - ограничения-рёбра, отдельно от зависимостей: "requirement dependencies do not influence the order in which services are started or stopped"; без ordering-ребра: "no ordering takes place". Про разрешение циклов в загруженном куске страницы ничего не нашёл. | freedesktop.org systemd.unit [V]; обработка циклов (systemd удаляет job-ы, логирует "Found ordering cycle") [К] |
| Kubernetes admission | Порядок вебхуков не фиксируется контрактом; "A single ordering of mutating admissions plugins (including webhooks) does not work for all cases"; `reinvocationPolicy` default Never, "Webhooks that use this option may be reordered to minimize the number of additional invocations."; mutating идут раньше validating (две фазы). | kubernetes.io/docs/reference/access-authn-authz/extensible-admission-controllers/ [V] |
| Backstage frontend | Порядок прикреплённых extension = порядок в конфиге/включения; рекомендация держать order-sensitive extension выключенными по умолчанию. Дерево с одним `attachTo` на extension => циклов в дереве нет. | backstage.io/docs/frontend-system/architecture/extensions: "pushing it to the end of the list"; "the order in which their are enabled in the configuration" [V, пересказ инструмента] |
| Medusa v2 widgets | Зона (`zone`), порядок между виджетами не специфицирован: "Widgets are now placed at the end of the zone"; `.before/.after` "have no effect ... in Medusa v2.17.2 and later" (кроме login); пользователь двигает виджеты через Layout Configurations. | docs.medusajs.com/learn/fundamentals/admin/widgets [V] |
| Eclipse/OSGi start levels, Drupal weights, Gatsby/Strapi/Payload, Koa/Redux middleware, Android init | OSGi: числовые start levels; Drupal: числовой `weight` + алфавит при равенстве; Koa/Redux: порядок массива; Android init: `class`/`on` триггеры. | [К], не проверялось |

Наблюдения (мои выводы из фактов):
1. Все зрелые системы объединяют не более 2 осей: грубая фаза (enforce/stage/two-phase K8s/navigation group) + тонкая настройка (позиция/before/@order). Чистый глобальный numeric priority остаётся только в WordPress/Drupal-стиле и известен гонкой "все ставят 1/-999".
2. Регистрационный/установочный порядок ("same priority -> as added") - самая частая причина нестабильности: порядок зависит от порядка загрузки (WordPress, tapable). У нас в планах plugins приходят из composition, и "same plugins -> same order" - явное требование, значит tie-break только по каноническому ключу, не по порядку прихода.
3. `before` на несуществующий id у tapable молча игнорируется [V]. Для сотен плагинов это тихая потеря намерения; нужна диагностика.
4. Kubernetes сам признаёт, что единый порядок не подходит всем, и пришёл к фазам + reinvocation. Medusa отказалась от `.before/.after` и ушла в пользовательскую раскладку - сигнал, что author-declared relative ordering между чужими виджетами плохо масштабируется как публичный контракт.

### A.2 Рекомендация [М]: "фазы владельца + необязательные ограничения внутри фазы + детерминированный tie-break + слой пользовательской раскладки у владельца"

Принцип: порядок - политика точки (point-owned), плагин лишь выражает намерение в рамках словаря, выданного владельцем.

**Форма данных**

Объявление у владельца (в `OwnerExtensionPoint`, расширение v3, или соседний `PointOrderPolicy`, привязанный к point id+revision):
```ts
interface OrderPolicy {
  phases: readonly string[];          // упорядоченный словарь: ["first","early","default","late","last"]
  defaultPhase: string;               // обязателен, должен быть в phases
  constraints: "none" | "within-phase"; // разрешены ли after/before (по умолчанию within-phase)
  onCycle: "refuse-batch" | "quarantine-members";
  onUnknownTarget: "ignore-with-diagnostic" | "refuse";
  layout?: boolean;                   // читает ли владелец пользовательскую раскладку
}
```
Намерение у плагина (в envelope contribution, optional поле `placement`; либо в payload под схемой владельца, см. ниже):
```ts
interface Placement { phase?: string; after?: readonly string[]; before?: readonly string[] } // ids contribution
```
Числовых priority в публичном API нет. Свойства `first/last`-абсолютов выражаются фазами (`first` может занимать только то, что владелец разрешил: `phases` по умолчанию без `first/last` для сторонних, они резервируются для владельца - "что показывать авторам: только phases и after/before; всё остальное (onCycle, layout, reserved phases) только владельцу/хосту").

**Алгоритм** (чистая функция `orderContributions(policy, matched, layout?) -> {ok, order, diagnostics}`, вне `matchPointContributions`):
1. Валидировать phase каждого contribution против `policy.phases`; неизвестная -> диагностика `order.unknown-phase` (refuse для required, omit для optional, как уже сделано для unknown point).
2. Применить `layout` (пользовательские оверрайды phase/position по contribution id) - только если `policy.layout`; слой данных, не код.
3. Для каждой фазы (в порядке словаря): построить граф из `after/before` только между участниками этой фазы. Ссылка на участника другой фазы -> `order.cross-phase-constraint` (противоречие или бессмысленно, потому что фазы уже упорядочены; сообщать, не молчать). Ссылка на отсутствующий id: по `onUnknownTarget` (по умолчанию игнорировать, но с диагностикой уровня info: опциональный плагин может быть не установлен - это норма).
4. Топологическая сортировка Kahn'ом с детерминированным выбором следующего узла: минимум по каноническому ключу `contribution.id` (кодовые единицы, не locale!). Тем самым результат зависит только от множества contributions и их ограничений, не от порядка загрузки.
5. Циклы: обнаружить остаток после Kahn, найти SCC (Tarjan) и вернуть путь `a -> b -> c -> a`. Политика: `refuse-batch` (для критичных точек - как `required`) или `quarantine-members` (исключить участников SCC из фазы, остальные выстроить, диагностика `order.cycle` с именами). 
6. Результат включается в план GM (компиляция уже детерминирована и имеет digest) => порядок можно сравнивать между инсталляциями дайджестом. Меняется множество плагинов - меняется digest, это ожидаемо.

**Стабильность**: инвариант "тот же набор + те же ограничения + тот же layout => тот же порядок" проверяется property-тестом на случайных перестановках входа (shuffle(input) даёт идентичный output). Добавление нового плагина без ограничений вставляет его в позицию по id внутри его фазы - может сдвинуть соседей по алфавиту. Это осознанный компромисс: порядок "по умолчанию" внутри фазы считать несущественным; существенный порядок должен быть выражен ограничением или отдельной фазой. Владельцу точки с существенным порядком советовать: фазы вместо длинных цепочек after.

**Режимы отказа / что критично**
- Транзитивные "after"-гонки: A after B, B after C, C after A у независимых авторов -> цикл только при совместной установке, ни один тест автора это не поймает. Нужна диагностика на уровне плана (GM compile), а не на рантайме; и политика `quarantine-members` по умолчанию для UI-точек (лучше потерять два виджета, чем весь экран), `refuse-batch` для security/decorate-точек.
- Ограничения как скрытая связность: `after: ["acme/billing/invoice-widget"]` связывает плагин с чужим id. Решение: ограничения мягкие (без цели - игнор), не создают зависимость установки; жёсткая зависимость - это отдельный слот/require в GM, не ordering (systemd так и разделяет: ordering ортогонален requirement [V]).
- Расползание фаз: если владелец добавит 12 фаз, получится numeric priority под другим именем. Рекомендую 3-5 фаз, ревью словаря как публичный контракт; смена словаря = новая ревизия точки.
- Decorate/wrapper-цепочки: порядок определяет семантику (внешний/внутренний). Для decorate не разрешать `constraints`, только фазы `outer/default/inner` и tie-break по id, иначе чужой плагин может влезть под security-обёртку. Это согласуется с их "explicit same-generation suffix" [V].
- Смена id contribution = смена порядка при tie-break: id - часть публичного контракта, не переименовывать без revision.
- Пользовательская раскладка (layout) сохраняется по id; при удалении плагина осиротевшие записи нужно показать/почистить, не применять молча.

**Что в LOC** [М, оценки]: `orderContributions` + типы ~170-230 строк; диагностики/Tarjan-путь ~60; расширение envelope/schemaVersion 3 и валидация `placement` ~60-100; тесты (shuffle-property, цикл, cross-phase, unknown target) ~250. Итого ~550-650 строк, уверенность оценки умеренная.

**Placement: envelope или payload?** [М] Рекомендую поле envelope `placement` (общий словарь, общие диагностики, единая реализация на все точки - это ровно правило "одна задача - одна реализация"). Payload-вариант размножит реализации по точкам. Цена: schemaVersion 3, но breaking change на MVP допустим по вашим правилам; нужен migration note.

### A.3 Альтернативы

**Альт. 1: числовой priority (WordPress/Drupal/tapable stage).** + проще всего (~50 строк), знакомо. - гонка чисел, не выражает "после конкретного X", магические константы, коллизии при равенстве решаются порядком загрузки (нестабильность), нужен tie-break всё равно. Годится для малых, закрытых систем, не для сотен независимых авторов.

**Альт. 2: глобальные before/after без фаз (systemd).** + выражает любое отношение, топосорт и циклы - понятная теория. - в масштабе сотен плагинов цикл возникает при совместной установке; нужен глобальный анализ; медленное сходимое поведение при неудачных ограничениях; чужие id в метаданных плагина. Systemd работает потому, что unit-файлы под одним дистрибутивным ревью. Medusa отказалась от `.before/.after` [V].

**Альт. 3: только пользовательская/владельческая раскладка (Backstage config order, Medusa Layout Configurations, VS Code group@order под управлением владельца).** + нет конфликтов между авторами, максимально честно. - нулевой разумный порядок "из коробки" без конфигурации; не воспроизводимо без конфига; для headless-цепочек (decorate) неприменимо. Хороший верхний слой (мы его включили как `layout`), но не единственный механизм.

Итог: выбрана комбинация фаз (грубо, публично) + within-phase ограничения (тонко, опционально) + layout (владелец/пользователь) + tie-break по id. Всё остальное - не выставлять авторам.

---

## B. ТИПИЗИРОВАННЫЙ реестр и ID

### B.1 Факты
- Module augmentation в TS: "You can't declare new top-level declarations in the augmentation — just patches to existing declarations."; "Default exports also cannot be augmented". Эффект применяется только если файл с `declare module` попал в программу (в примере consumer делает `import "./map"`). typescriptlang.org/docs/handbook/declaration-merging.html [V]. Мои выводы [М]: глобальный реестр через augmentation даёт тихие побочные эффекты при импорте, нет дубль-детекта по значению (конфликт интерфейсных свойств с разными типами = ошибка TS, но одинаковые типы сливаются молча), зависит от версий пакетов (два экземпляра пакета - две разные augmentation-цели), и вообще не существует в рантайме - ни id не проверить, ни манифест не собрать.
- Backstage backend: `createExtensionPoint<T>({ id: 'scaffolder.actions' })`, точка экспортируется из node-library пакета и импортируется по ссылке; про формат id и уникальность "The doc doesn't give rules"; ломающие изменения: создать новую точку с другим именем (`...V2ExtensionPoint`). backstage.io/docs/backend-system/architecture/extension-points [V, пересказ].
- Backstage frontend: id extension строится из kind/namespace/name, "it should ideally be unique across the entire Backstage ecosystem"; дубли дают ошибку либо override; data ref = id + TS-тип, повторный output с одной ref - конфликт/ошибка. [V]
- Наш код: id уже регулярно валидируются в рантайме (validId) и дубли ловятся при capture (см. раздел 0). [V]
- Branded string types, JSON schema, codegen из манифеста: [К] как классы решений; отдельных первоисточников здесь не приводил.

### B.2 Рекомендация [М]: "ref-объекты по значению (const-asserted, импорт по ссылке) + owner-prefix id как проверяемое правило + дубли ловит компилятор плана GM, рантайм - страховка"

1. **Определение точки** возвращает неизменяемый ref с phantom-типом payload:
```ts
const slot = definePoint({            // @extension-foundation/core
  id: "acme/dashboard/widgets",       // owner-prefix, см. ниже
  revision: 1,
  contracts: [{ operation: "add", id: "acme/dashboard/widget", revision: 1, validate: isWidget }],
} as const);                          // ref: PointRef<Id, Rev, Payload>
```
`Payload` выводится из `validate` (type predicate), не декларируется второй раз.
2. **Contribution** создаётся через ref: `contribute(slot, { id: "acme/billing/invoice-widget", payload })`; TS проверяет payload по ref, а id по шаблонному типу `` `${ModuleId}/${string}` ``, где `ModuleId` - литеральный тип id модуля-автора (из `defineModule`). Строка id в wire-формате остаётся простой строкой; ref нужен только на этапе авторинга.
3. **Wire/рантайм не доверяет типам**: `matchPointContributions` по-прежнему проверяет всё в рантайме (уже так). TS - ergonomics, не безопасность.
4. **Namespace-правило (единое для GM и extension-foundation)** [М]:
   - Любой id = `<moduleId>/<local>`, где `<moduleId>` - id модуля-объявителя из Get Modular (его формат уже slash-путь, `example/app`). Для точки: `<ownerModuleId>/<pointName>`; для contribution: `<contributorModuleId>/<localName>`; контракт: `<ownerModuleId>/<contractName>`.
   - Проверка "prefix = id объявившего модуля + `/`" выполняется в compile плане GM (он знает, какой модуль что объявил) - диагностика `id.namespace-violation`. Тем самым один владелец на id, дубли невозможны между модулями (разные префиксы) и локализованы внутри модуля.
   - Совпадение с уже существующим `ownerIdentity` (обязателен разделитель) - естественно; разделители `[._/-]` разрешены, но для prefix-правила использовать только `/` как граница модуля. Нужно зафиксировать: module id не может заканчиваться совпадением с чужим module id + `/` (иначе `acme/app` и `acme/app/plugin` дают неоднозначность владельца). Рекомендую проверку "ни один moduleId не является строгим префиксом-по-сегментам другого", либо (проще) в id включать явную границу: `<moduleId>#<local>`. `#` сейчас не проходит `validId` - потребуется расширение regexp. Решить: [М] я бы выбрал `#` (однозначный парсинг, по образцу URL fragment), цена - расширить regexp и миграция.
   - Это не проверено: GM может уже иметь правила сегментов/authority (`owner.authority` + `path`); перед принятием сверить с GM #289/диагностиками и source-of-truth в repo get-modular/docs. [Не проверено до конца]
5. **Версионирование**: целочисленная `revision` (уже есть), несколько ревизий точки одновременно у владельца (поддерживается кодом [V]); правила: additive-изменение payload (необязательные поля) не меняет revision; несовместимое - новая revision, владелец держит старую N релизов. Лучше, чем Backstage `V2ExtensionPoint` именование (имя в имени), потому что matcher сам выбирает ревизию и для `required:false` даёт omit с причиной `unsupported-point-revision` [V].
6. **Дубли**: (a) build-time: GM compile отвечает за "один id - один владелец" по prefix-правилу и за дубли `binding.duplicate-record`-стиля; (b) lint/TS: ничего не ловит (литерал в двух файлах - просто две константы), поэтому TS не считать защитой; (c) runtime: уже есть `duplicate-contribution-identity` и `invalid-owner-points` [V]. Обязательно: тест на сотнях модулей, что компиляция плана даёт один и тот же список дублей.

### B.3 Отвергнутые/альтернативы
- **Альт. 1: module augmentation registry (`interface SlotRegistry { "acme/x": Payload }`).** + удобные строковые литералы, автокомплит. - см. B.1: нет рантайма, нет проверки дубля значением, зависит от импорта, ломается при двух копиях пакета, один глобальный интерфейс на сотни модулей тормозит tsserver [К]. Допустим как тонкий опциональный слой поверх ref-ов, не как источник истины.
- **Альт. 2: codegen из манифестов (JSON schema/manifest -> .d.ts).** + единый источник для TS, рантайма и документации, дубли ловятся при генерации, подходит для сторонних плагинов без TS. - ещё один build-шаг, стейл-артефакты, больше инфраструктуры (~500-800 строк + CI). Хорош как следующий шаг, когда появятся не-TS авторы; GM уже производит план с digest, из него генерацию можно добавить позже, не меняя форму ref-ов.
- Branded strings (`type PointId = string & {__b: "point"}`) - защищают от перепутывания id точек и contribution, дёшево (~20 строк), но не несут payload-тип; используем внутри ref-ов, не как самостоятельное решение.

**LOC** [М]: `definePoint/contribute` + типы ~120-160; prefix-проверка в GM compile ~80-120 + диагностика; тесты типов (`tsd`/expectTypeOf) ~100-150. Итого ~300-430.

Риски: (1) "owner-prefix" ломает уже зафиксированные в фикстурах id (нужен миграционный проход, breaking допустим на MVP); (2) сложные conditional-типы замедляют TS-компиляцию при сотнях точек - держать типы простыми (литерал + generic), мерить на синтетике 1000 точек (в GM README уже есть практика "1,000 literal declarations" [V]).

---

## C. ИЗОЛЯЦИЯ СБОЕВ

### C.1 Факты
- React: error boundaries не ловят ошибки в "Event handlers", "Server side rendering", "Errors thrown in the error boundary itself", и "Asynchronous code (e.g. setTimeout or requestAnimationFrame callbacks)" (кроме `startTransition`). react.dev/reference/react/Component [V].
- Backstage frontend: `ExtensionBoundary` оборачивает extension в Suspense + error boundary c fallback; "it would prevent the rest of the plugin to crash." [V, пересказ]
- VS Code: отдельный Extension Host; он предотвращает "Slowing down UI operations"; "misbehaving extensions should not impact the user experience"; есть local и remote host. code.visualstudio.com/api/advanced-topics/extension-host [V]. Что хост делает при крэше - страница не говорит [V: нет информации]; известное поведение (host рестартится, в UI выводится уведомление, при повторах расширение может быть отключено/"unresponsive" профайлинг) [К].
- Grafana: "By default, Grafana requires all plugins to be signed before it loads them."; в dev-режиме подпись не требуется; уровни Community/Commercial, private - только внутри организации. grafana.com/developers/plugin-tools/publish-a-plugin/sign-a-plugin [V]. Grafana запускает frontend-плагины в одном JS realm с приложением [К] - подпись это trust-механизм, не изоляция.
- Kubernetes: `failurePolicy` по умолчанию `Fail`, допускает `Ignore`; "The timeout for an admission webhook defaults to 10 seconds" (диапазон 1-30 с). [V] Это канонический пример per-extension политики отказа и таймаута у владельца точки.
- Browser extensions (отдельный процесс/world, permissions в manifest), Android (процесс на приложение, permissions, ANR watchdog): [К], в этой сессии не подтверждено.

### C.2 Рекомендация [М]: "ContributionGuard у хоста, политика по trust-tier точки, без претензии на безопасность в одном realm"

Ключевая честность: для плагинов в одном JS realm (наш случай - модули в одной сборке) error boundary это защита от **ошибок**, а не от **злоумышленника**. Плагин в том же realm может переписать прототипы, повесить цикл в event loop, украсть токены. Настоящая изоляция = другой процесс/worker/iframe/sandbox (VS Code extension host, Grafana signed policy, browser extension worlds). Пока все плагины first-party/подписаны/в одном репо, достаточно guard-а; для сторонних кода нужен отдельный тир с iframe/worker и это отдельный проект (не строить сейчас).

**Trust-tier точки** (владелец объявляет в политике):
- `invariant`: нет replace/decorate для чужих; экран хоста рендерится без слотов, критичные части (подтверждение транзакции, ключи, аутентификация) вообще не являются точками. Согласуется с их "protected invariants and authorization are outside replaceable points" [V]. Допустимы только `observe`/`add` в отдельных декоративных слотах с изоляцией.
- `first-party`: boundary + quarantine (ниже).
- `third-party` (будущее): отдельный runtime (iframe/worker), общение по сообщениям; не входит в MVP.

**Политика отказа по операции** (в policy точки, как K8s failurePolicy [V]):
- `add` (UI слот): fallback = ничего/placeholder, остальные contributions живут.
- `observe`: ошибки/таймауты проглатываются + телеметрия, никогда не влияют на foreground (их probe 18 [V]).
- `decorate`: `onFailure: "skip" | "fail"`; по умолчанию `fail`-closed для security-обёрток, `skip` для косметических; решает владелец.
- `replace`: при сбое - откат к дефолтной реализации владельца; замена не может быть единственной реализацией инварианта.

**Механика** (на каждый contribution id):
1. UI: `<ContributionBoundary id>` = ErrorBoundary + Suspense + lazy-загрузка; `resetKeys`/кнопка retry; ошибки в event handlers и async ловить явно (React не ловит [V]) через обёртки `guard(fn)` и глобальный `onerror`/`unhandledrejection` с атрибуцией по contribution id (где возможно).
2. Headless: `await withTimeout(guard(call), policy.timeoutMs)` + `AbortSignal` (кооперативный; не прерывает синхронный бесконечный цикл - честно: это не лечится без worker/процесса). Таймаут по умолчанию задавать явно в политике точки (ориентир: K8s 10 s default [V], для UI-слотов куда меньше - сотни мс на инициализацию [М]).
3. Quarantine (circuit breaker): счётчик отказов `N=3` за окно `W=60 s` -> состояние `quarantined` до смены generation/перезапуска; в UI - "виджет отключён" + подробности в диагностике. Не сохранять карантин между запусками тихо: либо в явной пользовательской настройке, либо сбрасывать (иначе сбой навсегда "исчезает" функцию без следа). Half-open попытка при ручном retry.
4. Телеметрия: единый событийный контракт `{contributionId, pointId, revision, operation, phase: load|render|call, kind: error|timeout|quarantine, count, generation}`; без payload и PII.
5. Диагностика видима: страница/панель "contributions: ok/omitted/quarantined + причина" (одна на хост) - иначе при сотнях плагинов отладка невозможна.

**Режимы отказа, о которых нужно знать**
- Бесконечный синхронный цикл/утечки памяти в одном realm не ловятся ни boundary, ни timeout. Единственные меры: watchdog + тир с worker/iframe, либо принять как риск first-party.
- Каскадный ре-рендер: ошибочный boundary с retry без бэкоффа создаёт цикл; нужно ограничение по quarantine.
- Тихий карантин скрывает регрессии: метрика "доля quarantined" должна быть на дашборде/в CI e2e.
- Fallback может сам падать (ошибка в boundary не ловится [V]) - fallback должен быть примитивом хоста без плагинного кода.
- `required: true` contribution + сбой на загрузке: уже решено на уровне match (refuse батча) [V]; на рантайме нужна политика (деградировать экран vs остановить), её задаёт владелец.

**LOC** [М]: `ContributionBoundary` (React) ~70-100; `guard/withTimeout/quarantine` (headless-ядро, без React, в отдельном пакете) ~150-200; телеметрия-типы и sink-интерфейс ~40-60; policy-типы ~40; тесты (отказ, таймаут, карантин, reset) ~250. Итого ~550-650.

### C.3 Альтернативы
- **Только error boundary (Backstage-подход):** ~100 строк; достаточно для first-party UI, не покрывает headless/таймауты/повторы.
- **Процессная/worker-изоляция (VS Code host, браузерные расширения):** настоящая защита и от зависаний, но ~2000+ строк, сериализуемый API вместо React-компонентов, плохо сочетается с React-слотами (нужен iframe/remote UI). Рекомендую только когда появятся не-first-party плагины.

---

## D. Сводка решений для подтверждения владельцем

1. Порядок: фазы владельца + within-phase `after/before` + tie-break по id + layout; без numeric priority; placement в envelope (schemaVersion 3).
2. Реестр: `definePoint/contribute` по ref + owner-prefix id (`<moduleId>/<local>`, решить `/` против `#` как границы), проверка в GM compile, runtime как страховка; ревизии целыми числами с несколькими живыми ревизиями.
3. Сбои: ContributionGuard + политика на операцию + quarantine + телеметрия; не обещать безопасность в одном realm.

Открытые вопросы (не решал сам): `/` против `#`; точное место порядка (envelope v3 или payload); нужна ли `layout` в MVP; сверка prefix-правила с `owner.authority` в GM; отдельный пакет для guard.

Ограничения исследования: часть цитат получена через пересказ fetch-инструмента (помечены), страницы Eclipse/Drupal/Gatsby/Strapi/Payload/Android/browser extensions не загружались; "обработка циклов systemd" не подтверждена источником.
