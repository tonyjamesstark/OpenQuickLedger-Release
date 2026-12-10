# 04 - Data connectivity and UI/core stack (research, 2026-12-10)

Conventions: every claim has a URL. `[UNVERIFIED]` = not confirmed from a fetched source this session (recalled or inferred). Crate versions/dates are from the crates.io API (`https://crates.io/api/v1/crates/<name>`), repo "last push" from the GitHub API (`https://api.github.com/repos/<owner>/<repo>`), both queried 2026-12-10. Web search summaries were used for several forum/news items; treat those as secondary.

## 1. Getting data in

### 1a. OFX Direct Connect
- Intuit's own definition: Direct Connect and Web Connect both require a contract with Intuit or the bank's OFX/online-banking provider; Direct Connect talks straight to the institution's OFX server and is the only two-way type. https://www.intuit.com/partners/fdp/implementation-support/ofx/why-connect/connectivity-types
- Aggregation (Quicken's "Express Web Connect") is a separate path that scrapes/aggregates the bank site, run by Intuit. Same URL. Quicken says that if a bank lacks Direct Connect you are auto-moved to Express Web Connect. https://www.quicken.com/support/how-quicken-connects-your-bank
- Direct Connect is shrinking:
  - Bank of America stopped OFX Direct Connect (users noticed 2025-11-22; Infinite Kind support confirmed 2025-12-01). https://infinitekind.tenderapp.com/discussions/online-banking/1251936-boa-kills-moneydance
  - Fidelity direct download reported shut off ~2025-12-01; Schwab "never" offered more than CSV; Vanguard status mixed (Banktivity says OFX no longer works, use Yodlee/Plaid). Forum reports, not vendor statements. https://infinitekind.tenderapp.com/discussions/general-questions/249501-fidelity-access/page/17 and https://www.banktivity.com/support/articles/tag/vanguard/
  - American Express pulled Direct Connect/OFX (per Banktivity). https://www.iggsoftware.com/blog/2024/02/continuing-investments-in-direct-access/
  - Ally never supported Direct Connect, only Quicken's proprietary path (works via Plaid in Moneydance+). https://infinitekind.tenderapp.com/kb/moneydance/moneydance-overview (via search summary; page not read directly) [partly UNVERIFIED]
- Intuit's marketing: ">90% of the top 150 US banks use Direct Connect and/or Web Connect" (undated, marketing). https://www.intuit.com/partners/fdp/implementation-support/ofx/why-connect/
- **No authoritative current per-bank list found.** Sources are: ofxtools `fi.cfg` (US institutions that support OFX; PRs accepted) https://ofxtools.readthedocs.io/en/latest/client.html ; GnuCash wiki OFX page (entries 2006-2013, stale) https://wiki.gnucash.org/wiki/OFX ; Quicken-community script that extracts Direct Connect banks from FIDIR.TXT (date unknown) https://community.quicken.com/discussion/comment/20164368. ofxhome.com was unreachable from this host (DNS failure), so its current status is [UNVERIFIED]; no maintained ofxhome API repo found at guessed GitHub paths.
- How the open-source clients do it:
  - ofxtools (Python, GPL-3.0-only, v1.2.0 released 2026-12-04, repo pushed 2026-12-07, 348 stars): reads/writes OFX v1 SGML and v2 XML, handles QFX Intuit extension tags, Python >=3.10, stdlib only. https://pypi.org/pypi/ofxtools/json , https://github.com/csingley/ofxtools , https://raw.githubusercontent.com/csingley/ofxtools/master/README.rst
  - Its `ofxget` client identifies itself by default as a recent Quicken for Windows; appid/appver are overridable on CLI or in `ofxget.cfg`. "Many banks configure their servers to reject any connections that aren't from Quicken." Chase and BofA need a CLIENTUID (UUID v4). https://ofxtools.readthedocs.io/en/latest/client.html
  - Moneydance says it uses the same OFX Direct Connect protocol as Quicken and tells users to ask banks for "Direct Connect for Quicken"; many banks expose only 30-90 days. https://infinitekind.tenderapp.com/kb/online-banking-and-bill-pay/direct-connect (search summary) [partly UNVERIFIED]
- **Spoofing caveats:** The ofxtools doc confirms the practice (default Quicken identity). Legal/ToS status: no source read this session addresses it; Intuit's docs say access requires a contract (above), so presenting as Quicken to a bank that licenses Intuit only is plausibly a bank-ToS issue. Treat as legal-risk [UNVERIFIED, needs counsel review]. Also: the user's bank credentials would live in our app, which is a security and liability burden.

### 1b. Web Connect / manual download (QFX/OFX/CSV)
- Mechanism: user logs into bank site, downloads .qfx/.qbo, imports; no credentials enter the app. https://www.intuit.com/partners/fdp/implementation-support/ofx/why-connect/connectivity-types
- Moneydance's own fallback for BoA is CSV import with manual column mapping, with duplicates a known problem. https://infinitekind.tenderapp.com/discussions/online-banking/1251936-boa-kills-moneydance
- Elderly-user UX (my assessment, not sourced): a "watched folder" or drag-drop of Downloads, plus fingerprint-based dedupe (FITID + date + amount), turns this into: download file -> double-click -> app opens and merges. Banks that dropped QFX only offer CSV, which needs per-bank column profiles shipped by us. Registering as the handler for .qfx/.ofx is possible in a Tauri bundle via file associations [UNVERIFIED for 2.13].

### 1c. Aggregators reachable by an individual
| Provider | Individual access | Price | Notes / URL |
|---|---|---|---|
| SimpleFIN Bridge | Yes, user-held token | $15/yr (or $1.50/mo) per site FAQ; one page said 50c per bank/month - conflicting, verify | https://bridge.simplefin.org . API: user gets Setup Token, app base64-decodes it, POSTs to claim URL, receives Access URL; `GET {access}/accounts?version=2`; ~24 req/day intended; up to 90 days history per request; errors must be shown to user. https://beta-bridge.simplefin.org/info/developers . Coverage count not found [UNVERIFIED]. Investments/holdings support not confirmed [UNVERIFIED]. |
| Plaid | Yes (Trial plan free, up to 10 Production Items, Transactions+Investments, teams created on/after 2026-04-15; PAYG "best for individuals & solo developers", prices only shown in Dashboard) | $0 trial, then usage | https://plaid.com/pricing/ . Big banks (Fidelity, Chase etc.) increasingly require extra OAuth/approval for production [UNVERIFIED]. One forum post says Plaid could not connect to Fidelity as of June 2026 (secondary). |
| Moneydance+ (Plaid-backed) | Consumer subscription | $4/mo or $40/yr for Moneydance 2022+ licence owners, 30-day trial | https://infinitekind.tenderapp.com/discussions/online-banking/1251936-boa-kills-moneydance ; 12-24 h lag reported there |
| Banktivity Direct Access | Consumer subscription; Yodlee / Plaid / Salt Edge per account | $44.99/yr (page may be dated) | https://www.iggsoftware.com/direct-access/ , https://www.iggsoftware.com/blog/2024/02/continuing-investments-in-direct-access/ |
| Akoya (FDX) | Developer sandbox self-serve; production needs onboarding, security screening, signed agreement; price not public | Standard tier (<10k connections) unpublished | https://akoya.com/pricing , https://docs.akoya.com/docs ; individual hobby production access unlikely [UNVERIFIED] |
| Teller | /pricing returned 404; not verified | - | https://teller.io [UNVERIFIED] |
| MX, GoCardless | Not researched in depth. GoCardless (ex-Nordigen) is EU/UK only [UNVERIFIED]; MX is enterprise-oriented [UNVERIFIED] | - | - |
- Practical read: SimpleFIN is the only one where the end user pays ~$15/yr and holds their own token, which fits a single non-technical user and avoids us holding a Plaid production agreement. Plaid Trial (10 items) could cover one retiree's accounts but ties the app to our Plaid account/keys and approval terms (needs a backend to hold secrets -> avoid).

### 1d. FDX / CFPB section 1033 (as of 2026-12-10)
- Oct 2024 final rule existed; CFPB reopened it with an ANPR published 2025-08-22 (comments to 2025-10-21) covering fees, who may act for the consumer, security/privacy. https://www.dlapiper.com/en/insights/publications/2025/08/cfpb-rulemaking-on-personal-financial-data-rights , https://www.gtlaw.com/en/insights/2025/9/cfpb-reopens-its-open-banking-rule-for-comment
- 2026-08-06: CFPB sent an NPRM "Personal Financial Data Rights Reconsideration" to OIRA; content not public; may allow fees to third parties. https://www.consumerfinancemonitor.com/2026/08/06/cfpb-sends-new-section-1033-open-banking-proposal-to-oira-for-review/
- Original first compliance date was 2026-06-30; whether it was extended is not confirmed. Whether the NPRM was published after Aug 2026 not found. [UNVERIFIED] Conclusion: do not plan on 1033 delivering free direct individual API access; assume aggregators remain the path. FDX API is the standard Akoya uses.

### 1e. Security quotes
- Yahoo Finance: no official API; yfinance (unofficial scraper) states Yahoo's API is "intended for personal use only", not affiliated with Yahoo. https://github.com/ranaroussi/yfinance . Yahoo API terms page: fetch redirected, not read https://legal.yahoo.com/us/en/yahoo/terms/product-atos/apiforydn/index.html [UNVERIFIED]. Breakage-prone.
- Alpha Vantage: free key ~25 requests/day, 5/min (secondary). https://www.alphavantage.co/support/api-key , https://www.macroption.com/alpha-vantage-api-limits/
- Tiingo Starter free: 50 req/hr, 1,000/day, 500 unique symbols/month, 1 GB/month; "internal use only", personal use, no sharing/display to others; paid $30/mo. https://www.tiingo.com/about/pricing . 500 symbols is ample for one retiree.
- Stooq: terms page not retrievable (empty fetch); CSV download exists but terms [UNVERIFIED]. https://stooq.com
- Mutual funds/NAV: not researched. Suggest Tiingo primary, Alpha Vantage backup, manual price entry always available.

## 2. UI/desktop stack

Versions/dates: crates.io API; last push: GitHub API (all 2026-12-10 unless noted).
| Stack | Latest | Repo last push | Accessibility on macOS | Table/grid for register | Notes |
|---|---|---|---|---|---|
| Tauri 2 (WKWebView) | 2.13.0 (2026-11-28) | 2026-12-10 | Uses system WebView, so VoiceOver reads real DOM/ARIA [inference]; known WebKit VoiceOver bugs with virtualized ARIA grids (stale tree after row recycling, nav breaks on scroll; need aria-rowindex/rowcount) https://bugs.webkit.org/show_bug.cgi?id=236865 | Best ecosystem (HTML table/virtual list libs) [UNVERIFIED which] but virtualization vs VoiceOver is the real risk | Browser zoom / CSS rem scaling gives large text for free [inference]; look is web, can mimic native |
| Slint | 1.19.1 (2026-11-24) | 2026-12-10 | AccessKit integration "always enabled on desktop" since 1.1; macOS VoiceOver completeness not confirmed https://slint.dev/blog/slint-1.1-released | Basic table; inline editing weak [UNVERIFIED] | Royalty-free licence requires attribution (v2.0), GPL-3 or commercial https://components.espressif.com/components/slint/slint/versions/1.17.0/license |
| egui/eframe | eframe 0.38.0 (2026-12-01) | 2026-12-08 | AccessKit on by default where an adapter exists; custom widgets need manual roles https://raw.githubusercontent.com/emilk/egui/main/docs/accessibility.md | egui_extras TableBuilder 0.38.0 virtual rows | Immediate mode; non-native look; AccessKit macOS adapter exists but "doesn't yet support all element types", no rich text https://raw.githubusercontent.com/AccessKit/accesskit/main/README.md |
| iced | 0.14.0 (2025-12-07, no release in ~12 months) | 2026-12-09 | None shipped; README says "experimental" https://raw.githubusercontent.com/iced-rs/iced/master/README.md ; AccessKit only proposed https://git.tdem.in/iced-rs/iced/issues/552 | No table widget in README | Reject |
| gpui | 0.3.0 (2026-12-09, first crates.io publish; 703k dl) | Zed repo 2026-12-10 | AccessKit work exists in forks (rgpui, gpui-pre); official status unconfirmed https://docs.rs/crate/rgpui/0.3.0/source/src/window/a11y.rs | Few ready widgets | API unstable; Zed-driven. Reject |
| Dioxus desktop | 0.7.10 (2026-11-27) | 2026-12-10 | Webview-based (wry) [UNVERIFIED, from memory] -> similar to Tauri | Same as Tauri | Rust-only UI via RSX; smaller ecosystem |
| cxx-qt (Qt) | 0.10.0 (2026-08-24) | 2026-12-05 | Qt has native macOS accessibility [UNVERIFIED]; README: "early development, API changes frequently"; Qt 5.15 + Qt6; MIT/Apache https://raw.githubusercontent.com/KDAB/cxx-qt/main/README.md | QTableView is the strongest grid of the lot [UNVERIFIED] | Qt itself LGPL/commercial; needs Qt install + macOS build/bundle; heavy |
| SwiftUI/AppKit + Rust via UniFFI | uniffi 0.33.0 (2026-11-25), repo 2026-12-09; swift-bridge 0.1.59 (2026-01-06, repo 2026-09-05) | - | Best: fully native, VoiceOver, Dynamic-type-like large text, native Table/NSTableView [UNVERIFIED, Apple docs not fetched] | Native | UniFFI "ready for production" but far from 1.0; Swift/Kotlin/Python/Ruby built in https://raw.githubusercontent.com/mozilla/uniffi-rs/main/README.md . **Cannot be built on Linux** (needs Xcode/Swift macOS SDK) [UNVERIFIED but well known]; needs a Mac in the loop for all UI work. |

### Packaging, signing, notarization, updates
- Apple Developer Program is $99/yr and includes Developer ID and notarization; free accounts cannot notarize. https://developer.apple.com/support/compare-memberships/ , https://v2.tauri.app/distribute/sign/macos/
- Tauri docs: Developer ID Application cert for outside-App-Store; notarization via App Store Connect API key or Apple ID + app-specific password; ad-hoc signing (`-`) is possible but users still must approve in Privacy & Security. https://v2.tauri.app/distribute/sign/macos/
- Gatekeeper workaround for an unsigned app: try to open, then System Settings > Privacy & Security > "Open Anyway" (available ~1 hour), enter password. Too fiddly for our user; do not ship unsigned. https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac
- Can signing/notarization be done from Linux? `rcodesign` (crate apple-codesign 0.29.0, last published 2024-11-29; repo apple-platform-rs pushed 2026-10-17) claims you can "sign, notarize, and release Apple software from anywhere you can get the Rust crate to compile", pure Rust. https://github.com/indygreg/apple-platform-rs/blob/main/apple-codesign/README.md , https://crates.io/crates/apple-codesign . Credentials for notarization (API key) not stated on that page [UNVERIFIED but App Store Connect API key is the documented route].
- Can Tauri *build* the macOS bundle on Linux? Tauri docs I read do not say it can; v1 guidance said meaningful cross-compilation isn't possible and recommends CI per platform. https://v1.tauri.app/v1/guides/building/cross-platform , https://v2.tauri.app/distribute/ (silent). Treat as no. Practical route: macOS CI runner (GitHub Actions macos, using tauri-action) or a Mac mini; develop and unit-test on Linux (Tauri runs on Linux with WebKitGTK, whose rendering/VoiceOver differ from macOS WKWebView, so final UI QA must happen on a Mac).
- Auto-update: Tauri updater plugin 2.14.1 (2026-10-28); signature check mandatory, static JSON on S3/GitHub works; lose the private key = cannot update existing installs; macOS gets `.app.tar.gz` + `.sig`. https://v2.tauri.app/plugin/updater/ . Alternative: Sparkle via `sparkle-updater` 0.2.0 crate (2026-11-27, 4.9k downloads, young) [UNVERIFIED maturity]; native Swift apps use Sparkle directly.

### Recommendation (UI)
Tauri 2 with a deliberately plain HTML UI (semantic `<table>` or well-tested ARIA grid, not hand-rolled canvas), because: Linux dev loop, native-WebView VoiceOver and text zoom, mature updater, active (2.13.0 two weeks ago). Mitigate the grid risk by paginating/windowing by month (hundreds of rows per view, real `<table>`, no virtualization recycling) rather than a 50k-row virtual scroller. If VoiceOver testing on a real Mac fails, fall back to SwiftUI shell + UniFFI core (the Rust core stays reusable if kept UI-agnostic). egui is the best pure-Rust fallback for accessibility but its look and inline-edit text handling for an elderly user is a weaker bet.

## 3. Storage and core libraries
- SQLite: rusqlite 0.44.0 (published 2026-12-10, 185M dl, repo pushed 2026-12-10) https://crates.io/crates/rusqlite ; sqlx 0.9.1 (2026-11-18; async, heavier than needed; repo path moved) https://crates.io/crates/sqlx . Pick rusqlite (sync, bundled SQLite) - single-file DB.
- Money: rust_decimal 1.43.0 (2026-09-02, repo 2026-12-03) https://crates.io/crates/rust_decimal ; store as integer minor units or TEXT decimal in SQLite (SQLite has no decimal type). rusty-money 0.5.1 exists for formatting. Securities with fractional shares need decimal with more than 2 places.
- Dates: jiff 1.1.1 (2026-12-09, BurntSushi) https://crates.io/crates/jiff ; chrono 0.4.45 (2026-06-04). Transactions are civil dates (no timezone) - jiff's `civil::Date` fits.
- OFX parsing Rust: `ofx-rs` 0.2.0 (2026-03-20, 5k dl) parser only, OFX 1.x/2.x, QFX not mentioned https://docs.rs/ofx-rs/latest/ofx_rs/ ; `ofxy` 0.2.0 (2025-09-15, 20k dl) [not inspected]; `ofx` crate 0.4.0 is OpenFX (graphics), not finance. All immature; plan a small in-house SGML/XML parser on quick-xml 0.42.0 (2026-08-22) or reuse ofxtools' behavior as spec/test oracle.
- OFX Python: ofxtools 1.2.0 (GPL-3.0-only; actively maintained). ofxparse 0.21 (MIT, last release 2021-05-31, repo last push 2024-04-26) https://pypi.org/pypi/ofxparse/json , https://github.com/jseutter/ofxparse . ofxclient 2.0.3 last 2017. libofx last push 2023-12-17 https://github.com/libofx/libofx . **Licence issue: bundling GPL-3 ofxtools in a distributed app obliges GPL for the whole app**; fine only if app is GPL or ofxtools used as a dev-time fixture generator. QIF: no crate/library evaluated [UNVERIFIED; likely hand-write, format is simple].
- Other Python: piecash 1.3.0 (2026-11-16, MIT) reads GnuCash SQLite - useful for migration tests https://pypi.org/pypi/piecash/json .
- Charts: plotters 0.3.7 (last release 2024-09-08) stale; charming 0.7.0 (2026-12-10) generates ECharts specs (fits a webview UI); egui_plot 0.39.0 for egui. With Tauri just use a JS chart lib in the webview [library choice UNVERIFIED].
- PDF export: printpdf 0.13.1 (2026-12-03), krilla 0.8.2 (2026-06-04), typst-pdf 0.15.1 / typst 0.15.1 (2026-07-17, templated reports, big dependency); genpdf last release 2021 (reject). Python: reportlab 5.1.3 (2026-12-01, BSD), weasyprint 70.0. Alternative: print HTML via the webview's print-to-PDF [UNVERIFIED in Tauri; WKWebView supports it natively in macOS].
- Encryption at rest (SQLCipher) not researched [UNVERIFIED]; FileVault covers most threat models for this user.

## 4. Distribution and support for one remote user
- Updates: Tauri updater with signed static JSON (above) from a cheap static host; user sees a big "Update available - install" dialog; keep the minisign-style updater private key backed up offline.
- Backups: Time Machine copying a live SQLite file can capture a torn copy; SQLite docs list the safe options (`VACUUM INTO`, backup API, `sqlite3_rsync`) and warn that copies lacking the -wal/-journal are corrupt. https://www.sqlite.org/howtocorrupt.html . Design: app writes a consistent snapshot (`VACUUM INTO ~/Documents/<App>/Backups/auto-YYYY-MM-DD.db`) on quit and daily, rotated; Time Machine then backs up closed snapshots. Also provide "Export everything" (CSV/QIF) as an exit ramp.
- Remote support: macOS Screen Sharing / FaceTime screen share, or a tool like Tailscale + Screen Sharing, or AnyDesk/TeamViewer [all UNVERIFIED, no sources fetched]. Include an in-app "Create support bundle" (logs + redacted DB schema) button.
- Crash reporting: `sentry` crate 0.49.6 (2026-11-16) https://crates.io/crates/sentry ; `minidump-writer` 0.14.1 (2026-12-10). Privacy for finance data matters: send nothing automatic; prefer a local crash log the user emails (opt-in). Sentry self-hosting/DSN privacy settings [UNVERIFIED].
- Apple account: $99/yr must stay renewed or new notarization stops (already-notarized builds keep running) [UNVERIFIED].

## Recommended stack
1. Core: Rust workspace crate `core` (UI-agnostic: rusqlite, rust_decimal, jiff, own OFX/QFX/CSV importers, snapshot backup) with a thin command layer. Keeps the SwiftUI fallback open.
2. Shell/UI: Tauri 2 + plain-HTML register (month-windowed real tables, large-text setting, keyboard-first). VoiceOver verification on a real Mac before committing.
3. Data in (priority): (i) Web Connect/CSV drag-drop with dedupe; (ii) SimpleFIN Bridge optional $15/yr, token held on the user's machine, daily pull; (iii) Direct Connect only as a per-bank opt-in module for banks verified working, not default; skip Plaid for v1.
4. Prices: Tiingo free key (user-owned) + manual entry.
5. Release: macOS CI runner or borrowed Mac for build; Developer ID ($99/yr) + notarization; Tauri updater; rcodesign as a possible Linux-side signing route to test.
6. Python only for dev tooling (ofxtools as a test oracle/fixture generator, piecash migration tests), not shipped, avoiding GPL.

## Risks
- Aggregator/bank churn: Direct Connect is disappearing (BoA, Fidelity, Amex); a single connectivity path will break. Mitigation: CSV/QFX import must stand alone.
- Impersonating Quicken (APPID spoofing) is legally/ToS-unclear and credentials handling raises liability [UNVERIFIED legal].
- VoiceOver + grid in WKWebView has open WebKit bugs; may force SwiftUI rewrite of the UI layer.
- Cannot build/test macOS UI on Linux: need a Mac (CI or hardware) from week one; Linux WebKitGTK is not a faithful proxy.
- Signing: Apple account lapse, updater private-key loss (permanently blocks updates), notarization from Linux not proven here.
- GPL-3 ofxtools cannot be bundled in a closed app; Rust OFX crates are immature (tiny download counts).
- 1033 outcome uncertain (NPRM at OIRA since Aug 2026); fee changes could raise aggregator costs.
- Price-source terms: Yahoo unofficial and personal-use-only; Alpha Vantage 25/day; Tiingo "internal use only".
- SimpleFIN coverage and investment-account support unverified; price quoted inconsistently ($15/yr vs per-bank).
- SQLite corruption via naive Time Machine copies of a live DB unless snapshots are used.
