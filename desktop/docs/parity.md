# Parity audit: Flutter app vs. the desktop app

Compared on Dec 27, 2026: the Flutter app in `lib/` (pubspec 1.7.61, the
1.7.6 line) against the desktop app in `desktop/` (Slint and Tauri, which
share `discoverium-core` and `discoverium-platform`). egui and iced were
dropped the same day.

**Status:** Done (in both front ends) · Partial (some of it, or core only) ·
Missing · Android only (no desktop meaning, left out on purpose).
**Batch:** the order we agreed to build in (see the end). "–" = nothing to do.

Setting keys are the Flutter app's own, so an exported Flutter config can be
read later.

## Source-specific settings

| Item | Flutter key | Status | Batch |
|---|---|---|---|
| GitHub token | `github-creds` | Done | – |
| GitLab token | `gitlab-creds` | Done | – |
| Codeberg / Forgejo token | (source settings) | Done | – |
| GitHub request proxy | `GHReqPrefix` | Done | – |
| Test the GitHub token (rate limit left) | – | Done (desktop only) | – |
| Include drafts | `includeDrafts` | Done (Options for this app) | 1 |
| Filter release titles by regex, invert | `filterReleaseTitlesByRegEx`, `invertReleaseTitlesFilter` | Done (Options for this app) | 1 |
| Filter release notes by regex, invert | `filterReleaseNotesByRegEx`, `invertReleaseNotesFilter` | Done (Options for this app) | 1 |
| Sort releases by | `sortMethodChoice` | Done (Options for this app) | 1 |
| Latest asset date as release date | `useLatestAssetDateAsReleaseDate` | Missing | 1 |
| Follow repo renames | `checkRepoRename` | Done (Source-specific switch, banner to follow) | 1 |
| Minimum star count (search) | `minStarCount` | Missing | 7 |
| Other sources (F-Droid, IzzyOnDroid, APKMirror, APKPure, Aptoide, Uptodown, Huawei, Samsung, Vivo, Tencent, RuStore, CoolApk, Telegram, Farsroid, LiteAPKs, RockMods, APK4Free, NeutronCode) | – | Android only | – |
| HTML page source, direct file link | `html`, `direct_apk_link` | Done (fallback for any URL; link filters, intermediate steps, request headers, regex / release date / fingerprint versions; one file per kind of name instead of upstream's single link; tested on sample pages and a local test site) | 7 |
| Override source | `overrideSource` | Done (add box and per-app options; kept in Obtainium import and export) | 7 |
| SourceForge, SourceHut, Jenkins, itch.io | – | Done (sample tests; Jenkins only through Override source, as upstream) | 7 |
| GitHub Stars import | `githubstars` | Missing | 7 |

## Update health

| Item | Flutter key | Status | Batch |
|---|---|---|---|
| Stale release, stale version (days) | `updateHealthStaleReleaseDays`, `updateHealthStaleVersionDays` | Done | – |
| Failed checks (count) | `updateHealthFailedChecksCount` | Done | – |
| Archived source | `updateHealthArchivedEnabled` | Done | – |
| Releases hidden by filters | `updateHealthFilteredReleasesCount` | Done | – |
| No published checksum (Flutter: missing cert hash) | `updateHealthMissingCertHashEnabled` | Done | – |
| Several files fit equally (Flutter: multiple APKs) | `updateHealthMultipleApksEnabled` | Done | – |
| Indicator in the app list, hide non-installed | `showUpdateHealthIndicator`, `updateHealthHideNonInstalled` | Done | – |
| Per-app overrides, ignore for this version / permanently, restore | – | Done | – |

## Options for each app

| Item | Flutter key | Status | Batch |
|---|---|---|---|
| Track only (no file, just tell me) | `trackOnly` | Partial (core) | 1 |
| Name, author, about overrides | `appName`, `appAuthor`, `about` | Partial (name and author; no about) | 1 |
| Include pre-releases | `includePrereleases` | Done (Options for this app) | 1 |
| Fall back to older releases | `fallbackToOlderReleases` | Done (Options for this app) | 1 |
| Version from a regex, match group, whole page | `versionExtractionRegEx`, `matchGroupToUse`, `versionExtractWholePage` | Partial (regex and match group; no whole page) | 1 |
| Pseudo-versioning when there is no version | `defaultPseudoVersioningMethod` | Missing | 1 |
| File filter regex, invert, by architecture | `apkFilterRegEx`, `invertAPKFilter`, `autoApkFilterByArch` | Partial (filter and invert; not by architecture) | 1 |
| Remember the chosen file | `rememberChosenApk` | Done (Options for this app) | 1 |
| Minimum update age | `minimumUpdateAgeDays` | Done (Options for this app) | 1 |
| Leave out of background checks, no notification | `exemptFromBackgroundUpdates`, `skipUpdateNotifications` | Missing | 6 |
| Refresh before download, detection date as release date | `refreshBeforeDownload`, `detectionDateAsReleaseDate` | Missing | 1 |
| Files inside zips / tarballs, with filters | `includeZips`, `zippedApkFilterRegEx`, `includeTarballs`, `tarballedApkFilterRegEx` | Missing | 1 |
| Hold at a version (stay on this version) | – | Done | – |
| Categories (tags) | `categories` | Done (tags, guessed tags, groups) | – |
| Signing certificate pins, allow insecure | `allowedSigningCertHashes`, `allowInsecure` | Android only (desktop shows checksums) | – |
| Installer mode, Shizuku, pretend to be Play | `installerMode`, `shizukuPretendToBeGooglePlay` | Android only | – |

The parked branch `wip/per-app-options` (fb4a03af) has the core and Tauri
commands for most Batch 1 rows; the UI isn't started.

## Settings › Updates

| Item | Flutter key | Status | Batch |
|---|---|---|---|
| Pre-releases by default | `includePrereleasesByDefault` | Done (Show pre-releases) | – |
| Check on start | `checkOnStart` | Done | 6 |
| Background checks and interval | `enableBackgroundUpdates`, `updateInterval` | Partial (every N hours while open or in the tray; no scheduled task) | 6 |
| Only on Wi-Fi / charging / locked | `bgUpdatesOnWiFiOnly`, `bgUpdatesWhileChargingOnly`, `bgUpdatesWhileLockedOnly` | Android only | – |
| Parallel downloads | `parallelDownloads` | Missing | 6 |
| Only check installed or track-only apps | `onlyCheckInstalledOrTrackOnlyApps` | Missing | 1 |
| Categories left out of checks | `categoriesExcludedFromChecks` | Missing | 1 |
| Global file filter and version regex | `globalApkFilterRegEx`, `globalVersionExtractionRegEx`, `globalMatchGroupToUse` | Missing | 1 |
| Minimum update age (global) | `minimumUpdateAgeDays`, `minimumUpdateAgeHours` | Done (Settings › Updates) | 1 |
| Hide downgrades, show downgrade errors | `hideDowngrades`, `showAppDowngradeError` | Missing | 1 |
| Skip the bulk update confirmation | `skipBulkUpdateConfirmation` | Missing | 1 |
| Check updates on the detail page | `checkUpdateOnDetailPage` | Missing | 1 |
| Remove the entry when uninstalled elsewhere | `removeOnExternalUninstall` | Missing | 6 |
| Keep running in the tray | – | Done (desktop only) | – |

## Notifications

| Item | Status | Batch |
|---|---|---|
| Updates available (one per check, with count) | Done (Windows toast, opt-in switch; also from the scheduled check) | 6 |
| Track-only updates | Missing | 6 |
| Errors while checking | Done (opt-in switch) | 6 |
| Download progress and "downloaded" | Partial ("downloaded" toast, opt-in; progress shown in the window only) | 6 |
| Misc item changed (desktop extra) | Done (opt-in switch) | 6 |
| Silent update attempts | Android only | – |

## Sources (adding apps)

| Item | Status | Batch |
|---|---|---|
| GitHub, GitLab, Codeberg URLs | Done | – |
| Other Forgejo / Gitea hosts | Partial (core handles Forgejo) | 7 |
| Android stores and APK sites | Android only | – |
| winget (WinUtil catalogue seed) | Partial (reader and winget output parser; data file pending) | 2 |
| Homebrew | Placeholder (provider and parser, tested on sample JSON; not tried on a Mac) | 3 |
| Linux distro repos, third-party repos | Partial (APT, DNF, pacman, Flatpak readers and their repos, tested on samples; nothing runs yet) | 4 |
| Scoop | Partial (reader for export, status, buckets; sample tests, nothing runs) | 7 |

## Search and adding apps

| Item | Flutter key | Status | Batch |
|---|---|---|---|
| Catalog search with platform picker, verified mark | – | Done | – |
| Add selected, "Added" state | `searchDeselected` | Done | – |
| Add without checking first | `allowAddingAppsWithoutCheck` | Missing | 1 |
| Commercial / unverified apps in search | `allowCommercialApps`, `allowUnverifiedApps` | Missing | 7 |
| Advanced search (per-source query options) | – | Missing | 7 |
| Find the repo for an installed program | – | Done (desktop only) | – |

## App list

| Item | Flutter key | Status | Batch |
|---|---|---|---|
| Update badges, health badge, held badge | – | Done | – |
| Select All / None / With updates, bulk check / update / download / remove | – | Done | – |
| Show filters with counts | – | Done | – |
| Tags, tag filter, groups | `categories` | Done | – |
| Sort column and order | `sortColumn`, `sortOrder` | Done (Appearance › App list) | 1 |
| Group by category, collapse groups on start | `groupBy`, `groupByCategory`, `collapseGroupsOnStartup` | Partial (Group by tag; groups do not collapse) | 1 |
| Non-installed apps at the bottom | `buryNonInstalled` | Done | 1 |
| Pin updates to the top | `pinUpdates` | Done | 1 |
| Bulk pin / disable / mark as updated | – | Done | 1 |
| Action banner (all / updates / none) | `actionBannerMode`, `showActionBannerForUpdateOnly` | Missing | 1 |
| Remove dialog defaults | `removeDialogRemoveEntryDefault`, `removeDialogUninstallDefault` | Missing | 1 |
| Density | `appListDensity` | Done (Compact) | – |
| Swipe actions, refresh button, touch targets, haptics | `disableSwipeActions`, `useRefreshButton`, `highlightTouchTargets`, `tactileFeedbackEnabled` | Android only | – |

## Import / export, logs, appearance

| Item | Flutter key | Status | Batch |
|---|---|---|---|
| Export apps (and settings) to a file | `exportSettings`, `exportInstalledOnly` | Done (own format and Obtainium's) | 6 |
| Import the Flutter export / an app list | – | Done (Obtainium and own exports) | 6 |
| Auto-export on changes, export folder and name | `autoExportOnChanges`, `exportDir`, `autoExportFileName` | Missing | 6 |
| Logs page | – | Done (Settings › About › Activity log, and discoverium.log) | 6 |
| Themes, accent, black theme | `theme`, `themeColor`, `useBlackTheme` | Done (six themes, accent picker) | – |
| Styles (Default, Material, Liquid, Redmond), color per element | – | Done (desktop only) | – |
| Material You colors from the wallpaper | `useMaterialYou` | Partial (accent from Windows not read) | 7 |
| System font / app font | `useSystemFont`, `appFont` | Partial (Segoe UI everywhere; Roboto not bundled) | 7 |
| Language | `forcedLocale` | Missing (English only) | 7 |
| Show the app's web page | `showAppWebpage` | Done (link in the detail panel) | – |

## Desktop extras (agreed, not in the Flutter app)

| Item | Status | Batch |
|---|---|---|
| winget with the WinUtil catalogue seed, per-app runs, pin check, agreements in the app | Partial (catalogue reader, winget list/upgrade/pin parser; no runs yet) | 2 |
| Homebrew (provider trait, tests on canned `brew` JSON) | Placeholder done | 3 |
| Linux distro repos plus third-party repos | Partial (readers done; no UI or runs yet) | 4 |
| Misc section (see misc-section-plan.md) | Done (Slint and Tauri; not click-tested yet) | 5 |
| Scoop | Partial (reader only) | 7 |
| Installer for Discoverium itself | Missing | 7 |
| arm64 builds | Missing | 7 |
| Installed programs: rescan, find repo, link, manual programs | Done | – |
| One instance; a second launch brings the window forward | Done | – |

## Batches

1. Per-app options and global Update options (from `wip/per-app-options`),
   list sorting and grouping, bulk pin / disable / mark as updated.
2. winget: WinUtil catalogue seed, per-app runs, pin check, agreements
   accepted in the app.
3. Homebrew, as a placeholder behind the package-manager provider trait.
4. Linux distro repos plus third-party repos.
5. Misc section.
6. Update checks on start, scheduled task and tray options, notifications,
   import / export, logs page.
7. The rest: more sources, search options, language, Scoop, installer, arm64.
