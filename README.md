# Ratib web app

**Payroll in clear steps, and every number explains itself.** Ratib (راتب, "salary") runs a UAE payroll month from draft to
approved to paid to locked. Click any amount on a payslip and it shows how it was worked out: the formula with the numbers
filled in, what went into it, and the rule with its source in UAE law. Employees get their own portal for payslips, leave and
letters, made for the phone.

This repository is the web app: Rust compiled to WebAssembly with [Leptos](https://leptos.dev) 0.8, Tailwind CSS 4, Trunk.
API (Rust, axum, PostgreSQL): **[uae-payroll-system-be](https://github.com/vaseem148/uae-payroll-system-be)**

![The dashboard after the demo sign-in as HR](docs/screenshots/dashboard-1440.png)

_The month at a glance: where the run stands, what it costs, what needs somebody, who is joining and leaving._

> The company "Qandeel Engineering & Facilities L.L.C.", its 120 people, its banks and every identifier are made up.
> **Not legal advice:** the rules are how this app reads UAE law and common practice. Check them before paying real people.

[See it in two minutes](#see-it-in-two-minutes) · [Screens](#screens) · [How it is built](#how-it-is-built) ·
[Quick start](#quick-start) · [Tests](#tests) · [Deploy](#deploy) · [Limits](#limits)

## See it in two minutes

1. On the sign-in page, choose **HR**. The dashboard shows this month, still a draft (the demo is always written for
   today).
2. **Open the run** and calculate it. Six steps: calculate → review → approve → WPS file → paid → lock. The warnings need a short
   explanation (a joiner, a leaver, overtime over the limit, deductions held to their limits, big changes against last month).
   Select them, explain them, send the month for approval. HR has no approve button: nobody approves their own work.
3. Open a payslip and click an underlined amount. Beside it stands the formula with the numbers filled in, the inputs
   (which explain themselves too) and, where a rule applies, its value and source in the law.
4. Sign out, choose **Finance approver**: approve, make the WPS salary file, let the simulated bank answer, mark the month paid,
   lock it.
5. Choose **Employee** on a phone (or a narrow window): the last payslip, leave left, ask for leave, a salary certificate as a
   PDF, and "what if I left on…" for the end-of-service gratuity.
6. Press **العربية**: the same app in Arabic, right to left, with the people's names in Arabic and amounts in د.إ.

|                                                                                        |                                                                                 |
| -------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
| ![A payroll run in its six steps](docs/screenshots/run-1440.png)                       | ![A payslip with the explanation of an amount beside it](docs/screenshots/payslip-explained-1440.png) |
| ![End of service for one person](docs/screenshots/end-of-service-1440.png)             | ![Who is away, as a calendar](docs/screenshots/leave-1440.png)                  |
| ![The dashboard in Arabic, right to left](docs/screenshots/dashboard-arabic-1440.png)  | ![The dashboard in dark colours](docs/screenshots/dashboard-dark-1440.png)      |

<p>
  <img src="docs/screenshots/portal-390.png" width="240" alt="The employee portal on a phone">
  <img src="docs/screenshots/portal-payslip-explained-390.png" width="240" alt="A payslip explaining itself on a phone">
  <img src="docs/screenshots/portal-arabic-390.png" width="240" alt="The portal in Arabic on a phone">
</p>

## Screens

| Screen | What it does | Code |
| --- | --- | --- |
| Sign-in | One button per demo role, or email and password | [`login.rs`](src/pages/login.rs) |
| Dashboard | This month's run, payroll cost (gross plus the company's pension contributions), headcount, alerts, 14 months of cost, departments | [`dashboard.rs`](src/pages/dashboard.rs) |
| Payroll runs | Every month and its state; corrections of locked months that wait for a run | [`runs.rs`](src/pages/runs.rs) |
| A run | The six steps with who did what and when, totals against last month, warnings to explain, payslips, WPS files and the bank's answers, send back, reopen, a new bank account and paying again when the bank refused a salary, lock with a note for unpaid salaries | [`run.rs`](src/pages/run.rs) |
| Payslip | Earnings, deductions, days, the WPS split, what the company pays on top; every amount opens its explanation | [`payslip.rs`](src/pages/payslip.rs), [`explain.rs`](src/ui/explain.rs) |
| Employees | Search and filters, add a person (HR) | [`employees.rs`](src/pages/employees.rs) |
| An employee | Overview, contract versions, pay inputs (one-off items, hours, advances) that are entered and removed again, a new bank account, leave entered for staff without an account, payslips, letters, leaving and staying after all | [`employee.rs`](src/pages/employee.rs) |
| Leave | Who is away as a month calendar, requests to decide, leave that HR enters for somebody else, public holidays (HR edits them) | [`leave.rs`](src/pages/leave.rs) |
| End of service | Gratuity, leave not taken and the last salary for a person and a last day, each explained | [`eos.rs`](src/pages/eos.rs) |
| Reports | Payroll register, cost by department or branch, provisions, journal, WPS on time; each as CSV | [`reports.rs`](src/pages/reports.rs) |
| Imports | Hours or one-off items from a CSV, checked as a whole: all rows go in, or none and the problems are listed | [`imports.rs`](src/pages/imports.rs) |
| Audit log | Every change and every look at a salary; the hash chain is checked on the page | [`audit.rs`](src/pages/audit.rs) |
| My pay (portal) | Last payslip, leave balance and requests, letters, what-if gratuity; managers decide their team's leave | [`portal.rs`](src/pages/portal.rs) |
| About and rules | The rule sets in force with their sources, "not legal advice" | [`about.rs`](src/pages/about.rs) |

Ctrl+K (⌘K on a Mac, or the search field) goes to any page the role may open or, for HR, finance and auditors, to a person by
name, number or job title; it also switches the language or the theme and signs out ([`palette.rs`](src/ui/palette.rs)).

## How it is built

```mermaid
flowchart LR
  B["Browser<br/>Leptos in WebAssembly"] -- "/api/… on the same origin" --> P{"trunk serve (development)<br/>scripts/serve.mjs (local, as in production)<br/>Vercel rewrite"}
  P --> A["ratib-api<br/>Rust · axum"]
  A --> D[("PostgreSQL")]
  O["openapi.json<br/>(from the API)"] -- "scripts/gen-api.mjs" --> G["src/api/generated.rs<br/>typed client"]
```

| Claim | Where |
| --- | --- |
| The client cannot drift from the API: types and calls are generated from the API's OpenAPI document, and CI fails when the generated file differs | [`gen-api.mjs`](scripts/gen-api.mjs), [`generated.rs`](src/api/generated.rs), [`ci.yml`](.github/workflows/ci.yml) |
| Buttons follow what the API allows: the run page shows an action only when the API's `can` says this person may do it, and says why approval is blocked for whoever prepared the month | [`run.rs`](src/pages/run.rs) (`NextStep`) |
| The access token lives in memory only; the refresh token is an httpOnly cookie of the same origin. Concurrent 401s share one refresh, and only a refusal of the API signs anybody out: no network, a server in trouble or a quick double reload do not. Tabs follow each other: a sign-out counts in all of them, and nothing is sent in the name of somebody else who signed in | [`session.rs`](src/session.rs), [`api/mod.rs`](src/api/mod.rs) |
| English by default, always: the language comes from the address (`/ar/…`) and nothing else, not the browser, not a cookie | [`i18n.rs`](src/i18n.rs), checked by the first step of [`drive.mjs`](scripts/drive.mjs) |
| Money is never a float: amounts stay strings from the API, sums are made in fils (integers), and rounding for the screen is done on the digits, half away from zero like the API | [`format.rs`](src/format.rs) (`sum`, `rounded`) |
| Every refusal of the API is shown in words, in both languages, with the field it is about | [`i18n.rs`](src/i18n.rs) (`problem`) |
| No inline script: the CSP allows only this site's own files (and `wasm-unsafe-eval` for WebAssembly) | [`post-build.mjs`](scripts/post-build.mjs), [`vercel.json`](vercel.json) |

```
src/
  api/        the client: generated.rs (from openapi.json) and mod.rs (tokens, one refresh at a time, errors, files)
  pages/      one file per screen
  ui/         the sheets, chips, dialogs, toasts and tabs; the pay ribbon, the months as coupons, the explanation, Ctrl+K
  i18n.rs     English and Arabic, the /ar prefix, the API's error codes in words
  format.rs   money, numbers, days and months in the UAE, for both languages
  plural.rs   "1 day", "2 days", and the five Arabic forms (يوم، يومان، أيام، يومًا، يوم)
  session.rs  who is signed in, what each role may open
styles/       Tailwind CSS 4: the colours of both themes and the pieces of the look, in one file
assets/       the fonts (served by this site), the mark, the theme script that runs before the first paint
scripts/      gen-api, serve, drive, drive-trouble, screenshots, the Vercel build
```

### The look

A payslip used to come in an envelope: violet security lining, carbon copies in white, lilac, yellow and pink, a perforated
edge. Each part has one meaning here.

- **The months are coupons.** The strip above a run or a payslip is a book of them; the open month is torn out and is the page.
- **The colour of the paper says who has to act.** White is information, yellow waits for somebody, lilac explains, pink is an
  error. It is never decoration.
- **One ribbon for every salary**: basic, housing, transport, overtime, one-off, and hatched what was taken off, always in this
  order and these colours, in both languages and both themes.
- **Fonts**: [Kufam](https://fonts.google.com/specimen/Kufam) for headings and large amounts,
  [Fustat](https://fonts.google.com/specimen/Fustat) for everything somebody reads or copies, and
  [Handjet](https://fonts.google.com/specimen/Handjet) for the rubber stamp. All three draw Latin and Arabic.
- Text has a contrast of at least 4.5 : 1 and marks 3 : 1 in both themes, measured from the colours in
  [`styles/app.css`](styles/app.css).

## Quick start

Needs Rust (stable) with the `wasm32-unknown-unknown` target, [Trunk](https://trunkrs.dev) 0.22, `wasm-bindgen-cli` of the
version in `Cargo.lock`, Node 24, and the [API](https://github.com/vaseem148/uae-payroll-system-be) on port 4016
(`cargo run` there: it brings its own database and writes the demo company).

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk --version 0.22.3 --locked
cargo install wasm-bindgen-cli --version "$(grep -A1 'name = "wasm-bindgen"' Cargo.lock | sed -n 's/version = "\(.*\)"/\1/p')" --locked
npm ci
trunk serve              # http://localhost:3016, /api goes to the API on 4016
```

Sign in with one click, or with `aisha.rahman@qandeel.demo` (HR), `omar.haddad@qandeel.demo` (finance),
`priya.nair@qandeel.demo` (employee), `daniel.okafor@audit.demo` (auditor) and the password `Ratib!demo2026`.

As in production (the same security headers as on Vercel):

```bash
trunk build --release
node scripts/serve.mjs   # http://localhost:3016; API=http://127.0.0.1:4016 and PORT can be changed
```

## Tests

79 unit tests and 68 browser checks, all green in the last run.

```bash
cargo test                                                              # the logic, natively
cargo fmt --check
cargo clippy --target wasm32-unknown-unknown --all-targets -- -D warnings
npm run gen-api && git diff --exit-code src/api/generated.rs            # the client matches openapi.json
npm run drive:trouble                                                   # when things go wrong (site on 3016, API on 4016)
npm run drive                                                           # the browser checks of every main flow
npm run screenshots                                                     # the pictures of this page
```

- **Unit tests** cover what can go wrong without a browser: money formatting and exact sums in both languages, months and
  days in the UAE, the `/ar` addresses, the API's errors in words, leave bars clipped to a month, cost centres adding up,
  the sample CSV files having the columns the API reads, the masking of bank accounts, which pages each role may open, where
  a sign-in may lead (never to another site), which answers end a session, late answers, plurals, amounts as people type them.
- **The browser** ([`drive.mjs`](scripts/drive.mjs)): headless Chrome against the built app and the real API, as all four roles.
  `/` opens in English for an Arabic browser with an Arabic cookie; HR adds a bonus, removes a wrong entry, takes back a last
  day, changes a bank account, enters leave for somebody else, imports hours, decides leave, calculates and explains the month;
  finance approves, makes the WPS file, imports the bank's answer, pays a refused salary again and locks; the employee asks
  for leave and withdraws it, makes a salary certificate and opens a payslip on a phone; the auditor sees no button that
  changes the month; Arabic pages are right to left with no "AED"; no sideways scrolling on a phone; axe (WCAG 2.1 A and AA)
  on the sign-in, a payslip with its explanation, the dashboard in light, dark and Arabic, and the portal; no console errors
  and no server errors on the way.
- **The browser, with trouble on purpose** ([`drive-trouble.mjs`](scripts/drive-trouble.mjs)): a wrong password, no network,
  answers that are slow or lost, a server that is down, two tabs, two people one after the other, double clicks, a
  removal the server refuses, HR on their own record, a page left while it saves, the back button, and a reload on every page in both languages.

`drive` needs the demo month open (draft or calculated): it takes the month all the way to locked. `drive:trouble` leaves the
month as it is; run it first. The API writes the demo
again for today when started on an empty database. `drive` and `screenshots` use the installed Chrome; set `CHROME` if it is
somewhere else, and `SITE` for another address.

## Deploy

`vercel.json` holds everything for Vercel: `npm ci`, then [`scripts/vercel-build.sh`](scripts/vercel-build.sh) installs Rust, the
WebAssembly target, `wasm-bindgen` (the version in `Cargo.lock`) and Trunk, and builds into `dist/`. `/api/*` is passed on to the
API, so the sign-in cookie belongs to this site; every other path gets `index.html`.

1. Deploy the [API](https://github.com/vaseem148/uae-payroll-system-be) first (its README says how).
2. If it is not at `ratib-api.onrender.com`, change the host in the `/api` rewrite of `vercel.json`.
3. Give the address of this site to the API as `WEB_ORIGINS`.

CI ([`ci.yml`](.github/workflows/ci.yml)) checks the format, clippy with warnings as errors, the unit tests, that the generated
client matches `openapi.json`, and the release build.

## Limits

- **Never deployed yet.** Everything here was measured and photographed on one computer, against the API running locally.
- Tested in Chrome only (headless, at 390 and 1440 px). Safari and Firefox have not seen it.
- The bank is simulated: the WPS file and the bank's answer follow the format the API implements, but no real bank, exchange
  or MOHRE system has read them.
- The first visit loads 2.2 MB of WebAssembly (0.76 MB gzipped), which takes a while on a slow phone; the page shows the mark
  until then. [`.cargo/config.toml`](.cargo/config.toml) has the setting that took a quarter off; `wasm-opt` was tried and saves
  less than 1% of the download, so it is not part of the build.
- The Arabic was written by the developer and checked for layout, not by a professional translator.
- Accessibility was checked with axe, not with a screen reader.
- The leave calendar shows up to 500 requests of a month; the audit log loads 50 entries at a time.
- What people typed (reasons, notes, names of banks) shows as they typed it, in English on Arabic pages too. The raw details
  of an audit entry are JSON with English names.

## License

[MIT](LICENSE). The fonts Fustat, Kufam and Handjet are under the SIL Open Font License (`OFL-*.txt` in
[`assets/fonts`](assets/fonts)).
