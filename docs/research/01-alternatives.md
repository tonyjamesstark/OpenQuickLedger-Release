# Quicken 2017 for Mac: what broke, and the alternatives

Researched 2026-12-10. Method: web search plus fetches of vendor pages. Quicken's own site (quicken.com/support, product pages) and the Quicken community forum returned 403 or a login redirect to the fetcher. Quicken claims below therefore rest on search-result excerpts of those pages, and are tagged **[excerpt]** (seen only as a search snippet, page not read) or **[unverified]**. Everything else was read on the cited page.

## 1. What broke for Quicken 2017 for Mac

### 1.1 Facts

| Item | Finding | Source | Status |
|---|---|---|---|
| Sunset date | Quicken 2017 (US Windows and Mac) discontinued **April 30, 2020**. Online services (transaction download, online bill pay) end; no further updates or security patches. | https://www.quicken.com/node/2821 , https://quicken.com/discontinuation | [excerpt] |
| Possible COVID extension | A Quicken staffer said COVID might affect the date and passed it to leadership. No confirmation the date moved. | https://community.quicken.com/discussion/comment/20077849/ | [excerpt]; unverified |
| After sunset | Software keeps running. Per a Quicken FAQ quoted in a forum: app "goes into manual mode (Deluxe and above)" or read-only (Starter). | https://talk.tidbits.com/t/quicken-2017-eol/11001 | read (forum quoting Quicken) |
| Mobile app | Reported to end the same day. | https://community.quicken.com/discussion/7872385/need-to-upgrade-from-q-for-mac-2017 (search listing) | unverified (forum comment) |
| 64-bit? | Yes. A user ran "the 64-bit Quicken 2017" on Catalina (10.15), which dropped 32-bit apps. | https://talk.tidbits.com/t/quicken-2017-eol/11001 | read, user claim |
| Intel-only | Yes. A 2017 build predates Apple Silicon; runs on M-series only through Rosetta 2. Quicken's subscription versions have been Apple Silicon native since 2020; older versions not updated. | https://community.quicken.com/discussion/7973278/update-version-of-quicken-mac-2015-from-intel-to-apple-silicon-processors | [excerpt] |
| Sonoma | Quicken says 2017 is unsupported and untested on new OSes, but had seen no Sonoma problem reports. One user reports 4.8.6 fine on M1 + Sonoma 14.7.3. | https://community.quicken.com/discussion/comment/20387941 | [excerpt] |
| Sequoia | Anecdotal reports that it works. One forum reply claims Sequoia lacks 32-bit support (irrelevant if the app is 64-bit). No official statement found. | https://www.mac-forums.com/threads/quicken-2017-compatible-with-sequoia-upgrade.379231/ (read: only a reply about Sonoma, citing RoaringApps "works fine on Apple Silicon") | unverified for Sequoia |
| macOS 26 Tahoe | **No confirmed report found.** Apple Community thread asking exactly this had no confirmed answer. CodeWeavers lists a Windows build of Quicken 2017 under CrossOver (irrelevant to the Mac app). | https://discussions-cn-prz.apple.com/thread/256149548 (fetch failed 502; from search excerpt) | unverified |
| Rosetta 2 | Apple: full Rosetta kept "through macOS 27"; in macOS 28 only "a subset of Rosetta functionality aimed at supporting older unmaintained gaming titles". Tahoe 26.4 warns about apps that will stop working. | https://www.macrumors.com/2025/06/10/apple-to-phase-out-rosetta-2/ ; https://www.macrumors.com/2026/02/16/macos-tahoe-26-4-rosetta-2-warnings | read / headline |
| macOS 27 | Shipped (named "Golden Gate"); an install may or may not remove Rosetta (sources conflict). | https://www.mactrast.com/2026/10/uograding-to-macos-27-no-longer-removes-rosetta-from-your-mac/ ; https://www.macrumors.com/2026/09/24/macos-golden-gate-features-removed/ | [excerpt] |
| Data-file lockout | **None found.** A 2017 file still opens in the original 2017 app. | https://community.quicken.com/discussion/comment/20066072 (via search summary) | [excerpt]; unverified |

### 1.2 Reading of the situation

- "Incompatible" most likely means one of: (a) bank downloads stopped on 2020-04-30, (b) macOS warns the app is not optimized or will stop working, or (c) the user is on a new Mac. Nothing found shows the 2017 file format is locked.
- Hard deadline: **macOS 28 (expected fall 2027, not confirmed by Apple in what I read) will no longer run Intel-only apps like Quicken 2017** other than legacy games. Until then, Quicken 2017 should keep launching on Apple Silicon via Rosetta, with no support. Tahoe behavior is untested in sources found. **Test on the user's actual Mac.**
- Quicken's own file is a Core Data SQLite database inside a `.quicken` bundle (see 2.3), so the data is recoverable even if the app dies.

