// Drives the real app against the real API, as each role, and checks what a person would see:
//   English at / whatever the browser says, Arabic with right-to-left behind /ar, every main flow (a month from
//   calculation to locked, payslips that explain themselves, employees, leave, end of service, reports, audit, imports,
//   the employee portal on a phone), what each role may not do, light and dark, no console errors, and an axe check.
//
//   node scripts/drive.mjs          (SITE=http://localhost:3016, the API behind its /api)
//
// It needs the demo month open (draft or calculated): the demo writes itself again when it no longer reaches today, or
// start the API on an empty database.
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { ARABIC, SITE, choose, click, closed, count, fill, go, iban, launch, settle, text, visit, wait, worked } from './browser.mjs'

const problems = []
const results = []
const started = Date.now()
const axeSource = readFileSync(new URL('../node_modules/axe-core/axe.min.js', import.meta.url), 'utf8')

async function step(name, fn) {
  const t = Date.now()
  try {
    await fn()
    results.push({ name, ok: true, ms: Date.now() - t })
    console.log(`  ok   ${name} (${Date.now() - t} ms)`)
  } catch (e) {
    results.push({ name, ok: false, ms: Date.now() - t, error: e.message })
    console.log(`  FAIL ${name}: ${e.message.split('\n')[0]}`)
  }
}

const check = (cond, message) => {
  if (!cond) throw new Error(message)
}

/** English pages show no Arabic, but the label of the language switch. */
async function englishOnly(page, where) {
  const body = (await text(page)).replaceAll('العربية', '')
  const found = body.match(new RegExp(`.{0,20}${ARABIC.source}+.{0,20}`))
  check(!found, `Arabic text on the English page ${where}: "${found?.[0]}"`)
  const html = await page.evaluate(() => [document.documentElement.lang, document.documentElement.dir].join(' '))
  check(html === 'en ltr', `${where}: <html> is "${html}", not "en ltr"`)
}

async function arabicPage(page, where) {
  const html = await page.evaluate(() => [document.documentElement.lang, document.documentElement.dir].join(' '))
  check(html === 'ar rtl', `${where}: <html> is "${html}", not "ar rtl"`)
  const body = await text(page)
  check(ARABIC.test(body), `${where}: no Arabic text`)
  check(!/\bAED\b/.test(body), `${where}: "AED" on an Arabic page`)
}

async function noOverflow(page, where) {
  const [scroll, width] = await page.evaluate(() => [document.documentElement.scrollWidth, window.innerWidth])
  check(scroll <= width + 1, `${where}: the page is ${scroll}px wide on a ${width}px screen`)
}

/** What is hard to read (below 12 px) or to hit with a thumb (below 44 px) on a phone. The room around a link counts. */
function tooSmall(page) {
  return page.evaluate(() => {
    const out = []
    const shown = (e) => e.getClientRects().length > 0 && getComputedStyle(e).visibility !== 'hidden' && !e.closest('.sr-only')
    for (const e of document.querySelectorAll('body *')) {
      const own = [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())
      if (own && shown(e) && parseFloat(getComputedStyle(e).fontSize) < 12) out.push(`text ${e.textContent.trim().slice(0, 30)}`)
    }
    for (const e of document.querySelectorAll('a[href], button, input, select, textarea, summary')) {
      if (!shown(e) || e.matches('a.sr-only, [type=checkbox], [type=radio]')) continue
      const around = getComputedStyle(e, '::after')
      const more = around.content !== 'none' && around.position === 'absolute' ? Math.max(0, -parseFloat(around.top) || 0) * 2 : 0
      const high = e.getBoundingClientRect().height + more
      if (high < 43.5) out.push(`${Math.round(high)} px ${(e.textContent || e.ariaLabel || e.type).trim().slice(0, 30)}`)
    }
    return out
  })
}

