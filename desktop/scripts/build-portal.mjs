import { mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs'
import { dirname, join, relative } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = join(dirname(fileURLToPath(import.meta.url)), '..')
const buildDir = join(root, '.portal-build')
const assetsDir = join(root, 'lumin-server', 'assets')

function walk(dir) {
  const result = []
  for (const name of readdirSync(dir)) {
    const full = join(dir, name)
    if (statSync(full).isDirectory()) result.push(...walk(full))
    else result.push(full)
  }
  return result
}

const files = walk(buildDir)
const htmlFile = files.find((file) => file.endsWith('.html'))
const jsFiles = files.filter((file) => file.endsWith('.js'))
const cssFiles = files.filter((file) => file.endsWith('.css'))
const extras = files.filter(
  (file) => !file.endsWith('.html') && !file.endsWith('.js') && !file.endsWith('.css')
)

const list = files.map((file) => relative(buildDir, file).replace(/\\/g, '/'))
if (!htmlFile || jsFiles.length !== 1 || cssFiles.length !== 1) {
  console.error('[portal] 产物不是「单 HTML + 单 JS + 单 CSS」，Rust 端无法托管：', list)
  process.exit(1)
}
if (extras.length > 0) {
  console.error('[portal] 存在额外静态资源，Rust 端没有对应路由：', extras.map((f) => relative(buildDir, f)))
  process.exit(1)
}

let html = readFileSync(htmlFile, 'utf8')
// Vite 输出的资源名已固定，这里兜底把所有引用统一到 Rust 端仅有的两个路由。
html = html
  .replace(/<link[^>]*rel="modulepreload"[^>]*>/g, '')
  .replace(/src="[^"]*\.js"/g, 'src="/app.js"')
  .replace(/href="[^"]*\.css"/g, 'href="/app.css"')

const css = readFileSync(cssFiles[0], 'utf8')
const externalUrls = [...css.matchAll(/url\((?!\s*['"]?data:)[^)]*\)/g)].map((m) => m[0])
if (externalUrls.length > 0) {
  console.warn('[portal] CSS 含非内联资源引用，可能 404：', externalUrls.slice(0, 5))
}

mkdirSync(assetsDir, { recursive: true })
writeFileSync(join(assetsDir, 'index.html'), html, 'utf8')
writeFileSync(join(assetsDir, 'app.js'), readFileSync(jsFiles[0]))
writeFileSync(join(assetsDir, 'app.css'), readFileSync(cssFiles[0]))

console.log(
  `[portal] 已写入 lumin-server/assets: index.html (${html.length} B), ` +
    `app.js (${statSync(jsFiles[0]).size} B), app.css (${statSync(cssFiles[0]).size} B)`
)
console.log('[portal] Rust 端 include_str! 无需改动，重新 cargo build 即可生效。')
