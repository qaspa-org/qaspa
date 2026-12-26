# Technical appendix: design token demo

One isolated experiment is preserved here. The colors are placeholders. Style Dictionary 5.8.1, TypeScript 7.1.2 and @types/node 26.6.12 were installed; exact versions were obtained from npm. The check was run on Node 26.15.1. The data below is preserved from the executed spike. Carrying the text over is not by itself an independent reproduction.

## Inputs and implementation

The DTCG Format and Color 2025.10 syntax with object sRGB is used. Three files are merged manually via `Object.assign` at the top level. The groups deliberately do not overlap. Style Dictionary then resolves aliases. This is not an implementation of the DTCG Resolver and not a full DTCG conformance check. The formatter accepts only opaque sRGB and px dimensions. A number for RN means layout units, not physical pixels. Separate CSS and TS are generated for each combination. A consumer picks one theme.

Below are the full minimal inputs and scripts of the experiment, without the lockfile and dependencies. Block names are relative paths for restoring the files.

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
console.log('4 combinations: CSS/RN, aliases, values and keys verified');
```

## Reproduction and observation

Save the blocks above under the stated names in a new directory. The archive has no lockfile. On a repeat, transitive dependencies are resolved anew, so their versions may differ from the verified ones.

```sh
mkdir -p .tmp
export TMPDIR="$PWD/.tmp" npm_config_cache="$PWD/.tmp/npm-cache"
npm install --ignore-scripts --no-audit --no-fund
node build.mts
node test.mts
./node_modules/.bin/tsc --noEmit
```

The original experiment also ran `npm ci --ignore-scripts` with the existing lockfile, the build, the tests and `tsc --noEmit`, all with code 0. The build created eight files. The test checked aliases, keys and CSS/TS values for the four combinations: accent ocean `#0066cc`, forest `#009933`, background light `#ffffff`, dark `#000000`, size 16 and radius 8. Test output: `4 combinations: CSS/RN, aliases, values and keys verified`. A numeric check of the contrast of regular text against the background gave 21:1 in all combinations with a threshold of 4.5:1. No claim is made about the contrast of accent as text.

## Readiness for Tamagui integration

In this first experiment, integration was not yet checked. Tamagui was not installed, no Tamagui theme and token configuration was created, the application was not run. The TS dictionary with flat keys and numeric sizes is a demonstration output, not a proven compatible Tamagui contract. Before an integration decision, the current APIs, name and unit conversion, typing, theme switching and behavior on real web/RN renders need to be checked separately. The colors and versions here are not product decisions. A [separate check with a styled Tamagui button](tamagui-theme.md) was then performed.

## SHA-256 of the source files

The hashes record the bytes of the original demo, including the lockfile, which is not included in this archive. Restoring from Markdown may change trailing newlines and does not guarantee a hash match.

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
