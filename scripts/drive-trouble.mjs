// Drives the real app while things go wrong on purpose: a wrong password, no network, answers that take seconds or are
// lost, two tabs, the back button, a reload on every page, a page that is left while it saves. Nothing here changes the
// month, so it runs before or after drive.mjs.
//
//   node scripts/drive-trouble.mjs            (SITE=http://localhost:3016, ONLY="two tabs" for the steps with that text)
import { SITE, click, count, fill, go, launch, settle, text, toast, visit, wait } from './browser.mjs'

const results = []
const started = Date.now()
const only = process.env.ONLY?.toLowerCase()

const check = (cond, message) => {
  if (!cond) throw new Error(message)
}

const browser = await launch()
/** People of the current step: closed when it ends, and a crash of the app in any of them fails the step. */
let people = []
const person = async (options = {}) => {
  const crashes = []
  const page = await visit(browser, { ...options, path: '/' })
  page.on('pageerror', (e) => crashes.push(e.message.split('\n')[0]))
  page.on('console', (m) => {
    if (m.type() === 'error' && /panicked/.test(m.text())) crashes.push(m.text().split('\n').slice(0, 2).join(' '))
  })
  page.crashes = crashes
  people.push(page)
  if (options.path && options.path !== '/') await go(page, options.path)
  return page
}

async function step(name, fn) {
  if (only && !name.toLowerCase().includes(only)) return
  const t = Date.now()
  let error
  try {
    await fn()
    const crashes = people.flatMap((p) => p.crashes)
    if (crashes.length) error = `the app crashed: ${crashes[0]}`
  } catch (e) {
    const crashes = people.flatMap((p) => p.crashes)
    error = `${e.message.split('\n')[0]}${crashes.length ? ` (and the app crashed: ${crashes[0]})` : ''}`
  }
  for (const p of people) await p.profile.close().catch(() => {})
  people = []
  results.push({ name, ok: !error })
  console.log(error ? `  FAIL ${name}: ${error}` : `  ok   ${name} (${Date.now() - t} ms)`)
}

/** Lets the test decide what happens to requests: the first rule whose `path` fits (`/api/…` or a pattern) is used. */
async function meddle(page) {
  const rules = []
  await page.setRequestInterception(true)
  page.on('request', async (req) => {
    const path = new URL(req.url()).pathname + new URL(req.url()).search
    const rule = rules.find((r) => (r.method ?? req.method()) === req.method() && r.path.test(path))
    try {
      if (!rule) return await req.continue()
      rule.seen = (rule.seen ?? 0) + 1
      if (rule.before) await rule.before(req)
      const ms = typeof rule.wait === 'function' ? rule.wait(path) : (rule.wait ?? 0)
      if (ms) await wait(ms)
      if (rule.offline) return await req.abort('internetdisconnected')
      if (rule.answer) return await req.respond({ contentType: 'application/json', ...rule.answer })
      await req.continue()
    } catch {
      // The page went away before its request did.
    }
  })
  return rules
}

const where = (page) => new URL(page.url()).pathname
const who = (page) => page.$eval('[data-testid=me-roles]', (e) => e.textContent.trim())
const signedIn = (page) => page.waitForSelector('main#main', { timeout: 15_000 })
/** The first element that shows a text. */
const shows = (page, needle, timeout = 10_000) =>
  page.waitForFunction((n) => document.body.innerText.includes(n), { timeout }, needle)
/** One address of a kind that the person sees in a list. */
const firstLink = (page, start) =>
  page.waitForFunction((s) => [...document.querySelectorAll('a')].map((a) => a.getAttribute('href')).find((h) => h?.startsWith(s)), {}, start).then((h) => h.jsonValue())

