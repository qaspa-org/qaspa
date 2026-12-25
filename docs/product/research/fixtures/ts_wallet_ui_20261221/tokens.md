# Техническое приложение: демонстрация дизайн-токенов

Здесь сохранён один изолированный эксперимент. Цвета условные. Установлены Style Dictionary 5.8.1, TypeScript 7.1.2 и @types/node 26.6.12, точные версии получены из npm. Проверка выполнялась на Node 26.15.1. Данные ниже сохранены из выполненного спайка. Перенос текста сам по себе не является независимым воспроизведением.

## Входы и реализация

Использован синтаксис DTCG Format и Color 2025.10 с объектным sRGB. Три файла объединяются вручную через `Object.assign` на верхнем уровне. Группы намеренно не пересекаются. Затем Style Dictionary разрешает алиасы. Это не реализация DTCG Resolver и не полная проверка соответствия DTCG. Форматтер принимает только непрозрачные sRGB и размеры px. Число для RN означает единицы макета, не физические пиксели. Генерируются отдельные CSS и TS для каждой комбинации. Потребитель выбирает одну тему.

Ниже полные минимальные входы и скрипты эксперимента, без lockfile и зависимостей. Имена блоков — относительные пути для восстановления файлов.

### `package.json`

```json
{
  "dependencies": {
    "@types/node": "26.6.12",
    "style-dictionary": "5.8.1",
    "typescript": "7.1.2"
  }
}
```

### `tsconfig.json`

```json
{"compilerOptions":{"target":"ES2023","module":"NodeNext","moduleResolution":"NodeNext","strict":true,"noEmit":true,"types":["node"],"skipLibCheck":true},"include":["*.mts"]}
```

### `tokens/base.json`

```json
{"space": {"medium": {"$type": "dimension", "$value": {"value": 16, "unit": "px"}}}, "radius": {"medium": {"$type": "dimension", "$value": {"value": 8, "unit": "px"}}}, "semantic": {"accent": {"$type": "color", "$value": "{brand.accent}"}, "background": {"$type": "color", "$value": "{mode.background}"}, "text": {"$type": "color", "$value": "{mode.text}"}}}
```

### `tokens/brand-forest.json`

```json
{"brand":{"accent":{"$type":"color","$value":{"colorSpace":"srgb","components":[0,0.6,0.2]}}}}
```

### `tokens/brand-ocean.json`

```json
{"brand":{"accent":{"$type":"color","$value":{"colorSpace":"srgb","components":[0,0.4,0.8]}}}}
```

### `tokens/mode-dark.json`

```json
{"mode": {"background": {"$type": "color", "$value": {"colorSpace": "srgb", "components": [0, 0, 0]}}, "text": {"$type": "color", "$value": {"colorSpace": "srgb", "components": [1, 1, 1]}}}}
```

### `tokens/mode-light.json`

```json
{"mode": {"background": {"$type": "color", "$value": {"colorSpace": "srgb", "components": [1, 1, 1]}}, "text": {"$type": "color", "$value": {"colorSpace": "srgb", "components": [0, 0, 0]}}}}
```

### `build.mts`

```typescript
import StyleDictionary from 'style-dictionary';
import { readFile } from 'node:fs/promises';

type Value = { colorSpace?: string; components?: number[]; value?: number; unit?: string; alpha?: number };
StyleDictionary.registerFormat({name:'demo', format: ({dictionary, file}) => {
  const values: Record<string,string|number> = {};
  for (const token of dictionary.allTokens) {
    const value = token.$value as Value;
    if (value.colorSpace === 'srgb' && (value.alpha === undefined || value.alpha === 1) && value.components?.length === 3 && value.components.every(n => n >= 0 && n <= 1)) {
      values[token.path.join('-')] = '#' + value.components.map(n => Math.round(n * 255).toString(16).padStart(2,'0')).join('');
    } else if (value.unit === 'px' && typeof value.value === 'number') values[token.path.join('-')] = value.value;
    else throw new Error(`Unsupported token ${token.path.join('.')}`);
  }
  if (file.destination?.endsWith('.css')) return ':root {\n' + Object.entries(values).map(([k,v]) => `  --${k}: ${typeof v === 'number' ? `${v}px` : v};`).join('\n') + '\n}\n';
  return `export const tokens = ${JSON.stringify(values, null, 2)} as const;\n`;
}});
for (const brand of ['ocean','forest']) for (const mode of ['light','dark']) {
  const source = ['base',`brand-${brand}`,`mode-${mode}`];
  const tokens = Object.assign({}, ...await Promise.all(source.map(async name => JSON.parse(await readFile(`tokens/${name}.json`,'utf8')))));
  const sd = new StyleDictionary({tokens, platforms:{demo:{transforms:['name/kebab'],buildPath:'dist/',files:[{destination:`${brand}-${mode}.css`,format:'demo'},{destination:`${brand}-${mode}.ts`,format:'demo'}]}}});
  await sd.buildAllPlatforms();
}
```

### `test.mts`