const axeResults = []
async function axe(page, where) {
  await page.evaluate(axeSource)
  const found = await page.evaluate(async () => {
    // eslint-disable-next-line no-undef
    const r = await axe.run(document, { runOnly: { type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21aa'] } })
    return r.violations.map((v) => ({ id: v.id, impact: v.impact, nodes: v.nodes.length, target: v.nodes[0]?.target?.join(' ') }))
  })
  const bad = found.filter((v) => v.impact === 'serious' || v.impact === 'critical')
  axeResults.push({ where, found })
  check(bad.length === 0, `axe on ${where}: ${bad.map((v) => `${v.id} (${v.impact}, ${v.nodes}x, ${v.target})`).join('; ')}`)
}

const browser = await launch(['--lang=ar-AE'])
console.log(`Ratib web, drive against ${SITE}`)
try {
  // ---------------------------------------------------------------------------------------------------- language
  console.log('Language')
  await step('/ opens in English for an Arabic browser with an old Arabic cookie', async () => {
    const page = await visit(browser, {
      path: '/',
      problems,
      languages: ['ar-AE', 'ar'],
      cookie: { name: 'lang', value: 'ar' },
    })
    await page.evaluate(() => localStorage.setItem('ratib.lang', 'ar'))
    await go(page, '/')
    check(new URL(page.url()).pathname === '/login', `landed on ${page.url()}`)
    await englishOnly(page, '/login')
    await page.setBypassCSP(true)
    await go(page, '/login')
    await axe(page, 'sign-in (English)')
    await page.profile.close()
  })
  await step('the switch leads to Arabic, right to left, and back', async () => {
    const page = await visit(browser, { path: '/login', problems })
    await click(page, 'lang-switch')
    await page.waitForFunction(() => document.documentElement.dir === 'rtl')
    check(new URL(page.url()).pathname === '/ar/login', `switch went to ${page.url()}`)
    await arabicPage(page, '/ar/login')
    await click(page, 'lang-switch')
    await page.waitForFunction(() => document.documentElement.dir === 'ltr')
    await englishOnly(page, '/login after switching back')
    await page.profile.close()
  })

  // ---------------------------------------------------------------------------------------------------- HR
  console.log('HR')
  const hr = await visit(browser, { who: 'hr', problems })
  let runPath = ''
  let employeeName = ''
  let person = { path: '', name: '', id: '' }
  await step('HR: the dashboard shows the month, people and cost', async () => {
    await hr.waitForSelector('[data-testid=stat-headcount]')
    await hr.waitForSelector('[data-testid=current-run]')
    await hr.waitForSelector('[data-testid=trend-chart] i')
    await englishOnly(hr, 'dashboard')
    runPath = await hr.$eval('[data-testid=open-run]', (a) => new URL(a.href).pathname)
    check(runPath.startsWith('/runs/'), `the current run link is ${runPath}`)
  })
  await step('HR: Ctrl+K finds a page', async () => {
    await hr.keyboard.down('Control')
    await hr.keyboard.press('KeyK')
    await hr.keyboard.up('Control')
    await hr.waitForSelector('[data-testid=palette] input', { visible: true })
    await hr.keyboard.type('employees')
    await hr.keyboard.press('Enter')
    await hr.waitForFunction(() => location.pathname === '/employees')
    await settle(hr)
  })
  await step('HR: employees are listed, searched and opened', async () => {
    const rows = await count(hr, 'employee-row')
    check(rows >= 100, `only ${rows} employees`)
    employeeName = await hr.$$eval('[data-testid=employee-name]', (n) => n[4].textContent.trim())
    await fill(hr, 'employee-search', employeeName.split(' ')[0])
    await hr.waitForFunction((n) => document.querySelectorAll('[data-testid=employee-row]').length < n, {}, rows)
    await englishOnly(hr, 'employees')
    await hr.$$eval('[data-testid=employee-row] a', (a) => a[0].click())
    await hr.waitForSelector('[data-testid=tab-contracts]')
    await settle(hr)
    await click(hr, 'tab-contracts')
    await hr.waitForSelector('[data-testid=contract-row]')
  })
  await step('HR: a one-off bonus goes into the month', async () => {
    await click(hr, 'tab-inputs')
    await click(hr, 'add-item')
    await fill(hr, 'item-label', 'Drive check bonus')
    await fill(hr, 'item-amount', '250.00')
    await click(hr, 'item-submit')
    const t = await worked(hr)
    check(/saved/i.test(t), `toast says "${t}"`)
    await hr.waitForFunction(() => document.body.innerText.includes('Drive check bonus'))
    person.path = new URL(hr.url()).pathname
    person.name = await hr.$eval('h1', (h) => h.textContent.trim())
  })
  /** Presses a button that asks first and says yes; afterwards the page has to say `said`. */
  const yes = async (page, button, said) => {
    await button()
    await page.waitForSelector('[data-testid=ask-about]')
    await click(page, 'ask-yes')
    await page.waitForFunction((s) => [...document.querySelectorAll('.toast')].some((t) => t.textContent.includes(s)), {}, said)
    await closed(page)
  }
  await step('HR: a wrong item, wrong hours and a wrong advance are removed again', async () => {
    const rows = await count(hr, 'input-row')
    const wrong = [
      ['add-item', { 'item-label': 'Entered by mistake', 'item-amount': '99.00' }, 'item-submit', 'Entered by mistake', 'Pay item removed'],
      ['add-time', { 'time-hours': '1.75' }, 'time-submit', '1.75 hours', 'Hours removed'],
      ['add-advance', { 'advance-amount': '1234.00', 'advance-instalment': '617.00' }, 'advance-submit', '1,234.00', 'Advance removed'],
    ]
    for (const [add, fields, save, shown, said] of wrong) {
      await click(hr, add)
      for (const [id, value] of Object.entries(fields)) await fill(hr, id, value)
      await click(hr, save)
      await hr.waitForFunction((n) => document.querySelectorAll('[data-testid=input-row]').length === n, {}, rows + 1)
      await yes(hr, () =>
        hr.$$eval('[data-testid=input-row]', (all, s) => all.find((r) => r.innerText.includes(s)).querySelector('[data-testid=remove-input]').click(), shown), said)
      await hr.waitForFunction((n) => document.querySelectorAll('[data-testid=input-row]').length === n, {}, rows)
      check(!(await text(hr)).includes(shown) || shown.includes('hours'), `"${shown}" is still there`)
    }
    check((await text(hr)).includes('Drive check bonus'), 'the bonus went too')
  })
  await step('HR: a last day is set and taken back', async () => {
    await click(hr, 'tab-exit')
    await fill(hr, 'exit-reason', 'Resigned')
    await click(hr, 'exit-submit')
    await hr.waitForSelector('[data-testid=exit-undo]')
    check(/Last day/.test(await hr.$eval('.head', (h) => h.innerText)), 'the head does not name the last day')
    await yes(hr, () => click(hr, 'exit-undo'), 'The last day is taken back')
    await hr.waitForFunction(() => !document.querySelector('[data-testid=exit-undo]'))
  })
  await step('HR: a new bank account, refused with wrong check digits', async () => {
    await click(hr, 'tab-overview')
    person.id = await hr.evaluate(() => document.body.innerText.match(/\b\d{14}\b/)?.[0] ?? '')
    check(person.id, 'no person id on the page')
    await click(hr, 'change-bank')
    await fill(hr, 'bank-name', 'Drive Check Bank')
    await fill(hr, 'bank-routing', '033120101')
    await fill(hr, 'bank-iban', 'AE00 0330 0000 0000 0000 123')
    hr.expectsErrors = true
    await click(hr, 'bank-account-submit')
    await hr.waitForSelector('[data-testid=form-error]')
    hr.expectsErrors = false
    await fill(hr, 'bank-iban', iban('033', '0000000000004321').replace(/(.{4})/g, '$1 '))
    await click(hr, 'bank-account-submit')
    await hr.waitForFunction(() => document.body.innerText.includes('Drive Check Bank') && !document.querySelector('[role=dialog]'))
    check((await text(hr)).includes('4321'), 'the new account is not shown')
  })
  await step('HR: enters leave for somebody else, counted in calendar days', async () => {
    await go(hr, '/leave?tab=requests')
    await click(hr, 'enter-leave')
    await fill(hr, 'leave-person-search', person.name)
    await click(hr, 'leave-person-option')
    const from = new Date(Date.now() + 4 * 3600_000 + 60 * 86_400_000)
    const day = (n) => new Date(from.getTime() + n * 86_400_000).toISOString().slice(0, 10)
    await fill(hr, 'leave-start', day(0))
    await fill(hr, 'leave-end', day(6))
    const annual = await hr.$eval('[data-testid=leave-days]', (p) => p.innerText)
    check(/^7 days/.test(annual) && /every calendar day/i.test(annual), `annual leave says "${annual}"`)
    await choose(hr, '[data-testid=leave-kind]', 'unpaid')
    await fill(hr, 'leave-reason', 'Asked by phone')
    await click(hr, 'enter-leave-submit')
    await hr.waitForFunction(
      (n) => [...document.querySelectorAll('[data-testid=request-row]')].some((r) => r.innerText.includes(n) && r.innerText.includes('7 days')),
      { timeout: 20_000 },
      person.name,
    )
  })
  await step('HR: a CSV of hours is checked as a whole', async () => {
    await go(hr, '/imports')
    const month = new Date(Date.now() + 4 * 3600_000).toISOString().slice(0, 7)
    const file = join(mkdtempSync(join(tmpdir(), 'ratib-drive-')), 'hours.csv')
    // The same file twice, as a person would do it: first with a number nobody has, then corrected.
    const send = async (row) => {
      writeFileSync(file, `employee_no,date,kind,hours,note\n${row}\n`)
      const before = await count(hr, 'import-row')
      const input = await hr.$('[data-testid=import-input]')
      await input.uploadFile(file)
      await hr.waitForSelector('[data-testid=import-file]')
      await click(hr, 'import-submit')
      await hr.waitForFunction((n) => document.querySelectorAll('[data-testid=import-row]').length > n, { timeout: 60_000 }, before)
      return hr.$eval('[data-testid=import-row]', (r) => r.dataset.status)
    }
    const refused = await send(`QEF9999,${month}-10,overtime,1.5,Drive check`)
    check(refused === 'rejected', `a file about nobody is ${refused}`)
    await hr.waitForSelector('[data-testid=import-problems]')
    const applied = await send(`QEF1010,${month}-10,overtime,1.5,Drive check`)
    check(applied === 'applied', `the corrected file is ${applied}`)
  })
  await step('HR: who is away, the requests and the holidays', async () => {
    await go(hr, '/leave')
    await hr.waitForSelector('[data-testid=leave-calendar]')
    await englishOnly(hr, 'leave calendar')
    await click(hr, 'tab-requests')
    await settle(hr)
    if ((await count(hr, 'leave-approve')) > 0) {
      await click(hr, 'leave-approve')
      const t = await worked(hr)
      check(/approved/i.test(t), `toast says "${t}"`)
    }
    await click(hr, 'tab-holidays')
    await hr.waitForSelector('[data-testid=holiday-row]')
  })
  await step('HR: calculates the month, explains the warnings, sends it for approval', async () => {
    await go(hr, runPath)
    await hr.waitForSelector('[data-testid=stepper]')
    await click(hr, 'act-calculate')
    await worked(hr, 90_000)
    await settle(hr)
    if ((await count(hr, 'select-all')) > 0) {
      await click(hr, 'select-all')
      await click(hr, 'explain-selected')
      await fill(hr, 'explain-reason', 'Checked with the department heads: expected this month.')
      await click(hr, 'explain-submit')
      await worked(hr)
      await settle(hr)
    }
    await englishOnly(hr, 'run')
    await click(hr, 'act-submit')
    await worked(hr)
    await hr.waitForFunction(() => document.querySelector('[data-testid=stepper]')?.innerText.length > 0)
    await settle(hr)
    check((await count(hr, 'act-approve')) === 0, 'HR sees an approve button')
  })
  await step('HR: a payslip explains its numbers, down to the rule', async () => {
    await hr.$$eval('[data-testid=payslip-row] a', (a) => a[0].click())
    await hr.waitForSelector('[data-testid=payslip-net]')
    await settle(hr)
    await englishOnly(hr, 'payslip')
    await click(hr, 'explainable')
    await hr.waitForSelector('[data-testid=explain]', { visible: true })
    await hr.waitForSelector('[data-testid=explain-value]')
    if ((await count(hr, 'explain-input')) > 0) {
      await click(hr, 'explain-input')
      await wait(200)
    }
    const hasRuleOrFormula = (await count(hr, 'explain-rule')) + (await count(hr, 'explain-formula'))
    check(hasRuleOrFormula > 0, 'the explanation has neither a formula nor a rule')
    await hr.setBypassCSP(true)
    await axe(hr, 'payslip with its explanation open')
    await click(hr, 'explain-close')
  })
  await step('HR: end of service for one person, explained', async () => {
    await go(hr, '/eos')
    await fill(hr, 'eos-search', employeeName.slice(0, 4))
    await click(hr, 'eos-option')
    await click(hr, 'eos-submit')
    await hr.waitForSelector('[data-testid=eos-total]', { timeout: 30_000 })
    await click(hr, 'explainable')
    await hr.waitForSelector('[data-testid=explain]', { visible: true })
    await click(hr, 'explain-close')
  })
  await step('HR: reports and their CSV files', async () => {
    await go(hr, '/reports')
    await hr.waitForSelector('[data-testid=register-row]')
    check((await count(hr, 'register-row')) >= 100, 'the register is short')
    const csv = hr.waitForResponse((r) => r.url().includes('/api/reports/register') && r.url().includes('format=csv'))
    await click(hr, 'register-csv')
    const answer = await csv
    check(answer.status() === 200, `the CSV answered ${answer.status()}`)
    check((answer.headers()['content-type'] ?? '').includes('text/csv'), 'the CSV is not text/csv')
    for (const [tab, row] of [['cost', 'cost-row'], ['provisions', 'provision-row'], ['journal', 'journal-line'], ['wps', 'compliance-row']]) {
      await click(hr, `tab-${tab}`)
      await hr.waitForSelector(`[data-testid=${row}]`, { timeout: 20_000 })
    }
    await englishOnly(hr, 'reports')
  })
  await step('HR: the audit log is intact and filters', async () => {
    await go(hr, '/audit')
    await hr.waitForSelector('[data-testid=audit-verify][data-intact=true]')
    await hr.waitForSelector('[data-testid=audit-row]')
    await click(hr, 'audit-filter-run')
    await hr.waitForFunction(() => {
      const rows = [...document.querySelectorAll('[data-testid=audit-row]')]
      return rows.length > 0 && rows.every((r) => r.dataset.action.startsWith('run.'))
    })
  })
  await step('HR: light and dark', async () => {
    await click(hr, 'theme-toggle')
    await hr.waitForFunction(() => document.documentElement.dataset.theme === 'dark')
    await go(hr, '/')
    check((await hr.evaluate(() => document.documentElement.dataset.theme)) === 'dark', 'dark did not stay after a reload')
    await wait(600)
    await axe(hr, 'dashboard (dark)')
    await click(hr, 'theme-toggle')
    await hr.waitForFunction(() => document.documentElement.dataset.theme === 'light')
    await wait(600) // colours change with a short transition; axe must see the end of it
    await axe(hr, 'dashboard (light)')
  })
  await hr.profile.close()

  // ---------------------------------------------------------------------------------------------------- auditor
  // Now, while the month waits for approval: on a locked month nobody has a button.
  console.log('Auditor')
  const aud = await visit(browser, { who: 'auditor', problems, path: runPath })
  await step('auditor: sees the run, but no button that changes it', async () => {
    await aud.waitForSelector('[data-testid=stepper]')
    const actions = await aud.$$eval('[data-testid^=act-]', (all) => all.map((a) => a.dataset.testid))
    check(actions.length === 0, `buttons: ${actions.join(', ')}`)
    await go(aud, '/employees')
    await aud.waitForSelector('[data-testid=employee-row]')
    check((await count(aud, 'new-employee')) === 0, 'the auditor can add an employee')
    for (const [path, shown] of [[person.path, 'tab-overview'], [`${person.path}?tab=inputs`, 'input-row'], [`${person.path}?tab=leave`, 'leave-balance'], ['/leave', 'leave-calendar']]) {
      await go(aud, path)
      await aud.waitForSelector(`[data-testid=${shown}]`)
      for (const id of ['change-bank', 'remove-input', 'enter-leave', 'tab-exit']) check((await count(aud, id)) === 0, `the auditor sees ${id} on ${path}`)
    }
    await go(aud, '/audit')
    await aud.waitForSelector('[data-testid=audit-verify][data-intact=true]')
  })
  await aud.profile.close()

  // ---------------------------------------------------------------------------------------------------- finance
  console.log('Finance')
  const fin = await visit(browser, { who: 'finance', problems, path: runPath })
  await step('finance: approves the month somebody else prepared', async () => {
    await fin.waitForSelector('[data-testid=act-approve]')
    check((await count(fin, 'approve-blocked')) === 0, 'approval is blocked')
    await click(fin, 'act-approve')
    await worked(fin)
    await fin.waitForSelector('[data-testid=act-wps]')
  })
  /** Lets the bank answer every open file; it rejects the salary of the person with this page. */
  const bankAnswers = async (rejects) => {
    for (let i = 0; i < 20 && (await count(fin, 'wps-answer')) > 0; i++) {
      const open = await count(fin, 'wps-answer')
      await click(fin, 'wps-answer')
      const option = rejects && (await fin.$(`[data-testid=bank-refuse] option[value="${rejects.split('/').pop()}"]`))
      if (option) await choose(fin, '[data-testid=bank-refuse]', rejects.split('/').pop())
      await click(fin, 'bank-simulate')
      await fin.waitForFunction(() => document.querySelector('[data-testid=bank-content]')?.value.length > 0)
      await click(fin, 'bank-import')
      await fin.waitForFunction((n) => document.querySelectorAll('[data-testid=wps-answer]').length < n, { timeout: 30_000 }, open)
      await settle(fin)
    }
  }
  await step('finance: makes the WPS salary files and imports the bank answers; one salary is rejected', async () => {
    await click(fin, 'act-wps')
    await worked(fin)
    await fin.waitForSelector('[data-testid=wps-file]')
    await bankAnswers(person.path)
    await fin.waitForSelector('[data-testid=act-pay]')
  })
  await step('the rejected salary: HR corrects the account in the run, finance pays it again', async () => {
    await click(fin, 'act-pay')
    await fin.waitForSelector('[data-testid=act-repay]')
    const fix = await visit(browser, { who: 'hr', problems, path: runPath })
    await click(fix, 'run-bank')
    await fill(fix, 'bank-person-search', person.name)
    await click(fix, 'bank-person-option')
    await fill(fix, 'bank-name', 'Drive Check Bank')
    await fill(fix, 'bank-routing', '033120101')
    await fill(fix, 'bank-iban', iban('033', '0000000000008765'))
    await click(fix, 'bank-account-submit')
    const t = await worked(fix)
    check(/account saved/i.test(t), `toast says "${t}"`)
    await fix.profile.close()
    await click(fin, 'act-repay')
    await fin.waitForFunction(() => /1 salary/.test(document.querySelector('[data-testid=wps-files]').innerText))
    await fin.waitForSelector('[data-testid=wps-answer]')
    await bankAnswers()
    check((await count(fin, 'act-repay')) === 0, 'there is still a salary to pay again')
  })
  await step('finance: locks the paid month', async () => {
    await fin.waitForSelector('[data-testid=act-lock]')
    await click(fin, 'act-lock')
    check((await count(fin, 'lock-note')) === 0, 'a note about unpaid salaries is asked for')
    await click(fin, 'lock-confirm')
    await worked(fin)
    await settle(fin)
    check((await count(fin, 'act-lock')) === 0, 'still lockable')
    await englishOnly(fin, 'locked run')
  })
  await fin.profile.close()

  // ---------------------------------------------------------------------------------------------------- employee
  console.log('Employee, on a phone')
  const emp = await visit(browser, { who: 'employee', problems, width: 390, height: 844 })
  await step('employee: the portal opens with the last payslip and the leave left', async () => {
    await emp.waitForFunction(() => location.pathname === '/me')
    await emp.waitForSelector('[data-testid=portal-last-payslip]')
    await emp.waitForSelector('[data-testid=portal-balance]')
    await noOverflow(emp, 'portal')
    await englishOnly(emp, 'portal')
    await emp.setBypassCSP(true)
    await go(emp, '/me')
    await axe(emp, 'portal (phone)')
  })
  await step('employee: asks for a day of leave and withdraws it', async () => {
    await go(emp, '/me?tab=leave')
    const next = new Date(Date.now() + 4 * 3600_000 + 40 * 86_400_000)
    while ([0, 5, 6].includes(next.getUTCDay())) next.setUTCDate(next.getUTCDate() + 1)
    const day = next.toISOString().slice(0, 10)
    await fill(emp, 'leave-start', day)
    await fill(emp, 'leave-end', day)
    await click(emp, 'leave-submit')
    const t = await worked(emp)
    check(/asked/i.test(t), `toast says "${t}"`)
    await emp.waitForSelector('[data-testid=leave-cancel]')
    await click(emp, 'leave-cancel')
    const t2 = await worked(emp, 30_000, t)
    check(/withdrawn/i.test(t2), `toast says "${t2}"`)
  })
  await step('employee: makes a salary certificate', async () => {
    await go(emp, '/me?tab=letters')
    const pdf = emp.waitForResponse((r) => /\/api\/documents\/[^/]+$/.test(new URL(r.url()).pathname), { timeout: 90_000 })
    await click(emp, 'letter-salary_certificate')
    const answer = await pdf
    check(answer.status() === 200, `the PDF answered ${answer.status()}`)
    check((answer.headers()['content-type'] ?? '').includes('pdf'), 'the letter is not a PDF')
    await worked(emp)
  })
  await step('employee: what if I left today', async () => {
    await go(emp, '/me?tab=gratuity')
    await emp.waitForSelector('[data-testid=eos-total]', { timeout: 30_000 })
    await noOverflow(emp, 'what-if gratuity')
  })
  await step('employee: a payslip explains itself on a phone', async () => {
    await go(emp, '/me?tab=payslips')
    await click(emp, 'my-payslip')
    await emp.waitForSelector('[data-testid=payslip-net]')
    await settle(emp)
    await noOverflow(emp, 'payslip')
    await click(emp, 'explainable')
    await emp.waitForSelector('[data-testid=explain]', { visible: true })
  })
  await step('employee: the back button closes the explanation and stays on the payslip', async () => {
    const at = emp.url()
    await emp.goBack()
    await emp.waitForSelector('[data-testid=explain]', { hidden: true })
    check(emp.url() === at, `went to ${emp.url()}`)
    await emp.waitForSelector('[data-testid=payslip-net]')
  })
  await step('employee: the bar at the bottom leads through the portal, the menu closes behind a choice', async () => {
    for (const tab of ['leave', 'payslips']) {
      await click(emp, `nav-me-${tab}`)
      await emp.waitForSelector(`[data-testid=nav-me-${tab}][aria-current=page]`)
    }
    await emp.waitForSelector('[data-testid=my-payslip] [data-testid=ribbon]')
    const bars = await count(emp, 'ribbon')
    check(bars === (await count(emp, 'my-payslip')), `${bars} bars for ${await count(emp, 'my-payslip')} payslips`)
    await click(emp, 'nav-more')
    await emp.waitForSelector('[data-testid=menu-drawer]')
    await emp.$eval('[data-testid=menu-drawer] [data-testid=nav-me-gratuity]', (a) => a.click())
    await emp.waitForSelector('[data-testid=menu-drawer]', { hidden: true })
    await emp.goBack()
    await emp.waitForFunction(() => location.search === '?tab=payslips')
  })
  await step('employee: on a phone no text is below 12 px and nothing to press below 44 px', async () => {
    for (const tab of ['home', 'payslips', 'leave', 'letters', 'gratuity', 'team']) {
      await go(emp, `/me?tab=${tab}`)
      const bad = await tooSmall(emp)
      check(bad.length === 0, `${tab}: ${bad.slice(0, 4).join('; ')}`)
    }
  })
  await step('employee: staff pages are not for this role', async () => {
    for (const path of ['/runs', '/employees', '/reports', '/audit']) {
      await go(emp, path)
      await emp.waitForSelector('[data-testid=not-allowed]')
    }
  })
  await emp.profile.close()

  // ---------------------------------------------------------------------------------------------------- Arabic
  console.log('Arabic')
  const ar = await visit(browser, { who: 'hr', problems, path: '/ar' })
  await step('Arabic: the dashboard, right to left', async () => {
    check(new URL(ar.url()).pathname.startsWith('/ar'), `left Arabic: ${ar.url()}`)
    await ar.waitForSelector('[data-testid=stat-headcount]')
    await arabicPage(ar, '/ar dashboard')
    await ar.setBypassCSP(true)
    await go(ar, '/ar')
    await axe(ar, 'dashboard (Arabic)')
  })
  await step('Arabic: a run, a payslip and its explanation', async () => {
    await go(ar, `/ar${runPath}`)
    await ar.waitForSelector('[data-testid=stepper]')
    await arabicPage(ar, '/ar run')
    await ar.$$eval('[data-testid=payslip-row] a', (a) => a[0].click())
    await ar.waitForSelector('[data-testid=payslip-net]')
    await settle(ar)
    await arabicPage(ar, '/ar payslip')
    await click(ar, 'explainable')
    await ar.waitForSelector('[data-testid=explain]', { visible: true })
  })
  await step('Arabic: no English words in the journal, the audit log and the rules', async () => {
    const words = (selector) => ar.$$eval(selector, (all) => all.map((e) => e.textContent).find((t) => /[A-Za-z]{3,}/.test(t)))
    await go(ar, '/ar/reports?tab=journal')
    await ar.waitForSelector('[data-testid=journal-line]')
    check(!(await words('[data-testid=journal-line]')), `the journal says "${await words('[data-testid=journal-line]')}"`)
    await go(ar, '/ar/audit')
    await ar.waitForSelector('[data-testid=audit-row]')
    check(!(await words('[data-testid=audit-actor]')), `the audit log names "${await words('[data-testid=audit-actor]')}"`)
    await ar.goto(`${SITE}/ar/about`, { waitUntil: 'networkidle2' })
    await ar.waitForSelector('[data-testid=rule-set]')
    check(!(await words('[data-testid=rule-value]')), `a rule is "${await words('[data-testid=rule-value]')}"`)
  })
  await ar.profile.close()
  const arPhone = await visit(browser, { who: 'employee', problems, path: '/ar/me', width: 390, height: 844 })
  await step('Arabic: the portal on a phone', async () => {
    await arPhone.waitForSelector('[data-testid=portal-balance]')
    await arabicPage(arPhone, '/ar/me')
    await noOverflow(arPhone, '/ar/me')
  })
  await arPhone.profile.close()
} finally {
  await browser.close()
}

console.log('Console and server errors')
await step('no console errors and no server errors', async () => {
  check(problems.length === 0, `${problems.length}: ${[...new Set(problems)].slice(0, 8).join(' | ')}`)
})

const failed = results.filter((r) => !r.ok)
const axeMinor = axeResults.flatMap((a) => a.found.filter((v) => v.impact !== 'serious' && v.impact !== 'critical').map((v) => `${a.where}: ${v.id} (${v.impact})`))
if (axeMinor.length) console.log(`axe, minor or moderate: ${axeMinor.join('; ')}`)
console.log(`\n${results.length - failed.length} of ${results.length} checks passed in ${Math.round((Date.now() - started) / 1000)} s`)
process.exit(failed.length ? 1 : 0)
