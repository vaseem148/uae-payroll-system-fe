// Serves the release build (dist/) the way Vercel does: files, every other address to index.html, and /api/* passed
// on to the API (API, default http://127.0.0.1:4016). Used by drive.mjs and screenshots.mjs; `trunk serve` does the
// same during development.
//
//   node scripts/serve.mjs            (PORT=3016, DIST=dist, API=http://127.0.0.1:4016)
import { createReadStream, existsSync, statSync } from 'node:fs'
import { createServer, request } from 'node:http'
import { extname, join, normalize, resolve } from 'node:path'

const root = resolve(process.env.DIST ?? 'dist')
const port = Number(process.env.PORT ?? 3016)
const api = new URL(process.env.API ?? 'http://127.0.0.1:4016')

const types = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.wasm': 'application/wasm',
  '.json': 'application/json',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.ico': 'image/x-icon',
  '.woff2': 'font/woff2',
  '.woff': 'font/woff',
  '.txt': 'text/plain; charset=utf-8',
  '.webmanifest': 'application/manifest+json',
}

// The headers vercel.json sets, so the checks see the same page.
const security = {
  'content-security-policy':
    "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'; object-src 'none'",
  'x-content-type-options': 'nosniff',
  'referrer-policy': 'strict-origin-when-cross-origin',
  'permissions-policy': 'camera=(), microphone=(), geolocation=()',
}

function proxy(req, res) {
  const headers = { ...req.headers, host: api.host, 'x-forwarded-host': req.headers.host ?? '' }
  const upstream = request(
    { hostname: api.hostname, port: api.port, path: req.url, method: req.method, headers },
    (answer) => {
      res.writeHead(answer.statusCode ?? 502, answer.headers)
      answer.pipe(res)
    },
  )
  upstream.on('error', () => {
    if (!res.headersSent) res.writeHead(502, { 'content-type': 'application/problem+json' })
    res.end(JSON.stringify({ status: 502, code: 'offline', title: 'The API is not running' }))
  })
  req.pipe(upstream)
}

function file(req, res) {
  let path
  try {
    path = decodeURIComponent(new URL(req.url, 'http://x').pathname)
  } catch {
    // A broken address (`/%zz`) is refused; it must not stop the server.
    res.writeHead(400).end()
    return
  }
  let target = normalize(join(root, path))
  if (!target.startsWith(root)) {
    res.writeHead(400).end()
    return
  }
  if (!existsSync(target) || statSync(target).isDirectory()) target = join(root, 'index.html')
  const type = types[extname(target)] ?? 'application/octet-stream'
  // Trunk writes stable file names (filehash = false), so nothing may be kept without asking again.
  res.writeHead(200, { 'content-type': type, 'cache-control': 'no-cache', ...security })
  createReadStream(target).pipe(res)
}

const server = createServer((req, res) => {
  if (req.url.startsWith('/api/') || req.url === '/api') proxy(req, res)
  else file(req, res)
})

server.listen(port, '127.0.0.1', () => console.log(`ratib-web: http://localhost:${port} (dist ${root}, API ${api.origin})`))
for (const signal of ['SIGINT', 'SIGTERM']) process.on(signal, () => server.close(() => process.exit(0)))
