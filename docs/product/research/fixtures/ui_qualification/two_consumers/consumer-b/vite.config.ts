import { defineConfig } from 'vite';
export default defineConfig({
  define: { __DEV__: 'false', 'process.env.NODE_ENV': JSON.stringify('production') },
  resolve: { alias: { 'react-native': 'react-native-web' }, extensions: ['.web.js', '.web.jsx', '.web.ts', '.web.tsx', '.mjs', '.js', '.mts', '.ts', '.jsx', '.tsx', '.json'] },
  optimizeDeps: { esbuildOptions: { resolveExtensions: ['.web.js', '.web.jsx', '.web.ts', '.web.tsx', '.mjs', '.js', '.mts', '.ts', '.jsx', '.tsx', '.json'], loader: { '.js': 'jsx' } } },
});