console.log(`Ratib web, trouble on purpose, against ${SITE}`)
try {
  // ------------------------------------------------------------------------------------------------ signing in
  await step('a wrong password is said, and the email stays', async () => {
    const page = await person({ path: '/login' })
    page.expectsErrors = true
    await fill(page, 'email', 'nobody@example.ae')
    await fill(page, 'password', 'not-the-password')
    await click(page, 'sign-in')
    await page.waitForSelector('[data-testid=form-error]')
    check((await page.$eval('[data-testid=email]', (e) => e.value)) === 'nobody@example.ae', 'the email is gone')
    check(!/http_|unauthori/i.test(await page.$eval('[data-testid=form-error]', (e) => e.textContent)), 'the message is technical')
  })
  await step('signing in without a network is said, and works afterwards', async () => {
    const page = await person({ path: '/login' })
    const rules = await meddle(page)
    rules.push({ path: /^\/api\//, offline: true })
    await click(page, 'demo-hr')
    await page.waitForSelector('[data-testid=form-error]')
    rules.length = 0
    await click(page, 'demo-hr')
    await signedIn(page)
  })
  await step('a double click signs in once', async () => {
    const page = await person({ path: '/login' })
    const rules = await meddle(page)
    const rule = { path: /^\/api\/auth\/demo/, wait: 800 }
    rules.push(rule)
    await page.waitForSelector('[data-testid=demo-hr]')
    await page.$eval('[data-testid=demo-hr]', (b) => (b.click(), b.click()))
    await signedIn(page)
    check(rule.seen === 1, `${rule.seen} requests`)
  })
  await step('the language is switched while the sign-in runs', async () => {
    const page = await person({ path: '/login' })
    const rules = await meddle(page)
    rules.push({ path: /^\/api\/auth\/demo/, wait: 1500 })
    await click(page, 'demo-hr')
    await wait(200)
    await click(page, 'lang-switch')
    await page.waitForFunction(() => document.documentElement.dir === 'rtl')
    await signedIn(page)
    check(where(page) === '/ar', `landed on ${where(page)}`)
  })
  await step('the address after the sign-in stays inside the app', async () => {
    for (const next of ['/\\example.org/x', '//example.org/x', 'https://example.org/x', '/\t/example.org/x', '/login?next=/runs']) {
      const page = await person({ path: '/login' })
      const left = []
      page.on('request', (r) => r.isNavigationRequest() && !r.url().startsWith(SITE) && left.push(r.url()))
      await page.goto(`${SITE}/login?next=${encodeURIComponent(next)}`, { waitUntil: 'networkidle2' })
      await click(page, 'demo-hr')
      await wait(1200)
      check(left.length === 0 && page.url().startsWith(SITE), `next=${next} leads to ${left[0] ?? page.url()}`)
      check(where(page) === '/', `next=${next} lands on ${where(page)}`)
    }
  })
  await step('the next person lands on their own page, not on the last one of somebody else', async () => {
    const page = await person({ who: 'hr', path: '/runs' })
    // The month before the open one: it is paid and has payslips, whatever happened to the open one.
    const run = await page.$$eval('main a[href^="/runs/"]', (a) => [...new Set(a.map((e) => e.getAttribute('href')))][1])
    await go(page, run)
    await click(page, 'sign-out')
    await page.waitForSelector('[data-testid=login]')
    await wait(500)
    check(!page.url().includes('next='), `the sign-in page is ${page.url()}`)
    await click(page, 'demo-employee')
    await signedIn(page)
    await wait(500)
    check(where(page) === '/me', `the employee landed on ${where(page)}`)
  })
  await step('a session that ended leads back to the same place, with its tab', async () => {
    const page = await person({ who: 'hr', path: '/reports?tab=cost' })
    page.expectsErrors = true
    await page.deleteCookie(...(await page.cookies(`${SITE}/api/auth`)))
    await page.reload({ waitUntil: 'networkidle2' })
    await page.waitForSelector('[data-testid=login]')
    await wait(300)
    await click(page, 'demo-hr')
    await signedIn(page)
    await wait(500)
    check(page.url() === `${SITE}/reports?tab=cost`, `back on ${page.url()}`)
  })
  await step('signing out without a network says that it did not work', async () => {
    const page = await person({ who: 'hr' })
    const rules = await meddle(page)
    rules.push({ path: /^\/api\/auth\/logout/, offline: true })
    await click(page, 'sign-out')
    await toast(page)
    check(await page.$('main#main'), 'the page says signed out, the session still lives')
    rules.length = 0
    await click(page, 'sign-out')
    await page.waitForSelector('[data-testid=login]')
  })

  // ------------------------------------------------------------------------------------------------ staying signed in
  await step('a reload without a network keeps the session', async () => {
    const page = await person({ who: 'hr', path: '/runs' })
    const rules = await meddle(page)
    rules.push({ path: /^\/api\//, offline: true })
    await page.reload({ waitUntil: 'networkidle2' })
    await wait(800)
    check(!(await page.$('[data-testid=login]')), 'the sign-in page shows, although the session is still good')
    rules.length = 0
    await click(page, 'session-retry')
    await signedIn(page)
    check(where(page) === '/runs', `back on ${where(page)}`)
  })
  await step('a reload while the server is down (502) keeps the session', async () => {
    const page = await person({ who: 'hr', path: '/runs' })
    const rules = await meddle(page)
    rules.push({ path: /^\/api\//, answer: { status: 502, body: 'Bad gateway', contentType: 'text/plain' } })
    await page.reload({ waitUntil: 'networkidle2' })
    await wait(800)
    rules.length = 0
    await page.reload({ waitUntil: 'networkidle2' })
    await signedIn(page)
  })
  await step('when the app itself does not arrive, the page says so', async () => {
    for (const [path, words] of [['/', 'could not be opened'], ['/ar/runs', 'تعذر فتح راتب']]) {
      for (const lost of [/_bg\.wasm$/, /^\/ratib-web\.js$/]) {
        const page = await person({ path: '/login' })
        const rules = await meddle(page)
        rules.push({ path: lost, offline: true })
        await page.goto(SITE + path, { waitUntil: 'domcontentloaded' })
        await shows(page, words)
        page.crashes.length = 0 // The loader also reports the lost file as an error; here that is the point.
      }
    }
  })
  await step('two quick reloads while a refresh runs keep the session, even when its answer is lost', async () => {
    const page = await person({ who: 'hr', path: '/runs' })
    const rules = await meddle(page)
    const lost = {
      path: /^\/api\/auth\/refresh/,
      // The server answers (and gives out a new cookie), but the browser never hears of it.
      before: async () => {
        const cookies = await page.cookies(`${SITE}/api/auth`)
        await fetch(`${SITE}/api/auth/refresh`, { method: 'POST', headers: { cookie: cookies.map((c) => `${c.name}=${c.value}`).join('; ') } })
      },
      wait: 1500,
      offline: true,
    }
    rules.push(lost)
    page.reload().catch(() => {})
    await wait(700)
    page.reload().catch(() => {})
    await wait(700)
    rules.length = 0
    await page.reload({ waitUntil: 'networkidle2' })
    await signedIn(page)
    check(where(page) === '/runs', `on ${where(page)}`)
  })
  await step('a refresh that fails for a moment does not sign out in the middle of the work', async () => {
    const page = await person({ who: 'hr', path: '/runs' })
    page.expectsErrors = true
    const rules = await meddle(page)
    rules.push({ path: /^\/api\/auth\/refresh/, offline: true })
    rules.push({ path: /^\/api\/employees/, answer: { status: 401, body: '{"status":401,"code":"unauthorized"}' } })
    await click(page, 'nav-employees')
    await page.waitForSelector('[data-testid=error-message]')
    check(!(await page.$('[data-testid=login]')), 'signed out')
    rules.length = 0
    await page.$$eval('[role=alert] button', (b) => b[0].click())
    await page.waitForSelector('[data-testid=employee-row]')
  })

  // ------------------------------------------------------------------------------------------------ two tabs
  const secondTab = async (page) => {
    const tab = await page.profile.newPage()
    await tab.setViewport({ width: 1440, height: 900 })
    await tab.goto(SITE, { waitUntil: 'networkidle2' })
    await signedIn(tab)
    return tab
  }
  await step('two tabs: signing out in one signs out the other', async () => {
    const page = await person({ who: 'hr', path: '/employees' })
    const tab = await secondTab(page)
    await click(tab, 'sign-out')
    await tab.waitForSelector('[data-testid=login]')
    await page.waitForSelector('[data-testid=login]', { timeout: 5_000 })
  })
  await step('two tabs: when somebody else signs in, the old page does not go on as that person', async () => {
    const page = await person({ who: 'hr', path: '/employees' })
    page.expectsErrors = true
    const tab = await secondTab(page)
    // The other tab signs in as finance without a word to this one (as after a reload in private storage).
    await tab.evaluate(async () => {
      await fetch('/api/auth/logout', { method: 'POST' })
      await fetch('/api/auth/demo', { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{"role":"finance"}' })
    })
    const sent = []
    page.on('request', (r) => r.url().includes('/api/employees') && r.method() === 'POST' && sent.push(r.headers().authorization))
    await click(page, 'new-employee')
    await page.evaluate(() => {
      for (const i of document.querySelectorAll('[data-testid=new-employee-dialog] input')) {
        i.value = { date: '1990-01-01', month: '2026-01', email: 'x@example.ae' }[i.type] ?? (i.inputMode === 'decimal' ? '5000' : 'Trouble')
        i.dispatchEvent(new Event('input', { bubbles: true }))
      }
      document.querySelector('[data-testid=new-employee-dialog] form').noValidate = true
    })
    await click(page, 'new-employee-submit')
    await wait(2500)
    check(sent.length <= 1, `the form was sent ${sent.length} times, the last time as somebody else`)
    await signedIn(page)
    await settle(page)
    check(/finance/i.test(await who(page)) && where(page) === '/', `the page is ${where(page)} for ${await who(page)}`)
  })
  await step('two tabs refresh at the same time and both stay signed in', async () => {
    const page = await person({ who: 'hr', path: '/runs' })
    const tab = await secondTab(page)
    await Promise.all([page.reload({ waitUntil: 'networkidle2' }), tab.reload({ waitUntil: 'networkidle2' })])
    await Promise.all([signedIn(page), signedIn(tab)])
    await Promise.all([page.reload({ waitUntil: 'networkidle2' }), tab.reload({ waitUntil: 'networkidle2' })])
    await Promise.all([signedIn(page), signedIn(tab)])
  })

  // ------------------------------------------------------------------------------------------------ roles
  await step('HR makes the PDF of somebody else\'s payslip', async () => {
    const page = await person({ who: 'hr', path: '/runs' })
    await page.$$eval('[data-testid=run-row] a', (a) => a[1].click())
    await page.waitForSelector('[data-testid=payslip-row]')
    await settle(page)
    await page.$$eval('[data-testid=payslip-row] a', (a) => a[5].click())
    await page.waitForSelector('[data-testid=payslip-net]')
    const started = page.waitForResponse((r) => new URL(r.url()).pathname === '/api/documents')
    await click(page, 'payslip-pdf')
    const answer = await started
    check(answer.ok(), `the API answered ${answer.status()}`)
    const says = await toast(page, 60_000)
    check(/saved/i.test(says), `toast says "${says}"`)
  })
  for (const role of ['finance', 'auditor']) {
    await step(`${role}: no button for documents that only HR may make`, async () => {
      const page = await person({ who: role, path: '/employees' })
      await page.$$eval('[data-testid=employee-row] a', (a) => a[7].click())
      await page.waitForSelector('[data-testid=tab-payslips]')
      check(!(await page.$('[data-testid=tab-letters]')), 'the Letters tab shows')
      await click(page, 'tab-payslips')
      await click(page, 'employee-payslip')
      await page.waitForSelector('[data-testid=payslip-net]')
      check(!(await page.$('[data-testid=payslip-pdf]')), 'the PDF button shows')
    })
  }

  // ------------------------------------------------------------------------------------------------ slow answers
  await step('a slow answer never shows under a newer filter', async () => {
    const page = await person({ who: 'hr', path: '/employees' })
    const names = await page.$$eval('[data-testid=employee-name]', (n) => n.map((e) => e.textContent.trim().split(' ')[0]))
    const second = names.find((n) => n !== names[0])
    const rules = await meddle(page)
    rules.push({ path: new RegExp(`q=${names[0]}`), wait: 2500 })
    await fill(page, 'employee-search', names[0])
    await wait(1000)
    check((await count(page, 'employee-row')) < names.length, 'after a second, the unfiltered list still shows under the filter')
    await fill(page, 'employee-search', second)
    await page.waitForFunction(
      (n) => {
        const rows = [...document.querySelectorAll('[data-testid=employee-name]')]
        return rows.length > 0 && rows.every((r) => r.textContent.includes(n))
      },
      { timeout: 1_500 },
      second,
    ).catch(() => {
      throw new Error(`the answer for "${second}" waits for the slow one`)
    })
    await wait(2500)
    check((await page.$$eval('[data-testid=employee-name]', (n) => n.map((e) => e.textContent))).every((n) => n.includes(second)), 'the late answer replaced the newer one')
  })
  await step('another person\'s page never shows the last person\'s data', async () => {
    const page = await person({ who: 'hr', path: '/employees' })
    const links = await page.$$eval('[data-testid=employee-row] a', (a) => a.slice(0, 3).map((x) => x.getAttribute('href')))
    await page.$$eval('[data-testid=employee-row] a', (a) => a[0].click())
    await page.waitForSelector('[data-testid=tab-contracts]')
    const name = await page.$eval('h1', (h) => h.textContent)
    const rules = await meddle(page)
    rules.push({ path: new RegExp(links[1].split('/').at(-1)), wait: 2500 })
    await page.evaluate((to) => {
      const a = document.createElement('a')
      a.href = to
      document.querySelector('main').append(a)
      a.click()
      a.remove()
    }, links[1])
    await wait(900)
    check(where(page) === links[1], `the address is ${where(page)}`)
    check((await page.$eval('h1', (h) => h.textContent).catch(() => '')) !== name, `the page of ${name} shows under the address of somebody else`)
  })
  await step('a page that is left while it saves does not crash the app', async () => {
    const page = await person({ who: 'hr', path: '/employees' })
    await page.$$eval('[data-testid=employee-row] a', (a) => a[1].click())
    await click(page, 'tab-inputs')
    const rules = await meddle(page)
    rules.push({ path: /\/items$/, wait: 1500, answer: { status: 201, body: '{"id":"00000000-0000-0000-0000-000000000000"}' } })
    await click(page, 'add-item')
    await fill(page, 'item-label', 'Trouble check')
    await fill(page, 'item-amount', '1.00')
    await click(page, 'item-submit')
    await wait(200)
    await click(page, 'nav-runs')
    await page.waitForSelector('[data-testid=run-row]')
    await wait(2000)
    check(page.crashes.length === 0, `the app crashed: ${page.crashes[0]}`)
    await click(page, 'nav-employees')
    await page.waitForSelector('[data-testid=employee-row]', { timeout: 5_000 })
  })
  await step('a double click saves once', async () => {
    const page = await person({ who: 'hr', path: '/employees' })
    await page.$$eval('[data-testid=employee-row] a', (a) => a[1].click())
    await click(page, 'tab-inputs')
    const rules = await meddle(page)
    const rule = { path: /\/items$/, wait: 600, answer: { status: 422, body: '{"status":422,"code":"invalid","field":"amount","detail":"Not an amount."}' } }
    rules.push(rule)
    page.expectsErrors = true
    await click(page, 'add-item')
    await fill(page, 'item-label', 'Trouble check')
    await fill(page, 'item-amount', '1.00')
    await page.$eval('[data-testid=item-submit]', (b) => (b.click(), b.click()))
    await page.waitForSelector('[data-testid=form-error]')
    check(rule.seen === 1, `sent ${rule.seen} times`)
    check((await page.$eval('[data-testid=item-label]', (e) => e.value)) === 'Trouble check', 'the input is gone')
  })

  /** The pay inputs of a person who has one that can be removed. */
  const inputs = async (page) => {
    // The first one is the HR person of the demo, who has no buttons on their own record.
    const id = (await page.$$eval('[data-testid=employee-row] a', (a) => a[1].getAttribute('href'))).split('/').at(-1)
    const token = (await (await fetch(`${SITE}/api/auth/demo`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{"role":"hr"}' })).json()).access_token
    const person_ = await (await fetch(`${SITE}/api/employees/${id}`, { headers: { authorization: `Bearer ${token}` } })).json()
    person_.inputs = [{ id: '00000000-0000-4000-8000-0000000000aa', kind: 'item', category: 'bonus', label: { en: 'Trouble bonus', ar: 'مكافأة' }, amount: '10.00', date: '2026-12-01', recurring: false, note: '' }]
    return { id, person_ }
  }
  await step('removing an entry: a double click asks once, a refusal is said in words', async () => {
    const page = await person({ who: 'hr', path: '/employees' })
    const { id, person_ } = await inputs(page)
    const rules = await meddle(page)
    rules.push({ path: new RegExp(`/api/employees/${id}$`), method: 'GET', answer: { status: 200, body: JSON.stringify(person_) } })
    const refusal = { path: /\/items\//, method: 'DELETE', wait: 500, answer: { status: 409, body: '{"status":409,"code":"paid_already","detail":"An approved month has paid this item already."}' } }
    rules.push(refusal)
    await go(page, `/employees/${id}?tab=inputs`)
    await click(page, 'remove-input')
    await page.waitForSelector('[data-testid=ask-yes]')
    await page.$eval('[data-testid=ask-yes]', (b) => (b.click(), b.click()))
    await page.waitForSelector('[data-testid=form-error]')
    check(refusal.seen === 1, `sent ${refusal.seen} times`)
    check(/has paid this item already/.test(await page.$eval('[data-testid=form-error]', (e) => e.innerText)), 'the reason is not said')
    check((await count(page, 'input-row')) === 1, 'the row is gone although it was refused')
  })
  await step('after a removal the buttons wait until the page shows it', async () => {
    const page = await person({ who: 'hr', path: '/employees' })
    const { id, person_ } = await inputs(page)
    const rules = await meddle(page)
    const load = { path: new RegExp(`/api/employees/${id}$`), method: 'GET', answer: { status: 200, body: JSON.stringify(person_) } }
    const remove = { path: /\/items\//, method: 'DELETE', answer: { status: 204, body: '' } }
    rules.push(load, remove)
    await go(page, `/employees/${id}?tab=inputs`)
    load.wait = 1500
    await click(page, 'remove-input')
    await click(page, 'ask-yes')
    await page.waitForFunction(() => !document.querySelector('[role=dialog]'))
    check(await page.$eval('[data-testid=remove-input]', (b) => (b.click(), b.disabled)), 'the button of the removed row still works')
    await wait(300)
    check((await count(page, 'ask-yes')) === 0, 'it asks again about a row that is gone')
    load.answer = { status: 200, body: JSON.stringify({ ...person_, inputs: [] }) }
    await page.waitForFunction(() => !document.querySelector('[data-testid=input-row]'), { timeout: 10_000 })
    check(remove.seen === 1, `sent ${remove.seen} times`)
  })
  await step('HR has no buttons for changes on their own record', async () => {
    const page = await person({ who: 'hr', path: '/' })
    const me = (await (await fetch(`${SITE}/api/auth/demo`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{"role":"hr"}' })).json()).me
    check(me.employee?.id, 'the HR person of the demo is not an employee')
    await go(page, `/employees/${me.employee.id}`)
    await page.waitForSelector('[data-testid=own-record]')
    for (const id of ['change-bank', 'tab-exit']) check((await count(page, id)) === 0, `${id} is there`)
    await go(page, `/employees/${me.employee.id}?tab=inputs`)
    for (const id of ['add-item', 'remove-input']) check((await count(page, id)) === 0, `${id} is there`)
  })

  // ------------------------------------------------------------------------------------------------ dialogs
  await step('a dialog takes the focus, keeps it, and Escape closes it', async () => {
    const page = await person({ who: 'hr', path: '/runs' })
    await page.focus('[data-testid=new-run]')
    await page.keyboard.press('Enter')
    await page.waitForSelector('[data-testid=new-run-dialog]')
    await wait(150)
    const inside = () => page.evaluate(() => !!document.activeElement.closest('[role=dialog]'))
    check(await inside(), 'the focus stays behind the dialog')
    for (let i = 0; i < 8; i++) await page.keyboard.press('Tab')
    check(await inside(), 'Tab leaves the dialog')
    await page.keyboard.press('Escape')
    await page.waitForFunction(() => !document.querySelector('[data-testid=new-run-dialog]'), { timeout: 2_000 })
    check((await page.evaluate(() => document.activeElement.dataset.testid)) === 'new-run', 'the focus does not go back to the button')
  })
  await step('a rejection note written for one person is not there for the next', async () => {
    const page = await person({ who: 'hr', path: '/leave?tab=requests' })
    check((await count(page, 'leave-reject')) > 1, 'the demo has fewer than two open requests')
    await click(page, 'leave-reject', 0)
    await fill(page, 'reject-note', 'Only for the first person')
    await page.$eval('[data-testid=reject-dialog] button[type=button], [data-testid=reject-dialog] button', (b) => b.click())
    await wait(200)
    await click(page, 'leave-reject', 1)
    check((await page.$eval('[data-testid=reject-note]', (e) => e.value)) === '', 'the note of the first person is still there')
  })
  await step('a pay change that starts later is not the pay of today', async () => {
    const page = await person({ who: 'hr', path: '/employees' })
    const rules = await meddle(page)
    const id = (await page.$$eval('[data-testid=employee-row] a', (a) => a[0].getAttribute('href'))).split('/').at(-1)
    const token = (await (await fetch(`${SITE}/api/auth/demo`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: '{"role":"hr"}' })).json()).access_token
    const person_ = await (await fetch(`${SITE}/api/employees/${id}`, { headers: { authorization: `Bearer ${token}` } })).json()
    const now = person_.contracts.find((c) => !c.effective_to)
    now.effective_to = '2027-12-31'
    const later = { ...now, id: undefined, version: now.version + 1, effective_from: '2028-01-01', effective_to: null, basic: '99000.00', gross: '99999.00' }
    person_.contracts.push({ ...later, id: now.id })
    rules.push({ path: new RegExp(`/api/employees/${id}$`), answer: { status: 200, body: JSON.stringify(person_) } })
    await page.$$eval('[data-testid=employee-row] a', (a) => a[0].click())
    await page.waitForSelector('[data-testid=tab-contracts]')
    check(!(await text(page)).includes('99,999.00'), 'the raise of 2028 shows as "Pay now"')
    await click(page, 'tab-contracts')
    const row = await page.$$eval('[data-testid=contract-row]', (r) => r[0].innerText)
    check(!/now/.test(row), `the version of 2028 says "${row.replaceAll('\t', ' | ')}"`)
  })

  // ------------------------------------------------------------------------------------------------ every page
  await step('a reload works on every page, in both languages', async () => {
    const page = await person({ who: 'hr', path: '/runs' })
    // The month before the open one: it is paid and has payslips, whatever happened to the open one.
    const run = await page.$$eval('main a[href^="/runs/"]', (a) => [...new Set(a.map((e) => e.getAttribute('href')))][1])
    await go(page, run)
    const slip = await firstLink(page, '/payslips/')
    await go(page, '/employees')
    const employee = await firstLink(page, '/employees/')
    for (const path of ['/', '/runs', run, slip, '/employees', employee, `${employee}?tab=leave`, '/leave?tab=requests', '/eos', '/reports?tab=journal', '/imports', '/audit', '/me', '/me?tab=leave', '/about']) {
      for (const lang of ['', '/ar']) {
        const at = path === '/' ? lang || '/' : lang + path
        await page.goto(SITE + at, { waitUntil: 'networkidle2' })
        await settle(page)
        await page.reload({ waitUntil: 'networkidle2' })
        await settle(page)
        check(page.url() === SITE + at, `${at} became ${page.url()}`)
        check((await page.$$('h1')).length > 0 && !(await page.$('[data-testid=error-message]')), `${at} did not come back`)
        check((await page.evaluate(() => document.documentElement.lang)) === (lang ? 'ar' : 'en'), `${at} is in the wrong language`)
      }
    }
  })
  await step('the back button goes back through pages and tabs', async () => {
    const page = await person({ who: 'hr', path: '/' })
    await click(page, 'nav-employees')
    await page.waitForSelector('[data-testid=employee-row]')
    await page.$$eval('[data-testid=employee-row] a', (a) => a[0].click())
    await click(page, 'tab-leave')
    await page.waitForSelector('[data-testid=leave-balance]')
    await page.goBack()
    await page.waitForFunction(() => document.querySelector('[data-testid=tab-overview]')?.getAttribute('aria-current') === 'page')
    await page.goBack()
    await page.waitForSelector('[data-testid=employee-row]')
    await page.goBack()
    await page.waitForSelector('[data-testid=stat-headcount]')
    check(where(page) === '/', `on ${where(page)}`)
  })
} finally {
  await browser.close()
}

const failed = results.filter((r) => !r.ok)
console.log(`\n${results.length - failed.length} of ${results.length} checks passed in ${Math.round((Date.now() - started) / 1000)} s`)
process.exit(failed.length ? 1 : 0)
