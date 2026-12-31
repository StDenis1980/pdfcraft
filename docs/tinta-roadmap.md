# Tinta PDF — Tinta Office roadmap

> **Status:** 2026-12-21 · approved by the owner (Denys) · **Revision history:** 2026-10-27 created; 2026-10-27 synced with upstream (#13), Help › Report a problem and issue forms added; government forms harness (#15); OCR in 12 more languages; 2026-10-28 timestamp servers (#17), Windows root trust; OCR tested on phone photos, column split and confidence filter; 2026-10-30 Catalan textbook photos, sideways pages read upright; Ukrainian photos, text found in tiles; Spanish contract photos, tile repeats and slanted lines fixed; Ukrainian і/ї/є corrected with a word list; photographed sheets read straightened; 2026-11-01 columns side by side read one after the other; lines under a light stamp read; Spanish i/l corrected with a word list; upside-down pages read; small print, light headings and camera edges on flyers checked; 2026-11-02 signing with a timestamp no longer freezes the window; signing item closed; 2026-11-03 Flatpak bundle manifest under the Tinta id; PDFs created from Word, Excel and PowerPoint files through Texto, Calculo and Presenta; 2026-11-03 plan revision 2 (owner-approved): Preview 3 and a closed beta first, stage gates, next steps per stage; 2026-11-03 owner decisions recorded: Preview 3 on 12 November, Certum signing from January, beta sign-up form on tintaoffice.com/beta; 2026-11-12 agent permissions for Vilna OS: risk per command, `--allow-commands`, repeated roots, name snapshots.

Tinta PDF is the Tinta Office build of PdfCraft and replaces Acrobat Pro. Upstream keeps the
feature-parity roadmap ([ROADMAP.md](../ROADMAP.md), [roadmap.md](roadmap.md),
[gaps.md](gaps.md)); this page lists only what the fork does and which upstream gaps matter most
for users in Spain and Ukraine. It is a fork-only file, so upstream syncs never conflict on it.

## Where it stands (2026-10-27)

Ready for real work ≈ 50% (essentials user ≈ 66%, upstream estimate); 203 commits behind
upstream. Viewing, comments, pages, forms and protection are at 65–70%. Missing for Spain: OCR
now reads Spanish, Catalan, Galician, Basque, Ukrainian and 8 other languages, English among them (13 in all; PaddleOCR models, fork), tested on phone photos of Spanish flyers and a Catalan textbook; there is no DNIe / smart-card signing.

## Priorities

| # | Task | Where | Stage |
|---|---|---|---|
| 1 | Signing with an FNMT certificate from the Windows store: test with a real certificate that Acrobat Reader, AutoFirma and VALIDe accept the signature; add a timestamp (TSA). **Checked 2026-10-28:** an ACCV certificate signature is valid in VALIDe and Acrobat; timestamps from ACCV, DigiCert and FreeTSA work (`tsa` on `sign_document`, `sign_timestamp`); Tinta trusts the Windows root store so it shows such signatures as valid itself. the Sign dialog has a Timestamp option (ACCV server by default). AutoFirma 1.9 accepts the signature (B-B valid; with a timestamp it sends the user on to VALIDe, as it does for any B-T signature). Since 2026-11-02 the timestamp server is asked away from the window, which no longer freezes for up to 30 seconds; a document edited meanwhile keeps its edits and is not saved signed. **Done 2026-11-02:** the owner closed this item; an FNMT certificate is not planned, since his ACCV one is of the same level | upstream + fork | 1 ✓ |
| 2 | OCR in Spanish, Catalan and Ukrainian (upstream gap 7). **Done in the fork:** PaddleOCR PP-OCRv5 Latin + Cyrillic models, 17 languages, Unicode text layer. **Tested 2026-10-28 on four phone photos of Spanish flyers:** body text and accents read almost perfectly. Fixed then: words of different columns or table cells on one line ran together (now read apart, with the gaps read too for words the detector missed), and pictures were read as junk words (now dropped below a 0.7 confidence). **Tested 2026-10-30 on three phone photos of a Catalan textbook:** Catalan letters (à è é í ò ó ú ç l·l) read correctly. Fixed then: pages photographed sideways read nothing (now read turned upright when most word boxes stand up; 1 → 484 and 2 → 620 words), and words split where the detector missed a few letters (columns are now split only at gaps of 3+ line heights). **Tested 2026-10-30 on eleven phone photos of Ukrainian documents and a children's book:** the detection model shrinks any image to 600 × 800, so on a page photographed whole the small print was lost; a larger image is now also searched in tiles of 1200 × 1600 (reading is 2–4× slower). **Tested 2026-10-30 on three phone photos of a Spanish electricity contract:** the tiles had read lines twice where a box of the whole image crossed the tiles' boxes, so the earlier count (40–170% more words) was mostly repeats, and a page of three dense columns photographed at a slant lost almost all its text (250 → 18 words), because a slanted line's box held the lines above and below. Fixed: a whole-image box that crosses the tiles' boxes is dropped, and a slanted line is read in pieces that stay level. On all 25 test photos, 19% more words than before the tiles, without repeats (the contract's column page 250 → 459, the densest Ukrainian page 34 → 212). A sheet photographed lying on a table, at an angle or in a shadow, is now also read straightened (the edges and warp of Enhance ▸ Camera image, the page itself unchanged) and the reading with more text kept: the contract's letter page in a shadow 7 → 221 words, no photo reads less. A short word read unsurely between sure ones ("і", "y") is kept again, and a line that barely climbs is read level again (both lost on a clean scan since #22 and #26). Fixed then too: the Cyrillic model reads і/ї/є as и/і/е most of the time; a word it reads that is not Ukrainian is now corrected when exactly one swap of и/і/ї, е/є or an added і makes it a word of the LibreOffice Ukrainian dictionary (MPL-1.1, fetched with the OCR models; the letter і read twice as often on the Ukrainian photos), and Latin look-alikes in a word with Cyrillic letters are written in Cyrillic. Columns of text side by side (a contract in Ukrainian and Russian, a two-column textbook page) are now found by a gutter that stays open line after line and read one column after the other; before, lines ran across the page from one column into the next, and a narrow gutter mixed the words of both. Lines under a stamp in light ink across the text (DUPLICADO, COPIA) were lost, because the detector took the stamp and the lines for one block; such a page is now also read with only its dark ink (a 70% grey DUPLICADO over two lines: 34 → 45 of 45 words; the phone photos unchanged, no slower). Spanish words with i and l confused in small print ("Preclo", "camblos", "disponiblidad") are corrected against the LibreOffice Spanish dictionary (offered under MPL-1.1 too): on the four flyers 6 of 6 such words put right and no right word changed; the Catalan dictionary is GPL/LGPL only, so Catalan has none yet. Pages photographed upside down are now read turned half way (a Catalan textbook page 18 → 631 words, a flyer 0 → 150; upright photos unchanged, no slower). The Catalan word list (allowed under LGPL for fetched files, 2026-11-01) is not used: on the textbook pages 3 of its 7 corrections were wrong, since Catalan l/ll and i/l make one-letter changes ambiguous. Shadows and uneven light need no fix: a page dimmed to 15% under a shadow still reads whole. Light text on a dark band (14–24 pt, white on 10% and 50% grey) reads whole, so it needs no fix either. Checked 2026-11-01 and left as is: small letter-spaced capitals and white text in a coloured circle on the flyers are found only in a close crop, but finer detection tiles (900 × 1200) read just 0.7% more words for 20% more time, and reading the photo at its full resolution reads fewer words than at 300 dpi. Still weak: stamps in colour or dark ink over text and guilloche backgrounds, i/l confusions in small print, lines cut at the spine of a book spread, and Enhance ▸ Camera image on a white sheet lying on a light striped table: its edge finder takes the picture printed on the sheet (or a stripe of the table) for the sheet's edge, because white paper and light wood barely differ in brightness (3 of the 4 flyer photos; the textbook photos on a dark cloth are found right). OCR is not hurt, since it keeps the reading with more text, but the user has to place the corners; a lower edge threshold and a warmth channel were tried and made another photo worse. Next: Ukrainian samples, offer upstream | fork → upstream | 1–2 |
| 3 | Government forms: a set of public AEAT, Seguridad Social and DGT forms — fill, save, print; bugs found go upstream. **Harness done** (`crates/automation/tests/tinta_gov_forms.rs`, forms kept outside the repo in `PDFCRAFT_GOV_FORMS_DIR`); 8 forms, no engine bug found yet | our tests, fixes upstream | 1 |
| 4 | Create PDF from .docx/.xlsx/.pptx and Word export that keeps layout (upstream rank 0, #773); in the suite this can go through Texto/Calculo/Presenta. **Create PDF done 2026-11-03:** File ▸ Open, drag and drop, `pdfcraft-cli`/automation (`doc_create` from `office`) hand Word (.docx .docm .dotx .dotm .doc .dot .odt .rtf), Excel (.xlsx .xlsm .xltx .xltm .xls .xlt .xlsb .ods) and PowerPoint (.pptx .potx .ppsx) files to the suite app that reads them (`wordcraft-cli`, `gridcraft-cli`, `deckcraft-cli convert`), found by `TINTA_TEXTO_CLI`/`TINTA_CALCULO_CLI`/`TINTA_PRESENTA_CLI`, beside Tinta PDF, in its own app folder or on PATH; a copy is converted in a temp folder, stopped after 120 s, and a missing app is named with where to get it. Checked with real Texto/Calculo/Presenta builds on Spanish and Ukrainian files (letter with table, sheet, two slides: text, ñ, ї/є/ґ and € intact, 0.3 s together). Installed on the owner's PC as 0.17.0 and checked there with the installed Texto and Calculo (2026-11-03). **Combine and batch with Office files done 2026-11-03:** Combine, Insert pages, Create PDF from multiple files and batch processing (and `doc_combine`, `doc_create_multiple`, `doc_batch` convert) take the same files through one converter the app registers with the engine; checked with the real apps (a letter, a sheet and two slides combined into one PDF; a folder converted). An Office file is converted in the window while it waits (usually under a second). Still to do: Word export that keeps layout | upstream + suite integration | 2 |
| 5 | DNIe and cards (PKCS #11), online revocation (LTV), the eIDAS trusted list | upstream (M9) | 2 |
| 6 | Editing existing text (≈ 30% today) | upstream (M7) | 2–3 |
| 7 | PDF/A for archiving and filing with courts and administrations | upstream (M11) | 3 |

Not ours: the own renderer and fidelity harness, accessibility and Preflight are large upstream
work; we report files that render wrongly.

## Plan revision 2 (2026-11-03, approved by the owner)

Since 2026-10-27 the suite shipped more than stage 1 planned, but no new build has reached people:
the last releases are from 2026-10-26/27. So November is about delivery, not new features.

Suite priorities for November (stage 1), in order:

1. **Preview 3 for all five apps on 12 November**, after the 9 November upstream sync: Windows MSI
   and portable, Linux .deb, AppImage and .flatpak, the extra dictionary pack as its own file,
   release notes in es/uk/en, the site's Download section; every installer smoke-tested on the
   owner's PC first.
2. **Closed beta in Spain** from Preview 3: a sign-up form on tintaoffice.com/beta and a guide
   for testers at /beta/testers/ (what to check, how to report), 20–50 autónomos and 1–2 gestorías, Ukrainians in Spain
   as testers; weekly triage of error reports and issues.
3. **Tinta Presenta catches up** (it has barely moved since 2026-10-27): #74, a .pptx test set, #70/#77.
4. **Tinta Correo finishes M5**: calendar and contacts from .pst, export, the Outlook migration guide.
5. **Translation review**: Ukrainian by the owner, Spanish by the first testers, ca/gl/eu through
   Softcatalà and Proxecto Trasno.
6. **Tests and stability**: a coverage audit of fork changes per app, an installer smoke-test script,
   fuzzing file opening before each release.
7. **A smaller fork**: port Texto's proofing to upstream's engine, see the open upstream PRs through
   (Calculo ×4, Texto #4952), ask GitHub Support to re-enable Actions.

Gates: stage 2 starts when Preview 3 is out and its installers passed the smoke test; the **public
beta (February 2027)** starts when the Windows installers are code-signed and the es/uk
translations are reviewed; 1.0 when no critical reports remain. Public beta: Tinta PDF, Texto and
Calculo; Presenta if its test set passes by January; Correo stays a preview without promotion.
Ukraine not before Q2 2027 (KEP), the rest of Europe in H2 2027; no paid ads or support sales
before the public beta.

This app's next steps:

| Stage | Next steps |
|---|---|
| 1 — November 2026 | ~~Combine and batch processing with Office files~~ (done 2026-11-03); a set of real PDFs from beta testers, used with their consent and never committed |
| 2 — December 2026 – January 2027 | Word export that keeps the layout; DNIe and smart cards (PKCS #11) when upstream reaches M9 |
| 3 — 2027 | PDF/A; editing existing text; Ukrainian KEP/Diia signing assessed in Q2 |

Code signing for Windows, decided 2026-11-03: Certum Open Source, registered at the start of January
2027 once the owner has his new ID card (December); Preview 3 and the closed beta stay unsigned.
Certum's identity check takes days to two weeks, so signed installers are expected late January,
before the public beta in February.

Beta sign-up, decided 2026-11-03: a form on tintaoffice.com
([tintaoffice.com/beta](https://tintaoffice.com/beta/), with a testers' guide at `/beta/testers/`).

Preview 3 date, decided 2026-11-03: 12 November 2026.

Owner decisions still open: which apps enter the public beta, time
for the Ukrainian review, the video channel and playlists.

## Suite-wide work (all five Tinta Office apps)

Stages: **1** = November 2026 (Preview 3), **2** = December 2026 – January 2027 (public beta of
the most ready apps), **3** = 2027 (1.0). Dates are indicative.

| Work | Stage | What |
|---|---|---|
| Upstream sync | ongoing | Weekly, Mondays. Catch up before Preview 3. |
| Our changes upstream | 1 | Offer storytold the configurable brand, Presenta's translations, the codec feature flag and the ca/gl/eu catalogs (craft-i18n#53), so the fork stays small. |
| GitHub Actions | 1 | GitHub disabled Actions in pdfcraft, wordcraft and deckcraft; ask GitHub Support. Until then, run the gates locally. |
| Releases | 1 | A preview every month for all five apps, release notes in es/uk/en, one build script. |
| Linux | 1 | AppImage + .deb with Tinta names for all five (built in the cloud); a Flatpak bundle from Preview 3, Flathub in stage 2. **PDF: test build done 2026-10-28** (`packaging/linux/package.sh` already applies the Tinta identity). Built in the cloud with `cargo zigbuild --target x86_64-unknown-linux-gnu.2.35` so it runs on glibc 2.35 and newer (Ubuntu 22.04+, Debian 12+, Fedora 36+), then `package.sh --skip-build` with `CROSS_TARGET=x86_64-unknown-linux-gnu`; the .deb installs, finds the OCR models and the AppImage opens (checked under Xvfb). On X11 the app needs libxkbcommon-x11 (now recommended by the packages). |
| Flatpak | 1 (bundle), 2 (Flathub) | Bundle manifest under the Tinta id (`packaging/linux/flatpak/io.github.stdenis1980.tintapdf.bundle.yaml`, generated from upstream's by `packaging/linux/tinta-flatpak.sh generate`; `tinta-flatpak.sh bundle` turns the Linux tarball into a `.flatpak`). Requested by Vilna OS (tintaoffice-web#14): bundles in releases by April 2027; Flathub only with Denys's approval. |
| Windows installers | 1 | Desktop shortcuts for Texto and Calculo; Presenta registered for .pptx. |
| Code signing | 2 | Windows: Certum Open Source (decided 2026-11-03; registration early January 2027, scripts exist), macOS (Apple Developer + notarization). Owner decision and payment. |
| Automated tests | 1–2 | Coverage audit per app; tests for every fork change (brand, languages, installers); a smoke test of each release installer on Windows; investigate the flaky tests upstream. |
| User guide | 2 | A short "first steps" guide per app in Spanish and Ukrainian on tintaoffice.com (Correo has one). |
| Fork documentation | 1 | This file: what the fork changes, how to build a release, how to sync. |
| Translations | 1–2 | Ukrainian reviewed by the owner, Spanish by a native tester, ca/gl/eu through communities. Marked as drafts until reviewed. |
| Feedback | 1 | Help › Report a problem → the fork's issues or hola@tintaoffice.com; issue templates in Spanish and Ukrainian. **PDF: done** (`help.report` opens `PDFCRAFT_BRAND_REPORT`, the forms are in `.github/ISSUE_TEMPLATE/`; Help › Get help and support opens tintaoffice.com/#contact). |
| Error reports | 1 | Automatic, only with consent (decided 2026-10-30): the first start asks "Send error reports automatically?"; Preferences (the gear on the Edit panel) changes it, shows the installation id and deletes the reports from the server. Panics and a window busy for 15 s write a scrubbed report (no document text, file names, paths, e-mail addresses, long numbers) to `error-reports/pending` in the app's data folder; while allowed it goes to report.tintaoffice.com (tintaoffice-web `report-worker/`: R2 in the EU, 90 days, one GitHub issue per distinct crash labelled `auto-report`). PDF: `crates/ui-egui/src/tinta_reports.rs`, `apps/pdfcraft/src/tinta_report.rs`, address in `.cargo/config.toml` (`TINTA_REPORT_URL`). A distribution can answer the first-start question for all five apps (2026-11-03, for Vilna OS, tintaoffice-web#16): `TINTA_OFFICE_REPORTS=true|false` (seen inside Flatpak too), or a line `enabled=true|false` in `$XDG_CONFIG_DIRS/tinta-office/reports.conf` (default `/etc/xdg`); read only while the person has not answered, saved as their answer, and changeable in the settings. |
| Tinta look | 1 | Tinta Correo's colours and control shapes in all five apps (2026-11-16): a soft grey window with the app's colour washed along the top, white cards, frameless buttons with an accent tint, rounder corners, the app icon's colour as the accent; light and dark. Colours and shapes only, never the layout, so the sync stays easy: one file per app (`crates/ui-egui/src/tinta_theme.rs`) and a hook in `theme.rs`. On by default in the desktop app, with a switch back to upstream's classic look (Preferences › Appearance › Tinta Office look, `view.tinta_look`). Tests and examples keep the classic look (upstream's tests compare colours with it); `TINTA_LOOK=1` shows the Tinta look in an example's screenshots. |
| Agent permissions (Vilna OS Sandro) | 2 | For tintaoffice-web#26 and #33 (2026-11-12): every command and MCP tool says what it may do beyond the open document (`risk`: reads/changes the document, reads/writes disk, network, print, sign, other program, runs commands, UI only); `--allow-commands` confines a session; the automation root flags may be repeated; command ids and tool names are pinned by a snapshot test, so a rename is a deliberate, noted change. PDF: `crates/automation/src/tool_risk.rs` (`_meta.risk` in `tools/list`), `tool_access.rs` (`--allow-commands`), snapshot `docs/tinta-mcp-tools.txt`; repeated roots from upstream PR #4064 (drop at the sync once merged). Next: check the MCP server inside the Flatpak sandbox with no home access and no network. |

Rules: upstream first (fixes useful to everyone go to storytold as PRs); every change ships with
automated tests and updated docs in the same PR; files people exchange (.docx, .xlsx, .pptx, PDF)
come first; Spain and Ukraine first (UI language, spelling, number/date formats, national
certificates).

## Road to 100% (2026-12-16, levels approved by the owner)

Levels: **A** = public beta 4 Feb 2027, at least 90% of the essentials, signed builds. **B** = version 1.0, end of 2027, at least 90% of mainstream features. **C** = full parity, 2028 and later, mostly through upstream sync. Hours are upstream agent-hour estimates from `docs/gaps.md` where given. Task IDs match the owner's task board.

Upstream full parity estimate: 780–1400 h.

- **A** (PDF-A1…A5): signed builds; real-file corpus and fuzz re-run after each sync; page/text-edit correctness gaps from `docs/gaps.md`; pt-PT/pt-BR OCR and UI check.
- **A6 (added 2026-12-31):** open `.djvu` files, see "Open DjVu files" below.
- **B** (PDF-B1…B8): PDF/A, text editing, forms and signatures (including DNIe), accessibility tree, large-file speed.
- **C** (PDF-C1…C5): Word/Excel export, full redaction and preflight, advanced print production, remaining upstream parity.

Details and owners: the "Задачі до 100%" tab of the planning document.

### Status 2026-12-21 (merged 16–21 December, after Preview 5)

Source: merged pull requests. None of this is in a published build yet; the next preview picks it up.

- **PDF-A3 (done):** the test `automation_roots::font_discovery_looks_inside_roots_when_given_the_most_roots`, which ran for over an hour on Windows, takes about a second: a path equal to a root's own resolved path is accepted without walking every root (#87). Windows re-run by the owner pending.
- **PDF-B8 (measured):** open time and peak memory of synthetic large files are recorded in `docs/gaps.md`; found limits: a flat page tree of 100,000 pages is refused by the vendored `hayro-syntax` work cap, the CLI reads at most 512 MiB (#86). Render, edit and save of big files not measured.
- **SHR-A6:** macOS quick-check script `packaging/macos/tinta-smoke.sh` joins the Windows and Linux ones (#85); the Office steps may report "not installed" because the PDF tool looks beside itself and on `PATH`, not in `/Applications`.
- **A pt-PT/pt-BR:** OCR reads both as Portuguese, pt-BR store text (#84).
- **Flatpak:** a script builds the Flatpak bundles of a published preview (#82).
- **Upstream sync** of 2026-12-21 merged (#88). GitHub Actions are enabled again (CI and Packaging lint only).
- Still open at level A: signed builds, real-file corpus re-run after the sync, page/text-edit correctness gaps.

## Search without accents (2026-12-21)

Find, Search & Redact by text and find and replace now ignore accents on Latin letters when "match case" is off: typing "Alcala" finds "Alcalá" and "garcia" finds "GARCÍA" (redacting a name typed without its accent no longer leaves the accented spelling). Letters that are their own letter stay apart: `ñ` and `ç`, and Ukrainian `й`, `ї`, `є`, `ґ` (и does not find й). "Match case" keeps the search exact. Code: `fold_accents` in `crates/render/src/text.rs`, used by `crates/render/src/text/search.rs`; tests in `crates/render/tests/it/search.rs`.

## Save as PDF/A embeds missing fonts (2026-12-21)

Standards ▸ Save as PDF/A used to leave "The font Helvetica isn't embedded" as the one problem it could not fix, so a PDF written with Helvetica, Arial or Times and no font program could not be archived (the form Spanish administrations and courts ask for). It now embeds a stand-in face for every simple Type 1 or TrueType font that has no program and a WinAnsi or MacRoman encoding: same codes and text, `/Widths` read from the embedded face (ISO 19005-2, 6.2.11.5). The face is Liberation when the build has craft-fonts' Latin set (same metrics as Helvetica, Times and Courier), else the bundled Inter, which changes letter shapes and spacing slightly. Not done: fonts with no encoding or a symbolic one, CID-keyed (Type 0) fonts, Type 3. Code: `crates/fonts/src/substitute_embed.rs`, called from `Edit::ConvertPdfA`; test `save_as_pdfa_embeds_a_font_the_file_does_not_carry`. Next: PDF/A-1b (the level most Spanish administrations name) and an output intent for CMYK files.

## Save as PDF/A on real files: fields and fonts with no encoding (2026-12-22)

Run over 387 files of the pdf.js corpus (under 400 KB each, 2b, no profile): 290 (75%) had nothing left to report after Save as PDF/A; now 313 (81%). Two causes fixed: a form field with no appearance stream is drawn from its value before the conversion (6.3.3; `pdfcraft_forms::with_field_appearances`), and a font with no `/Encoding` (or differences only, standard base) is embedded with a WinAnsi base plus differences for the codes where the standard Latin set differs, so its letters stay (6.2.11.6). Left, in order: DeviceCMYK files (they need the profile choice of the CMYK PR), 11 files with ZapfDingbats (no face draws it), 8 with transparency and no blending colour space (6.2.10), 7 with embedded files (PDF/A-2b needs PDF/A-3b), unannotated Line and similar annotations with no appearance. Tests: `save_as_pdfa_embeds_a_font_with_no_encoding_and_keeps_its_letters`, `save_as_pdfa_draws_a_field_that_has_no_appearance`. veraPDF 1.28.2 (run as a tool from Maven Central, flavour 2b, on the converted files of 384 readable files): 1 file passed before the conversion and 228 (59%) after; no file that passed before fails after. So our own checker (81%) overstates: of the 310 files it passes, 89 fail veraPDF. The rules most often failing there and not in our checker: 6.2.11.4.2 (CIDSet or CharSet of subset fonts the file already embeds), 6.2.11.4.1 and 6.2.11.5 (glyphs absent from an embedded font, widths that disagree with the font program), 6.2.11.3.2 (CID fonts), 6.9 (interactive-form actions), 6.3.3 (annotation appearance entries other than N), 6.2.2 (output intents). Two of them are now caught and fixed (6.3.3 appearance dictionaries with entries other than N, 6.9 optional content configurations with no name; veraPDF passes 234 after, from 228). `pdfa_verify` no longer says `compliant`: it returns `no_findings` and a note that these checks are a part of the standard and not a validator, and the PDF/A window says the same under a clean result. What is left among files our checker passes are almost all in fonts the file already embeds (CIDSet or CharSet lists, glyphs missing from the program, widths that disagree with it, CIDToGIDMap, programs that do not parse): catching them means reading the font programs in the checker, which is the next piece.


## Save as PDF/A: output intent for CMYK files (2026-12-22)

A file that paints in DeviceCMYK needs a CMYK output intent, and only the person can say which press it is for, so Save as PDF/A used to leave that problem standing. `pdfa_convert` now takes `cmyk_profile`: `generic` (the coated CMYK profile built into craft-cms: a stand-in, not a measured press) or the path of a CMYK output ICC profile file (version 2 or 4, checked). `pdfcraft_preflight::convert_with(doc, level, Some(&CmykIntent))`; `convert` is unchanged. The Save as PDF/A window has a "CMYK output intent" choice (None, or the generic coated profile; picking a profile file there is not done yet). Not done: PDF/A-1b, which also forbids transparency and object streams (our full save writes them by default; a writer option in craft-libs comes first). Test: `convert_with_a_cmyk_profile_gives_a_cmyk_document_an_output_intent`.

## Save as PDF/A: button widgets get a set of appearance states (2026-12-22)

veraPDF fails a button widget (check box, radio button or push button) whose normal appearance `/N` is one stream (ISO 19005-2, 6.3.3 test 3: `/N` must be an appearance subdictionary). Save as PDF/A now wraps that stream in a dictionary under the state the widget shows now (its `/AS`, else the field's value, else `Off`) and sets `/AS` to that state, so the widget draws the same stream. The verifier reports the problem as fixable ("A button widget's normal appearance is one stream, not a set of states"). The field type is read through the parent fields, as widgets of one field often leave it to the parent.

Measured with veraPDF 1.28.2 on the ten pdf.js corpus files that failed 6.3.3 test 3 after the earlier changes: none fails it now, and six pass completely (annotation_hidden_noview, resetform_parent, bug1922766, issue14862, listbox_actions, bug1802888). The other four fail for font reasons (6.2.11.4.1, mostly ZapfDingbats marks, which the check box PR covers, and an unparseable font program), 6.2.11.5 and an optional content rule (6.9-3).

## Save as PDF/A: check box and radio marks drawn as paths (2026-12-22)

A check box or radio button that shows its mark as a ZapfDingbats character names a font that has no program to embed (6.2.11.4), so Save as PDF/A used to leave it as a problem it could not fix. `pdfcraft_forms::dingbats_to_paths` now redraws the mark of every widget appearance as a filled path, at the size, position and advance the text had, and drops the font from that appearance's resources. Only the check mark, the cross, the round dot and the square are redrawn, from shapes of our own (not the font's outlines, so they look like the marks, not like the font's exact glyphs); an appearance that shows any other character in that font, or sets character spacing, rise or a text rendering mode, keeps its text and still reports the font.

Measured with veraPDF 1.28.2 on ten pdf.js corpus files that show ZapfDingbats: before, none passed; after Save as PDF/A, three pass (issue13003, issue14705, checkbox-bad-appearance), the rest fail for other reasons (a CMYK file, field values, a test file that really sets text in the font). Our own check still reports "The font ZapfDingbats isn't embedded" for files where the font is only listed in the page's resources and no text uses it; veraPDF does not fail those, so the check is stricter than the validator there.

## Save as PDF/A: CID fonts get a glyph map and lose their glyph set (2026-12-23)

Two rules veraPDF checks against the font program, on the pdf.js corpus: 12 files had an embedded CIDFontType2 font with no `/CIDToGIDMap` (6.2.11.3.2), and 15 had a `/CIDSet` that does not list exactly the glyphs the embedded program holds (6.2.11.4.2). Save as PDF/A now gives the first `/Identity`, which is what a missing entry means, and drops the second, which is optional; nothing here recomputes it. The verifier reports a missing map as fixable. A wrong `/CIDSet` is not reported, since telling it from a right one needs the font program read; Save as PDF/A removes the entry and says how many it removed.

Measured with veraPDF 1.28.2 on the 387 corpus files under 400 KB (2b, no profile), converted by the CLI: 248 of 384 readable files passed before this change (65%), 269 after (70%), with no file that passed now failing. What is left is mostly rules a font change cannot touch (device colour without an output intent, 18 files; fonts that cannot be embedded such as East Asian CID fonts and fonts the file names but does not carry, 29; glyph widths that differ from the program's, 12). Ordinary files from LibreOffice, Chromium and the other Tinta apps already passed 25 of 25 before this.

## Open DjVu files (planned 2026-12-31, task PDF-A6)

Tinta PDF does not open `.djvu` today. The owner approved adding it on 2026-12-31: after Preview 6 (5 January 2027) and before the public beta (4 February 2027); no code reaches `main` before Preview 6. The file would open the way an image does now: converted to a PDF in memory, with text, bookmarks and links kept where the file has them.

Candidate: the `djvu-rs` crate (MIT; its docs.rs page for 0.24.4 describes a DjVu-to-PDF conversion). Only that page has been read, not newer versions or the code. Before building, check: the exact licence and every dependency against `standards/licences.md` (no GPL/LGPL/AGPL code); any `unsafe`, which the workspace forbids; behaviour on damaged and hostile files, with the case added to the hostile-input sweep; quality and speed on real books, using files kept outside the repository. If the crate fails a check, the fallback is to leave DjVu out and say so; a new reader here would be a separate decision. The conversion belongs in `craft-libs`, the open-file wiring and the translated message in this app, with automation parity (`pdfcraft-cli`) and a `parity/` entry.

Board: https://github.com/StDenis1980/tintaoffice-web/issues/194