```typescript
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
for (const brand of ['ocean','forest']) for (const mode of ['light','dark']) {
 const name = `${brand}-${mode}`;
 const css = await readFile(`dist/${name}.css`,'utf8');
 const ts = await readFile(`dist/${name}.ts`,'utf8');
 const obj = JSON.parse(ts.slice(ts.indexOf('{'),ts.lastIndexOf('}')+1)) as Record<string,string|number>;
 const expected = brand === 'ocean' ? '#0066cc' : '#009933';
 assert.equal(obj['semantic-accent'],expected);
 assert.equal(obj['semantic-accent'],obj['brand-accent']);
 assert.equal(obj['semantic-background'],mode === 'light' ? '#ffffff' : '#000000');
 assert.equal(obj['semantic-background'],obj['mode-background']);
 const luminance = (hex: string) => { const c = [1,3,5].map(i => parseInt(hex.slice(i,i+2),16)/255).map(v => v <= 0.04045 ? v/12.92 : ((v+0.055)/1.055)**2.4); return 0.2126*c[0]+0.7152*c[1]+0.0722*c[2]; };
 const a = luminance(obj['semantic-text'] as string), b = luminance(obj['semantic-background'] as string);
 assert.ok((Math.max(a,b)+0.05)/(Math.min(a,b)+0.05) >= 4.5);
 assert.equal(obj['semantic-text'], obj['mode-text']);
 assert.equal(obj['space-medium'],16); assert.equal(obj['radius-medium'],8);
 const entries = [...css.matchAll(/--([\w-]+): ([^;]+);/g)];
 assert.deepEqual(entries.map(m=>m[1]).sort(),Object.keys(obj).sort());
 for (const [,key,value] of entries) assert.equal(value,typeof obj[key] === 'number' ? `${obj[key]}px` : obj[key]);
}
console.log('4 комбинации: CSS/RN, алиасы, значения и ключи проверены');
```

## Воспроизведение и наблюдение

Сохранить блоки выше по указанным именам в новом каталоге. В архиве отсутствует lockfile. При повторе транзитивные зависимости разрешатся заново, поэтому их версии могут отличаться от проверенных.

```sh
mkdir -p .tmp
export TMPDIR="$PWD/.tmp" npm_config_cache="$PWD/.tmp/npm-cache"
npm install --ignore-scripts --no-audit --no-fund
node build.mts
node test.mts
./node_modules/.bin/tsc --noEmit
```

В исходном эксперименте также выполнены `npm ci --ignore-scripts` по существующему lockfile, сборка, тесты и `tsc --noEmit`, все с кодом 0. Сборка создала восемь файлов. Тест проверил алиасы, ключи и значения CSS/TS для четырёх комбинаций: accent ocean `#0066cc`, forest `#009933`, фон light `#ffffff`, dark `#000000`, размер 16 и радиус 8. Вывод теста: `4 комбинации: CSS/RN, алиасы, значения и ключи проверены`. Численная проверка контраста обычного текста к фону дала 21:1 во всех комбинациях при пороге 4,5:1. Контраст accent как текста не утверждается.

## Готовность интеграции с Tamagui

В этом первом эксперименте интеграция ещё не проверялась. Tamagui не устанавливался, конфигурация тем и токенов Tamagui не создавалась, приложение не запускалось. TS-словарь с плоскими ключами и числовыми размерами — демонстрационный выход, а не доказанный совместимый контракт Tamagui. До интеграционного решения нужно отдельно проверить актуальные API, преобразование имён и единиц, типизацию, переключение тем и поведение на реальных web/RN рендерах. Цвета и версии здесь не являются продуктовыми решениями. Затем выполнили [отдельную проверку с оформленной кнопкой Tamagui](tamagui-theme.md).

## SHA-256 исходных файлов

Хеши фиксируют байты исходной демонстрации, включая lockfile, который в этот архив не включён. Восстановление из Markdown может изменить завершающие переводы строк и не гарантирует совпадение хеша.

```text
e6bec0d32583655f44a8c02e6742d050262935d68cb59de343617c2c07e6c3b2  package.json
bc9003cacf14814dcf2c9d15c6bb5984252d544de28902b92a0f06eae698c434  tsconfig.json
0f74add5b15c998d6fc3a2113b8d9d50ae7635d9336c049fcdee4cc19580ad6d  tokens/base.json
ac10472c4e26187e67ed79ab76370a4e1a66f8d23f576b8b39c4a2c3fb8f3319  tokens/brand-forest.json
97c26dcfb41a086f3c0cc731979897f41b66d9e084c4091eec34411090ac226f  tokens/brand-ocean.json
128bdf8e060d17b76ee14980ecb7dbcdcdbaa0186150cf43174c044bcc0249db  tokens/mode-dark.json
40e7e06d8377a9eaf2e122f34ee8f5b0a5d98a2ec2dc755722a83005ac831041  tokens/mode-light.json
1771e774d4cede3b5d9d11dba2c5a080e6fe040e186721ef3c6c99346bba82d0  build.mts
d52786b7f5dc91f4515d8002206bd07ba4968c58a6752d2f4eba71271fcfc65d  test.mts
baa384b6f1dcd4700c420194dd6cca27fd4d43b062e40ec640c9a3e9d80cb821  package-lock.json
```
