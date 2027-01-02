# Changelog

## [1.4.1](https://github.com/ChmaraX/herdr-nvim/compare/v1.4.0...v1.4.1) (2027-01-02)


### Bug Fixes

* **path:** keep the inherited PATH order in the sidebar's nvim ([#116](https://github.com/ChmaraX/herdr-nvim/issues/116)) ([9d4e543](https://github.com/ChmaraX/herdr-nvim/commit/9d4e543e3e384315783a317252c74cbb87f12b50))

## [1.4.0](https://github.com/ChmaraX/herdr-nvim/compare/v1.3.1...v1.4.0) (2026-12-07)


### Features

* **app:** drag a tree row onto a terminal to paste its path ([#84](https://github.com/ChmaraX/herdr-nvim/issues/84)) ([9bd8475](https://github.com/ChmaraX/herdr-nvim/commit/9bd8475dfdfd5256a756902b7a6371f9bfb2f316))
* **app:** draw mermaid diagrams in the markdown preview ([#76](https://github.com/ChmaraX/herdr-nvim/issues/76)) ([06127e9](https://github.com/ChmaraX/herdr-nvim/commit/06127e9312382eb9cb806cb5a2b0e2ef6eb7b63c))
* **app:** install and run herdr-nvim in the Herdr app on Windows ([#81](https://github.com/ChmaraX/herdr-nvim/issues/81)) ([2905408](https://github.com/ChmaraX/herdr-nvim/commit/2905408e1985db1a319b466ba9873f40e29f5e7a))
* **comments:** send comments from every Herdr app nvim through hc ([#100](https://github.com/ChmaraX/herdr-nvim/issues/100)) ([be7653b](https://github.com/ChmaraX/herdr-nvim/commit/be7653b1e0216b854d0cdffcc849b30c17d00e81))
* **nvim:** open the tab's nvim in the repo you work in (the focused agent's or pane's), the same in the TUI and the app; open it again from another pane to move it ([8ca0d7c](https://github.com/ChmaraX/herdr-nvim/commit/8ca0d7c0db66199b438ba35173fa366335c00b38))
* **picker:** list the files this agent and its sub-agents worked on ([#102](https://github.com/ChmaraX/herdr-nvim/issues/102)) ([ecdc3fc](https://github.com/ChmaraX/herdr-nvim/commit/ecdc3fc7d2a434f6ca084369369517fe99b0a667))
* **picker:** move a text cursor in the query and delete by word ([#86](https://github.com/ChmaraX/herdr-nvim/issues/86)) ([ac09742](https://github.com/ChmaraX/herdr-nvim/commit/ac097429182ddfafd42aba92487aec12f2107838))
* **sidebar:** reopen the sidebar at the size it was closed at ([#99](https://github.com/ChmaraX/herdr-nvim/issues/99)) ([c374028](https://github.com/ChmaraX/herdr-nvim/commit/c3740282427c8d5e00d807fd88d25bddf403a64c))


### Bug Fixes

* **app:** cmd-e shows nvim hidden behind another pane's zoom ([#105](https://github.com/ChmaraX/herdr-nvim/issues/105)) ([6c7822a](https://github.com/ChmaraX/herdr-nvim/commit/6c7822aaa15476b4b5105ebbc17b7c91ddcdb0a7))
* **app:** show nvim's file outside the tree's root, jump on request ([#98](https://github.com/ChmaraX/herdr-nvim/issues/98)) ([2ccf73f](https://github.com/ChmaraX/herdr-nvim/commit/2ccf73fbb91dd7417dd3457648d57500097caf4b))
* **app:** size the markdown preview from the app's font size ([#75](https://github.com/ChmaraX/herdr-nvim/issues/75)) ([50b87a6](https://github.com/ChmaraX/herdr-nvim/commit/50b87a6219c148fd102b239e02071d54b53c385b))
* **daemon:** use 24-bit colors in the tab's nvim on truecolor terminals ([#94](https://github.com/ChmaraX/herdr-nvim/issues/94)) ([2b0618b](https://github.com/ChmaraX/herdr-nvim/commit/2b0618b83c72355f1ae55788b04aaeffe3abcd4a))
* **sidebar:** open the sidebar correctly on a zoomed tab ([#93](https://github.com/ChmaraX/herdr-nvim/issues/93)) ([75aeda4](https://github.com/ChmaraX/herdr-nvim/commit/75aeda474347a202ae23c5bfb60a8008fcd40fac))
* **windows:** install the plugin without Visual Studio 2022 ([#79](https://github.com/ChmaraX/herdr-nvim/issues/79)) ([1bc902b](https://github.com/ChmaraX/herdr-nvim/commit/1bc902b6e5f1d7e56fd1480f6ec44d4bfee5e96e))


### Performance Improvements

* **app:** open the cmd-o picker at once and gather files in the background ([#87](https://github.com/ChmaraX/herdr-nvim/issues/87)) ([93096e3](https://github.com/ChmaraX/herdr-nvim/commit/93096e396bf9e593c80e28575d9e4d5ba2268046))

## [1.3.1](https://github.com/ChmaraX/herdr-nvim/compare/v1.3.0...v1.3.1) (2026-11-06)


### Bug Fixes

* **release:** build the Apple Silicon binary on macos-15 ([#70](https://github.com/ChmaraX/herdr-nvim/issues/70)) ([9228fe3](https://github.com/ChmaraX/herdr-nvim/commit/9228fe318cd0e4a9098813b8910efa14737e643c))

## [1.3.0](https://github.com/ChmaraX/herdr-nvim/compare/v1.2.3...v1.3.0) (2026-11-06)


### Features

* herdr desktop app support ([#68](https://github.com/ChmaraX/herdr-nvim/issues/68)) ([ae800f9](https://github.com/ChmaraX/herdr-nvim/commit/ae800f93ed30afde0a7f068b7efb6b57437f1925))

## [1.2.3](https://github.com/ChmaraX/herdr-nvim/compare/v1.2.2...v1.2.3) (2026-11-05)


### Bug Fixes

* **daemon:** stop hanging when a tab's nvim daemon stops answering ([#63](https://github.com/ChmaraX/herdr-nvim/issues/63)) ([26cd43e](https://github.com/ChmaraX/herdr-nvim/commit/26cd43e38126be8012b59f95fd41ef33574d0d08))
* **path:** find a Homebrew-installed nvim on Linux ([#65](https://github.com/ChmaraX/herdr-nvim/issues/65)) ([dc2796a](https://github.com/ChmaraX/herdr-nvim/commit/dc2796a0579a7aff6dc5224d951caaa303e08bea))
* **sidebar:** say why nvim did not start, in the pane ([#66](https://github.com/ChmaraX/herdr-nvim/issues/66)) ([8809489](https://github.com/ChmaraX/herdr-nvim/commit/8809489e63e239d03be35a3cdfa578e52edc790a))

## [1.2.2](https://github.com/ChmaraX/herdr-nvim/compare/v1.2.1...v1.2.2) (2026-10-20)


### Bug Fixes

* **ui:** keep comments working when a selection touches an empty line ([#59](https://github.com/ChmaraX/herdr-nvim/issues/59)) ([3ca8671](https://github.com/ChmaraX/herdr-nvim/commit/3ca867153baad10d658f731ad8dcdd1d4a1fc1c2))

## [1.2.1](https://github.com/ChmaraX/herdr-nvim/compare/v1.2.0...v1.2.1) (2026-10-16)


### Bug Fixes

* **keymaps:** stop warning about our own maps when setup() runs again ([#54](https://github.com/ChmaraX/herdr-nvim/issues/54)) ([e1b53ef](https://github.com/ChmaraX/herdr-nvim/commit/e1b53ef3ed898b5e3c6ebf92547851a31619bbde))
* **picker:** list each file once, however the agent spelled its path ([#57](https://github.com/ChmaraX/herdr-nvim/issues/57)) ([d0d0f6e](https://github.com/ChmaraX/herdr-nvim/commit/d0d0f6ee5c431ad2b2c45826ae8c1b875afde818))
* **picker:** make pick-file work on Windows ([#55](https://github.com/ChmaraX/herdr-nvim/issues/55)) ([241a555](https://github.com/ChmaraX/herdr-nvim/commit/241a5556be97bf8a6a33114d54d504b6e469649c))

## [1.2.0](https://github.com/ChmaraX/herdr-nvim/compare/v1.1.0...v1.2.0) (2026-10-08)


### Features

* **comments:** annotate a sub-line character range, not the whole line ([#46](https://github.com/ChmaraX/herdr-nvim/issues/46)) ([d64ae03](https://github.com/ChmaraX/herdr-nvim/commit/d64ae0389a34519896a154f9bd51bc6fb846ef0f))


### Bug Fixes

* **links:** stop file-path handler from grabbing web URLs ([#48](https://github.com/ChmaraX/herdr-nvim/issues/48)) ([02af7db](https://github.com/ChmaraX/herdr-nvim/commit/02af7db660f28faf08f775b179616958826e0230))
* refresh sidebar pane identity on reopen ([#43](https://github.com/ChmaraX/herdr-nvim/issues/43)) ([e3019c8](https://github.com/ChmaraX/herdr-nvim/commit/e3019c8ad6c8fd871db6da8e394e106284bb360a))

## [1.1.0](https://github.com/ChmaraX/herdr-nvim/compare/v1.0.1...v1.1.0) (2026-09-25)


### Features

* auto-clean hidden nvims and add herdr-nvim daemons ([#34](https://github.com/ChmaraX/herdr-nvim/issues/34)) ([#39](https://github.com/ChmaraX/herdr-nvim/issues/39)) ([adf3e51](https://github.com/ChmaraX/herdr-nvim/commit/adf3e51707c5527289773e57f51b0bcff107b07e))
* send a bare file:line reference to the agent ([#33](https://github.com/ChmaraX/herdr-nvim/issues/33)) ([53cef84](https://github.com/ChmaraX/herdr-nvim/commit/53cef84ac58fdd28321939cb19f4f5d73345c1d3))


### Bug Fixes

* **install:** fall back to source build when the prebuilt binary can't run ([#37](https://github.com/ChmaraX/herdr-nvim/issues/37)) ([3ef126f](https://github.com/ChmaraX/herdr-nvim/commit/3ef126f68b443469f6d3c09248380ce18f70fd5b))

## [1.0.1](https://github.com/ChmaraX/herdr-nvim/compare/v1.0.0...v1.0.1) (2026-09-13)


### Bug Fixes

* add Windows support for herdr-nvim ([#30](https://github.com/ChmaraX/herdr-nvim/issues/30)) ([84fdf52](https://github.com/ChmaraX/herdr-nvim/commit/84fdf5246234af46b35c8cc4f328412da06a8bd4))
* sidebar and anchor pane render at stale size until a manual resize ([#31](https://github.com/ChmaraX/herdr-nvim/issues/31)) ([581ea22](https://github.com/ChmaraX/herdr-nvim/commit/581ea220e748127fd8827a12f5074cb17487b2c6))

## [1.0.0](https://github.com/ChmaraX/herdr-nvim/compare/v0.3.0...v1.0.0) (2026-09-03)


### ⚠ BREAKING CHANGES

* **picker:** use fff-search as the default fuzzy engine ([#26](https://github.com/ChmaraX/herdr-nvim/issues/26))

### Features

* **config:** support nvim_env overrides for the sidebar nvim ([#5](https://github.com/ChmaraX/herdr-nvim/issues/5)) ([b67f622](https://github.com/ChmaraX/herdr-nvim/commit/b67f622d674218d5601895f38872b4f8088d16e2))
* **lua:** add :Herdr command + Lua API for annotations (non-breaking) ([#28](https://github.com/ChmaraX/herdr-nvim/issues/28)) ([db5caf9](https://github.com/ChmaraX/herdr-nvim/commit/db5caf93f44d38c684431c3bf90442ae5b9bc639))
* **picker:** use fff-search as the default fuzzy engine ([#26](https://github.com/ChmaraX/herdr-nvim/issues/26)) ([58bad7c](https://github.com/ChmaraX/herdr-nvim/commit/58bad7c02713f28b3ddb496449007d3444d5cdf6))


### Bug Fixes

* open sidebar without shell command echo ([#19](https://github.com/ChmaraX/herdr-nvim/issues/19)) ([c851bc4](https://github.com/ChmaraX/herdr-nvim/commit/c851bc48ab497929eefec805258a887ddd3e2172))
* plumb workspace/tab identity into the nvim daemon ([#29](https://github.com/ChmaraX/herdr-nvim/issues/29)) ([0f43813](https://github.com/ChmaraX/herdr-nvim/commit/0f438138ac1f15da359df669b68207bb0fd88fda))
* support agent_session with kind 'id', fix relative path resolution, and add Antigravity dialect ([#22](https://github.com/ChmaraX/herdr-nvim/issues/22)) ([5e20a40](https://github.com/ChmaraX/herdr-nvim/commit/5e20a4048a461457df995cf121c1a6c39990e95b))

## [0.3.0](https://github.com/ChmaraX/herdr-nvim/compare/v0.2.1...v0.3.0) (2026-08-25)


### Features

* skip agent picker when target is unambiguous ([#17](https://github.com/ChmaraX/herdr-nvim/issues/17)) ([cf31879](https://github.com/ChmaraX/herdr-nvim/commit/cf3187992bbed14f628af045bba1179ba8efeae2))

## [0.2.1](https://github.com/ChmaraX/herdr-nvim/compare/v0.2.0...v0.2.1) (2026-08-20)


### Bug Fixes

* clamp pick-file scrape to herdr's cheap pane-read range ([#11](https://github.com/ChmaraX/herdr-nvim/issues/11)) ([994ff67](https://github.com/ChmaraX/herdr-nvim/commit/994ff67eba25856f77231b93fd1dd35377b5ef3d))

## [0.2.0](https://github.com/ChmaraX/herdr-nvim/compare/v0.1.1...v0.2.0) (2026-08-20)


### Features

* add open-link action and file-path/file-url link handlers ([ce83415](https://github.com/ChmaraX/herdr-nvim/commit/ce83415a504e3b7b8504282d893e33510d53fc02))
* build_candidates merge/dedup/order pipeline ([636256f](https://github.com/ChmaraX/herdr-nvim/commit/636256f03a22133a9fa86042ce15aaebdefb8828))
* claude session JSONL parser over verified fixture shapes ([71b4dcd](https://github.com/ChmaraX/herdr-nvim/commit/71b4dcddc548bd9f06cb066cf2be6e31d55db9ed))
* gather_candidates wires session mining + git status + scrape ([7b11700](https://github.com/ChmaraX/herdr-nvim/commit/7b11700f99efb7a4d2a84ec04640206b6cda2a21))
* hand-rolled ISO-8601 UTC timestamp parser ([ccf3100](https://github.com/ChmaraX/herdr-nvim/commit/ccf31000fce8df49718e0dfa3609efbe6369ed06))
* mine_session dispatcher with newly-created/last-edit reduction ([7c2ff12](https://github.com/ChmaraX/herdr-nvim/commit/7c2ff12ac03b0ec30ec6cbb77d859d08d2cf8827))
* net-change demotion rule for session-edited paths ([1ac9f15](https://github.com/ChmaraX/herdr-nvim/commit/1ac9f1598a17a49ccacb2d080293ba0a0239db61))
* parse clicked link text into (path, line) ([812d8a0](https://github.com/ChmaraX/herdr-nvim/commit/812d8a02681c66b7a3971201f9c0d508b9491ef3))
* parse git log --name-only for session-committed paths ([42de4bd](https://github.com/ChmaraX/herdr-nvim/commit/42de4bd34df90e83841ca3a40cfe4ee43a5a2756))
* parse git status --porcelain for dirty worktree paths ([c39ae89](https://github.com/ChmaraX/herdr-nvim/commit/c39ae89d5ec30a5c1ddd1f0417695b6eaebd1ff6))
* pi session JSONL parser over verified fixture shapes ([c2a83c3](https://github.com/ChmaraX/herdr-nvim/commit/c2a83c3f4222e543da52ce57c7659dcd1f039987))
* **picker:** fuzzy search, repo-wide fallback, and a cleaner cmd+o UI ([5f74f4c](https://github.com/ChmaraX/herdr-nvim/commit/5f74f4c0bf941a3e01506290f63f228f170db4cc))
* replace age with git diff stats, add picker title ([d80755c](https://github.com/ChmaraX/herdr-nvim/commit/d80755ca75718689266b264112b7a910287ced8a))
* resolve clicked paths against pane cwd then git toplevel ([2ed7643](https://github.com/ChmaraX/herdr-nvim/commit/2ed764325f8e8996a1440590ef7865dc71fa90f9))
* sectioned/scrollable picker UI with smart paths, badge, age ([b8a1e7b](https://github.com/ChmaraX/herdr-nvim/commit/b8a1e7b57d7b711243332527ecc9025da9a1bb2b))
* **sidebar:** add panel positioning ([#2](https://github.com/ChmaraX/herdr-nvim/issues/2)) ([40aadea](https://github.com/ChmaraX/herdr-nvim/commit/40aadeab3cef3702ef5e05069181c7168084794f))
* smart-path shortening, relative age, scroll-window math ([94541f2](https://github.com/ChmaraX/herdr-nvim/commit/94541f23094bf38ba6aea095fbdcf31fa7ced71c))
* surface pane agent_session via the Herdr trait ([35e19f9](https://github.com/ChmaraX/herdr-nvim/commit/35e19f97f3069535cd5301786df6221a2aaca42d))
* **ui:** redesign block annotations as sign-column rail + tint ([7956ea5](https://github.com/ChmaraX/herdr-nvim/commit/7956ea5ddc08f120466670d7504f87243c937c5e))
* whole-path case-insensitive filter with highlight spans ([a1cdc4a](https://github.com/ChmaraX/herdr-nvim/commit/a1cdc4abbd77fc3af443b1d7a46d4aa657de38e3))
* wire open-link subcommand into main.rs ([3b9daad](https://github.com/ChmaraX/herdr-nvim/commit/3b9daadbe9815c0d1d741b964a6e1fca56595185))


### Bug Fixes

* exec run.sh with bash, not sh (fixes [#3](https://github.com/ChmaraX/herdr-nvim/issues/3)) ([#4](https://github.com/ChmaraX/herdr-nvim/issues/4)) ([d23731f](https://github.com/ChmaraX/herdr-nvim/commit/d23731fa5c95124d53b006d6ba61b2fa7a404cd9))
* spawn the nvim daemon in the workspace's actual cwd, not inherited ([262bd3b](https://github.com/ChmaraX/herdr-nvim/commit/262bd3bdcc1a89b503261137ec86765f599930cb))
* use 'pane send-text' for paste, 'agent prompt' for send ([#1](https://github.com/ChmaraX/herdr-nvim/issues/1)) ([f9fb6e8](https://github.com/ChmaraX/herdr-nvim/commit/f9fb6e8e77bafbdd932a678ae20f99290c7e8d27))


### Performance Improvements

* merge pane_get calls and batch git diff stats; colorize diff counts ([ed74771](https://github.com/ChmaraX/herdr-nvim/commit/ed747714cbc2c6bdcfda9cfb1bcbe1e2a7e81c35))