### 1.3 Minimum upgrade path

| Option | Facts | Source |
|---|---|---|
| Quicken Classic for Mac (subscription) | Quicken's support page: install the subscription release, File > New, "Start from a Quicken for Mac 2015, 2016, or 2017 file". Back up first and check balances after. Conversion is one-way into a new file. Original 2017 file and app untouched. | https://www.quicken.com/support/converting-your-data-quicken-mac (excerpt) |
| Price | Subscription only, no one-time purchase. Retail first-year prices seen: Starter about $48-54, Deluxe about $57-76, Premier about $60-96 (Walmart/Staples listings, promotional). Banktivity's comparison page lists Quicken Classic Mac "From $77.88". Renewal prices are higher. **No quicken.com price page could be read.** | https://www.walmart.com/ip/5089315318 ; https://www.banktivity.com/content/alternatives/quicken-alternative/ ; https://machow2.com/quicken-mac-review/ |
| Simplifi | Web, iOS, Android only (no Mac app). Page shows "$3.99/month" and "$6.99 billed annually", ambiguous which is which. Investment tracking exists. Page does not say it imports Quicken Mac files. | https://www.quicken.com/products/simplifi (read) |
| Cheaper trick | A Quicken forum thread says an unused old-style converted file can be read after subscription lapses (Deluxe+ "manual mode", Starter read-only) | https://talk.tidbits.com/t/quicken-2017-eol/11001 |

