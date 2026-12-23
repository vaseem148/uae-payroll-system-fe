// What drive.mjs and screenshots.mjs share: a Chrome that is already on the computer, and people in it.
import { existsSync } from 'node:fs'
import puppeteer from 'puppeteer-core'

export const SITE = (process.env.SITE ?? 'http://localhost:3016').replace(/\/$/, '')

const chrome = [
  process.env.CHROME,
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
].find((path) => path && existsSync(path))

export const launch = (extra = []) => {
  if (!chrome) throw new Error('No Chrome found: set CHROME to its path')
  return puppeteer.launch({
    executablePath: chrome,
    args: ['--ignore-gpu-blocklist', '--font-render-hinting=none', ...(process.env.CI ? ['--no-sandbox'] : []), ...extra],
  })
}

export const wait = (ms) => new Promise((r) => setTimeout(r, ms))

/** Arabic letters, to check that English pages have none (but the language switch) and Arabic pages have them. */
export const ARABIC = /[\u0600-\u06FF\u0750-\u077F\u08A0-\u08FF\uFB50-\uFDFF\uFE70-\uFEFF]/

/**
 * A person at a device: a browser profile of their own, at a width, in a theme, optionally signed in with the demo
 * button of a role (hr, finance, employee, auditor). `languages` sets what the browser says it prefers.
 */
export async function visit(
  browser,
  { who, path = '/', theme = 'light', width = 1440, height = 900, problems, languages, cookie } = {},
) {
  const profile = await browser.createBrowserContext()
  const page = await profile.newPage()
  page.profile = profile
  const phone = width < 600
  await page.setViewport({ width, height, isMobile: phone, hasTouch: phone, deviceScaleFactor: phone ? 2 : 1 })
  // The starting theme, kept only until the person toggles it (a reload must not undo the toggle).
  await page.evaluateOnNewDocument((t) => {
    if (!localStorage.getItem('ratib.theme')) localStorage.setItem('ratib.theme', t)
  }, theme)
  if (languages) {
    await page.setExtraHTTPHeaders({ 'Accept-Language': languages.join(',') })
    await page.evaluateOnNewDocument((l) => {
      Object.defineProperty(navigator, 'language', { get: () => l[0] })
      Object.defineProperty(navigator, 'languages', { get: () => l })
    }, languages)
  }
  if (cookie) await page.setCookie({ url: SITE, ...cookie })
  watch(page, problems)
  const start = who ? `${path.startsWith('/ar') ? '/ar' : ''}/login` : path
  await page.goto(SITE + start, { waitUntil: 'networkidle2' })
  if (who) {
    await page.locator(`[data-testid=demo-${who}]`).click()
    await page.waitForSelector('main#main', { timeout: 30_000 })
    await settle(page)
    if (path !== '/' && path !== '/ar') await go(page, path)
  }
  return page
}

/** Console errors, uncaught errors and server errors of a page go into `problems`. */
export function watch(page, problems) {
  if (!problems) return
  page.on('pageerror', (e) => problems.push(`${page.url()}: ${e.message}`))
  page.on('console', (m) => {
    if (m.type() === 'error' && !page.expectsErrors) problems.push(`${page.url()}: console: ${m.text()}`)
  })
  page.on('response', (r) => {
    if (r.status() >= 500) problems.push(`${r.status()} ${r.request().method()} ${r.url()}`)
  })
}

/** What was closed a moment ago takes its entry out of the history; nobody is quick enough to get in between, a script is. */
export async function closed(page) {
  await page
    .waitForFunction(() => !String(history.state).startsWith('over:') || document.querySelector('[aria-modal=true]'), { timeout: 2_000 })
    .catch(() => {})
}

/** Goes to an address inside the app and waits until nothing is loading. */
export async function go(page, path) {
  await closed(page)
  await page.goto(SITE + path, { waitUntil: 'networkidle2' })
  await page.waitForSelector('main#main, [data-testid=login]', { timeout: 30_000 })
  await settle(page)
}

/** Waits until no skeleton is left and the network is quiet. */
export async function settle(page, timeout = 20_000) {
  await page.waitForNetworkIdle({ idleTime: 300, timeout }).catch(() => {})
  await page.waitForFunction(() => !document.querySelector('.skeleton'), { timeout }).catch(() => {})
}

/** Clicks the element of a test id (the n-th when there are several). */
export async function click(page, testid, n = 0) {
  await page.waitForSelector(`[data-testid="${testid}"]`, { visible: true, timeout: 20_000 })
  await page.$$eval(`[data-testid="${testid}"]`, (all, i) => all[i].click(), n)
}

/** A UAE account number whose check digits match: AE, two check digits, the bank's three digits and sixteen more. */
export function iban(bank, account) {
  const rest = `${bank}${account}`
  const digits = `${rest}101400` // AE00 at the end, as numbers
  const check = 98n - (BigInt(digits) % 97n)
  return `AE${String(check).padStart(2, '0')}${rest}`
}

/** Types into the field of a test id, replacing what is there. */
export async function fill(page, testid, value) {
  const sel = `[data-testid="${testid}"]`
  await page.waitForSelector(sel, { visible: true })
  await page.$eval(
    sel,
    (e, v) => {
      const proto = e instanceof HTMLTextAreaElement ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype
      Object.getOwnPropertyDescriptor(proto, 'value').set.call(e, v)
      e.dispatchEvent(new Event('input', { bubbles: true }))
      e.dispatchEvent(new Event('change', { bubbles: true }))
    },
    value,
  )
}

/** Picks an option of a select by its value. */
export async function choose(page, selector, value) {
  await page.$eval(
    selector,
    (e, v) => {
      e.value = v
      e.dispatchEvent(new Event('change', { bubbles: true }))
    },
    value,
  )
}

/** The text of the last toast, once one shows. */
export async function toast(page, timeout = 30_000, except = null) {
  // The newest toast; with `except`, the newest one that says something else (an older toast may still be showing).
  await page.waitForFunction(
    (not) => [...document.querySelectorAll('.toast')].some((t) => t.getClientRects().length > 0 && t.textContent.trim() !== not),
    { timeout },
    except,
  )
  return page.$$eval('.toast', (all, not) => all.filter((t) => t.textContent.trim() !== not).at(-1).textContent.trim(), except)
}

/** The text of the toast that says it worked; a toast that says why not fails the check with its words. */
export async function worked(page, timeout = 30_000, except = null) {
  const said = await toast(page, timeout, except)
  const refused = await page.$$eval('.toast-error', (all) => all.at(-1)?.textContent.trim())
  if (refused) throw new Error(`refused: "${refused}"`)
  return said
}

/** How many elements have this test id. */
export const count = (page, testid) => page.$$eval(`[data-testid="${testid}"]`, (all) => all.length)

/** The visible text of the page. */
export const text = (page) => page.evaluate(() => document.body.innerText)
