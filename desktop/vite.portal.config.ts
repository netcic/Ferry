import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// Web 门户入口：Rust 端用 include_str! 内嵌 assets/index.html、app.css、app.js，
// 并只暴露 /app.css、/app.js 两个静态路由，因此必须构建成单 JS + 单 CSS + 单 HTML。
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1421,
    strictPort: true,
    host: '127.0.0.1'
  },
  build: {
    target: 'es2021',
    outDir: '.portal-build',
    emptyOutDir: true,
    cssCodeSplit: false,
    // 所有图片 / 字体内联为 data URI，避免产生 Rust 端没有路由的额外文件。
    assetsInlineLimit: 100 * 1024 * 1024,
    rollupOptions: {
      input: 'portal.html',
      output: {
        inlineDynamicImports: true,
        entryFileNames: 'app.js',
        chunkFileNames: 'app.js',
        assetFileNames: (asset) =>
          asset.name?.endsWith('.css') ? 'app.css' : '[name][extname]'
      }
    }
  }
})
