import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// 桌面控制台入口：产物 dist/ 由 Tauri 的 frontendDist 加载。
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: '127.0.0.1'
  },
  build: {
    target: 'es2021',
    outDir: 'dist',
    // Semi UI 全量引入约 440 kB，属预期体积。
    chunkSizeWarningLimit: 800,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (!id.includes('node_modules')) return undefined
          if (id.includes('@douyinfe/semi-')) return 'semi'
          if (id.includes('/react/') || id.includes('/react-dom/') || id.includes('/scheduler/')) {
            return 'react'
          }
          if (id.includes('@tauri-apps')) return 'tauri'
          return 'vendor'
        }
      }
    }
  }
})
