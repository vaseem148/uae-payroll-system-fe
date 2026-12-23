// Takes the pictures in docs/screenshots: the main screens at 1440 px (desktop) and 390 px (a phone), in English, two
// in dark and the Arabic ones right to left. Run it on a fresh demo: it calculates the open month when that is still a
// draft, and leaves it at its review step.
//
//   node scripts/screenshots.mjs          (SITE=http://localhost:3016)
import { mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { click, go, launch, settle, visit, wait } from './browser.mjs'

const out = new URL('../docs/screenshots/', import.meta.url)
mkdirSync(out, { recursive: true })
const problems = []

async function shot(page, name) {
  await settle(page)
  await wait(700)
  const width = page.viewport().width
  const path = new URL(`${name}-${width}.png`, out)
  await page.screenshot({ path: fileURLToPath(path) })
  console.log(`  ${name}-${width}.png`)
}

const browser = await launch()
try {
  // Sign-in, as everybody first sees it.
  for (const width of [1440, 390]) {
    const page = await visit(browser, { path: '/login', width, height: width > 600 ? 900 : 844, problems })
    await shot(page, 'sign-in')
    await page.profile.close()
  }

  // HR at a desktop.
  const hr = await visit(browser, { who: 'hr', problems })
  const runPath = await hr.$eval('[data-testid=open-run]', (a) => new URL(a.href).pathname)
  await go(hr, runPath)
  if (!(await hr.$('[data-testid=payslip-row]'))) {
    await click(hr, 'act-calculate')
    await hr.waitForSelector('[data-testid=payslip-row]', { timeout: 60_000 })
  }
  await go(hr, '/')
  await shot(hr, 'dashboard')
  await go(hr, runPath)
  await shot(hr, 'run')
  // The advance that was held to the legal cap: its payslip has every part, and an explanation worth reading.
  const slipPath = await hr.$$eval('[data-testid=payslip-row]', (rows) => {
    const row = rows.find((r) => /Paolo Reyes/.test(r.textContent)) ?? rows[0]
    return new URL(row.querySelector('a').href).pathname
  })
  await go(hr, slipPath)
  await hr.waitForSelector('[data-testid=payslip-net]')
  await shot(hr, 'payslip')
  await hr.evaluate(() => {
    const lines = [...document.querySelectorAll('[data-testid=line]')]
    const line = lines.find((l) => /advance/i.test(l.textContent)) ?? lines.at(-1)
    line.querySelector('[data-testid=explainable]').click()
  })
  await hr.waitForSelector('[data-testid=explain]', { visible: true })
  await shot(hr, 'payslip-explained')
  await go(hr, '/employees')
  await shot(hr, 'employees')
  // A UAE national when there is one on the first page: their overview shows the pension scheme too.
  await hr.$$eval('[data-testid=employee-row]', (rows) => {
    const row = rows.find((r) => /UAE national/.test(r.textContent)) ?? rows[0]
    row.querySelector('a').click()
  })
  await hr.waitForSelector('[data-testid=tab-contracts]')
  await shot(hr, 'employee')
  // Last month: the demo's busiest month of leave (this one has a single person away).
  await go(hr, '/leave')
  await click(hr, 'month-before')
  await settle(hr)
  await shot(hr, 'leave')
  await go(hr, '/eos')
  await hr.$eval('[data-testid=eos-search]', (e) => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(e, 'an')
    e.dispatchEvent(new Event('input', { bubbles: true }))
  })
  await click(hr, 'eos-option', 2)
  await click(hr, 'eos-submit')
  await hr.waitForSelector('[data-testid=eos-total]', { timeout: 30_000 })
  await shot(hr, 'end-of-service')
  await go(hr, '/reports?tab=cost')
  await shot(hr, 'reports')
  await go(hr, '/audit')
  await shot(hr, 'audit')
  await click(hr, 'theme-toggle')
  await go(hr, '/')
  await shot(hr, 'dashboard-dark')
  await go(hr, slipPath)
  await shot(hr, 'payslip-dark')
  await click(hr, 'theme-toggle')
  await go(hr, '/ar')
  await shot(hr, 'dashboard-arabic')
  await go(hr, `/ar${runPath}`)
  await shot(hr, 'run-arabic')
  await hr.profile.close()

  // HR on a phone.
  const hrPhone = await visit(browser, { who: 'hr', problems, width: 390, height: 844 })
  await shot(hrPhone, 'dashboard')
  await go(hrPhone, runPath)
  await shot(hrPhone, 'run')
  await hrPhone.profile.close()

  // The employee portal, made for a phone.
  const emp = await visit(browser, { who: 'employee', problems, width: 390, height: 844 })
  await shot(emp, 'portal')
  await go(emp, '/me?tab=leave')
  await shot(emp, 'portal-leave')
  await go(emp, '/me?tab=payslips')
  await click(emp, 'my-payslip')
  await emp.waitForSelector('[data-testid=payslip-net]')
  await shot(emp, 'portal-payslip')
  await click(emp, 'explainable', 2)
  await emp.waitForSelector('[data-testid=explain]', { visible: true })
  await shot(emp, 'portal-payslip-explained')
  await go(emp, '/ar/me')
  await shot(emp, 'portal-arabic')
  await emp.profile.close()

  const empDesk = await visit(browser, { who: 'employee', problems })
  await shot(empDesk, 'portal')
  await empDesk.profile.close()
} finally {
  await browser.close()
}
if (problems.length) {
  console.log(`Problems seen while taking the pictures:\n  ${[...new Set(problems)].join('\n  ')}`)
  process.exit(1)
}
