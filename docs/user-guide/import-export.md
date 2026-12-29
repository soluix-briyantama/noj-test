# Import & Export (E11 & Two-Way Web Migration)

noj-test supports 4-step two-way migration with **Katalon Studio**, **Selenium IDE (`.side`)**, and **Selenium WebDriver (Python / Java)**, plus workspace `.zip` backup and lossy code snippet export. Every import checks per-file conflicts across `tests/`, `elements/`, `suites/`, `environments/`, and `data/` before overwriting.

## Step 1 — Katalon Studio Project Folder & Script Import

Open **Import & Export → Katalon** and choose either **Project folder** or **Single script**:

- **Project folder**: walks `Object Repository/**/*.rs`, `Profiles/*.glbl`, `Test Cases/**/*.tc`, `Scripts/**/Script1.groovy`, `Test Suites/**/*.ts`, and `Data Files/*`.
  - `.rs` Object Repository XML files are converted into `elements/<file>.yml` with ordered XPath/CSS/attribute locators, and `findTestObject(...)` calls in Groovy scripts resolve to real element references (no placeholder CSS selectors).
  - `.glbl` Profiles become `environments/<name>.yml`. Password/token/secret variables and encrypted values are moved to `secrets` (never stored as plaintext in `variables`) with an import warning.
  - `.ts` Test Suites map `<testCaseId>` links to imported `tests/<slug>.yml` files in `suites/<name>.yml`.
  - Local variables (`def el = findTestObject(...)`, `new TestObject().addProperty(...)`) are resolved inline; control-flow blocks (`for`, `while`, `if`, `try`) and unsupported `WebUI.*` calls are reported in the unmapped table with 1-based line numbers.
- **Single script**: paste a single Katalon Groovy script (`WebUI.<keyword>(...)`) for quick best-effort import.

| Katalon `WebUI.*` Keyword | noj-test Action |
|---|---|
| `navigateToUrl` | `navigate` |
| `click` | `click` |
| `doubleClick` | `doubleClick` |
| `rightClick` | `rightClick` |
| `setText` | `type` |
| `setEncryptedText` | `type` with `{{secret_placeholder}}` (bind secret in noj-test Secrets) |
| `selectOptionByLabel` / `selectOptionByValue` | `selectOption` |
| `check` / `uncheck` | `check` / `uncheck` |
| `sendKeys` | `pressKey` |
| `verifyElementPresent` / `verifyElementNotPresent` | `assert` (`exists` / `notExists`) |
| `verifyElementVisible` | `assert` (`visible`) |
| `verifyElementText` | `assert` (`textEquals`) |
| `waitForElementVisible` | `waitFor` (`element`) |
| `delay` | `waitFor` (`time`) |
| `scrollToElement` | `scrollTo` |
| `uploadFile` | `uploadFile` |
| `switchToFrame` | `switchFrame` |
| `switchToWindowIndex` | `switchTab` |

## Step 2 — Katalon Studio Project Folder Export

From **Import & Export → Katalon → Export to Katalon folder…**, export the current workspace into a Katalon Studio project folder:

- Generates `<project>.prj`, `Object Repository/<file>/<name>.rs`, `Test Cases/<slug>.tc`, `Scripts/<slug>/Script1.groovy`, `Test Suites/<name>.ts`, and `Profiles/<name>.glbl`.
- Secret values are **never** exported; secret placeholders emit `WebUI.setEncryptedText` with a placeholder comment and warning.
- Unconvertible noj-test steps (`script`, `widget`, `captcha-gate`, etc.) are listed in the **Skipped steps** report.

## Step 3 — Selenium IDE (`.side`) Two-Way Import & Export

Open **Import & Export → Selenium IDE (.side)**:

- **Import**: choose a `.side` file or paste `.side` JSON. noj-test previews mapped tests and suites, lists unmapped commands with index and reason, and requires per-file overwrite confirmation on conflicts.
- **Export**: click **Export workspace (.side)…** to write a Selenium IDE `.side` v2.0 JSON file containing all workspace tests, multi-locator targets, and suites. Lossy or unsupported steps (`widget`, `script`, `captcha-gate`, `optional`, `when`) are reported in the skipped-steps table.

## Step 4 — Selenium WebDriver Code Import (Python / Java)

Open **Import & Export → Selenium Code**, select **Python (WebDriver)** or **Java (WebDriver)**, and pick a `.py`/`.java` file or paste source code:

- Recognizes `driver.get`, `find_element(By.*, ...)` / `findElement(By.*(...))` (chained or via local variable), `.click()`, `.double_click()` / `.doubleClick()`, `.context_click()`, `.send_keys()` / `.sendKeys()`, `.clear()`, `Select(...)`, `WebDriverWait`, `time.sleep` / `Thread.sleep`, frame switching, and assertions.
- Password-like inputs automatically replace string literals with `{{password}}` and emit a warning.
- Every unrecognized executable line is reported in the unmapped table with its 1-based `<name>:<line>` location.

## Lossy Code Snippet Export

From the Test Editor header, export any individual test to **Playwright TypeScript** or **Selenium Python**.
Snippet export is explicitly **lossy**: a disclaimer header is included and any noj-test-specific steps (`widget`, `script`, `pause`) are listed in the skipped-steps report.

## Workspace Zip Export & Import

- **Export Zip** archives `noj-test.workspace.yml` plus `tests/`, `elements/`, `suites/`, `environments/`, `data/`, and `baselines/`.
- `.noj-test/` (SQLite history, artifacts, drafts) and secret values are **never** exported.
- **Import Zip** rejects path traversal (`..`), absolute paths, `.noj-test/` entries, and archives exceeding 100 MiB uncompressed or 5,000 files, and requires explicit per-file overwrite confirmation for any conflicting paths.
