// Trunk post_build hook: moves the inline module script that Trunk writes into index.html into its own file, boot.js,
// so the Content-Security-Policy of the site can forbid inline scripts.
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const dir = process.env.TRUNK_STAGING_DIR
if (!dir) throw new Error('TRUNK_STAGING_DIR is not set: run this through trunk')
const file = join(dir, 'index.html')
const html = readFileSync(file, 'utf8')
const inline = /<script type="module"(?:\s+nonce="[^"]*")?>([\s\S]*?)<\/script>/
const found = html.match(inline)
if (!found) throw new Error('no inline module script in index.html')
writeFileSync(join(dir, 'boot.js'), found[1].trim() + '\n')
writeFileSync(file, html.replace(inline, '<script type="module" src="/boot.js"></script>'))
console.log('post-build: loader moved to boot.js')