Caveats on conversion: forum reports of failures ("persistent store migration" error) and securities not carrying over from 2007 files (https://community.quicken.com/discussion/7883606/upgrading-from-2007-to-2017-and-securities-dont-transfer, excerpt). Custom reports are not converted (older FAQ, https://community.quicken.com/discussion/comment/17301477, excerpt).

## 2. Existing alternatives

### 2.1 Can anything read the .quicken file directly?

**No product found does, other than Quicken itself.** Quicken's own help page lists only Quicken Essentials, Quicken Mac 2007, Windows QDF and QIF from other apps as sources for the *current* subscription release (https://info.quicken.com/mac/getting-started, read) while its support page adds 2015-2017 (excerpt). Others see only exports.

Export formats from Quicken 2017 Mac (per Quicken community, https://community.quicken.com/discussion/7963812/quicken-2017-on-a-mac-no-longer-has-qif-as-an-export-option, excerpt):

- **QIF: not available** (Mac has had none since 2007; a Quicken moderator says so).
- **QMTF** (QIF-like text), **QXF** (binary Quicken transfer, Quicken-to-Quicken), **CSV** (register only).
- Moneydance advice: rename QMTF to .QIF and import; "QMTF files do not support all account types fully", **investments do not transfer correctly**; for 15/16 a single export cannot include all accounts, so per-account export is the workaround. Source: https://infinitekind.tenderapp.com/kb/importing-data-from-other-programs/importing-from-quicken-1516-for-mac (read); https://infinitekind.tenderapp.com/discussions/switching-from-another-personal-finance-program/4624-importing-from-qouicken2017-for-mac (read: a 2017 file is `.quicken2017`; the only reply is a workaround, no staff confirmation).
- GnuCash user, Quicken 2015 Mac: QXF not recognized, renamed QMTF not recognized, CSV has no account structure; options were awk-convert CSV, repair QMTF, or query the SQLite directly (https://lists.gnucash.org/pipermail/gnucash-user/2018-June/077716.html, read, no replies).
- Banktivity says it imports Quicken Mac as QMTF and Windows as QIF (https://www.banktivity.com/content/alternatives/quicken-alternative/, read).

### 2.2 Comparison

"Direct" = reads the Quicken 2017 file. None do. "Via" is the realistic route.

| Product | Price / licence | macOS | Maintenance | Quicken Mac 2015-17 import | Online banking | Investments | Old-user fit |
|---|---|---|---|---|---|---|---|
| **Quicken Classic Mac** | Subscription only, see 1.3 | Native Apple Silicon (since 2020) | Active (release notes https://www.quicken.com/node/23821 [excerpt], v9.x seen in 2026) | **Direct convert of 2015/16/17 file** (full fidelity unmeasured) | Aggregator + Direct Connect/QFX | Full | Best, same UX |
| **Quicken Simplifi** | Subscription, about $4-7/mo (ambiguous) | Web/iOS/Android only, no Mac app | Active | Not stated | Aggregator | Basic performance tracking | Poor (budgeting-style UI, no register) |
| **Banktivity** | Subscription $6.99/$8.99/$10.99 per month billed annually (Bronze/Silver/Gold); all plans 30-day trial. Older v7 was one-time $69.99 (https://moneywise.com/managing-money/budgeting/banktivity, excerpt) | Native Mac, iOS | Active, v10 current (https://www.banktivity.com/upgrading.php, excerpt) | Via QMTF (Mac). Quicken's help says Banktivity import into Quicken loses stock splits, price history. Reverse direction fidelity unmeasured | Bank connections in all plans | Prices need Silver; yes | Good: register-style, Mac-native |
| **Moneydance** | One-time about $65-70 (Capterra https://www.capterra.com/p/241645/Moneydance/ , App Store $69.99 https://apps.apple.com/app/id538911179), includes minor updates and next major release [excerpt]; 90-day refund | macOS, Windows, Linux, iOS, Android; Universal build | 2026 version in alpha as of May 2026 (https://infinitekind.tenderapp.com/discussions/general-questions/339851-moneydance-update, excerpt) | Via QMTF-as-QIF; investments poor; reminders lost (QIF has none) | Direct Connect + Web Connect, hundreds of institutions (https://moneydance.com read) | Stocks, bonds, splits, cost basis | Good, register-style |
| **GnuCash** | Free, GPL | Apple Silicon macOS 11+, Intel 10.13+ (https://www.gnucash.org/ read) | 5.17 on 2026-09-27 (https://www.gnucash.org/news.phtml, read) | Needs QIF; Mac 2015+ has none; QMTF not recognized (list post above). Investment lots OK within GnuCash | OFX, HBCI; QFX import. Few US banks offer Direct Connect today (unverified) | Yes, lots, online quotes | Poor for non-technical user (double-entry) |
| **KMyMoney** | Free, GPL (unverified on page) | macOS only via KDE CI DMG, Homebrew (experimental) (https://kmymoney.org/download.html, read) | Release date not read | QIF | OFX | Yes | Poor on Mac (packaging) |
| **HomeBank** | Free, GPL | Mac via third-party builds (unverified) | Page fetch failed | QIF / OFX / QFX / CSV (unverified) | File import only | Weak | Fair; simple |
| **MoneyWiz** | Subscription; Standard $29.99/yr, Premium $59.99/yr; no lifetime listed (https://www.wiz.money/pricing, read) | Mac, iOS, iPadOS | Active | CSV, QIF, OFX, QFX, MT940 (https://www.wiz.money/, read) | Premium via aggregators | Yes | Modern UI, less register-centric |
| **MoneyMoney** | 79.99 EUR (Basic) / 99.99 EUR (Pro) per year (https://moneymoney.app/ read) | macOS 12 to 27.2, Mac only | Active | CSV, QIF, OFX, QFX, CAMT, MT940 | FinTS/HBCI + PSD2, European banks (US coverage unclear) | Securities depots | Wrong market (EU banks) |
| **iFinance 5** | One-time Mac App Store, price disputed ($19.99-39.99), bank retrieval is paid add-on (https://mac.filehorse.com/download-ifinance-5, excerpt) | macOS, iOS, iPadOS | v5.5.12, adopts macOS 26 UI (https://www.syniumsoftware.com/ifinance/whats-new, read) | CSV, OFX, QIF, MT940 (excerpt) | Add-on | Limited | Simple, not Quicken-like |
| **Jumsoft Money** | Not found | Not found | **Unverified**; no current info | Exports QIF (v4.7) per Moneydance thread | n/a | n/a | n/a |
| **Chronicle** | Bill tracker, $14.99/mo on Setapp (https://setapp.com/apps/chronicle) | macOS 11+ | v14.9.3 | n/a | none | none | Not a Quicken replacement |
| **Actual Budget** | Free, open source; donations; self-host sync or PikaPods | Web app / Electron | Active | QIF, OFX, QFX, CSV imports (https://actualbudget.org/ read) | GoCardless (EU/UK), SimpleFIN (US/CA) | **No mention** | Envelope budgeting; wrong model |
| **Firefly III** | Free, AGPL-3.0, self-hosted; "a bit tech-savvy" (https://github.com/firefly-iii/firefly-iii read via search page) | Web | Not read | CSV importer | Via import tools | No | Wrong model |
| **Beancount + Fava** | Free, GPLv2 / MIT; plain-text double-entry (https://github.com/beancount/beancount, https://github.com/beancount/fava read) | CLI + web | v3 stable since June 2024 | Custom importers you write | None | Yes (commodity lots) | Unsuitable for this user |

Other Mac apps surfaced by search (not researched): CheckBook Pro, SEE Finance 2, Moneyspire (free with IAP, "can import Quicken"), Debit & Credit, GreenBooks (https://alternativeto.net/software/chronicle/). Moneyspire and CheckBook Pro claim Quicken import; **untested**, treat as leads.

### 2.3 Open-source readers for the Quicken Mac SQLite format

| Project | What it does | Source |
|---|---|---|
| dweekly/quicken-mac-mcp | MIT. **Read-only** MCP server, CLI (`qmac`) and a Python exporter to CSV. Tested against Quicken 9.3.1 (subscription), 8.5 layout covered by fixtures. Docs the Core Data schema: 84 entities; `ZACCOUNT`, `ZTRANSACTION`, `ZCASHFLOWTRANSACTIONENTRY` (splits), `ZTAG` (categories), `ZUSERPAYEE`; dates in Core Data epoch (2001-01-01). Not tested against 2015-2017 files. | https://github.com/dweekly/quicken-mac-mcp (read) |
| qquery (PyPI) | "Interface to Quicken For Mac database". Page failed to load; capabilities **unverified**. | https://pypi.org/project/qquery/ |
| QIF/OFX exporter for `.quicken` | **None found.** | search above |

Implication: nobody has published a complete converter from `.quicken` to QIF, Ledger or GnuCash. Core Data schema docs exist (the repo above) for the newer format; whether the 2017 file shares that layout is unknown. Check by opening a real 2017 file.

## 3. Recommendation

### 3.1 Ranking (keep the Quicken 2017-style workflow, all old data, minimal cost, minimal learning)

| Rank | Option | Why | Cost | Gaps |
|---|---|---|---|---|
| 1 (zero cost, short term) | **Keep Quicken 2017, banking by manual entry or QFX import** | Data intact, identical UX. Web Connect (QFX) import for 2017 after 2020: forum thread exists (https://community.quicken.com/discussion/comment/20061315, login-gated, unverified) | $0 | Dies at macOS 28 (fall 2027 expected) or any earlier change. No support |
| 2 (best full-fidelity) | **Quicken Classic for Mac, subscription** | Only product that converts the 2015-2017 file directly; native Apple Silicon; same UX | Roughly $50-100 per year first year, higher after | Subscription forever; elderly user may need no online features; need to confirm what lapses to read-only |
| 3 | **Banktivity** | Closest register-style Mac app; imports Mac Quicken via QMTF | $84-132 per year | QMTF loses investment fidelity; subscription too, so little saving over rank 2 |
| 4 | **Moneydance** | One-time price about $65-70, cross-platform, Direct Connect | about $65-70 once | Same QMTF limits; investments do not transfer; reminders lost |
| 5 | GnuCash | Free, maintained, strong accounting | $0 | No usable import from 2017 file; double-entry learning curve |
| Not suited | MoneyMoney, Actual, Firefly III, Beancount | Wrong market or model | | |

### 3.2 Gaps that would justify building our own

1. **No tool reads Quicken 2015-2017 data natively except Quicken.** The path out is QMTF, which is lossy for investments, and QIF no longer exists on Mac. A direct `.quicken` SQLite reader plus exporter (QIF/Ledger/GnuCash/own app) does not exist. This is the single concrete gap, and it is a converter, not a whole app.
2. **No cheap, one-time-purchase, Mac-native, register-style product** with direct file import. Moneydance is closest, but its import is lossy.
3. **Preservation of reconciled status, memos, tags, scheduled transactions, lots** through any non-Quicken route is unverified for every product. Nobody published a fidelity comparison.
4. If the user is retired and wants no subscription, Quicken Classic is not it. If a few hundred dollars of lifetime cost is acceptable, Classic is the zero-engineering answer.

### 3.3 Suggested next steps (not done)

1. Open the user's real `.quicken` bundle with `sqlite3` (read-only copy) and compare the table layout with quicken-mac-mcp's schema doc.
2. Test Quicken 2017 on his actual macOS version. Note exact macOS and CPU.
3. In a trial of Quicken Classic, convert a copy and compare balances. Try a one-month sub, then check what degrades on lapse.
4. Decide: a one-time converter into Moneydance or GnuCash (small) beats a whole new app (large).
