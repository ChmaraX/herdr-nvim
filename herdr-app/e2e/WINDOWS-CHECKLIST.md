# Windows checklist (the real app, by hand)

The `windows-real-app` workflow already runs herdr-nvim in the real Herdr
app on a hosted Windows runner: the probe and its app-quit check, the
one-line install, Files, a file opened from the tree and in a tab with no
nvim yet, the picker, Preview with a diagram, `alt-e` pressed, uninstall
byte for byte (Actions > windows-real-app > Run workflow; what it settled is
in [`doc/windows-facts.md`](../../doc/windows-facts.md)). This checklist is
only what a runner can't show: your own profile and keyboard, a browser
download, a window that flashes, and the app's own updater.

For a person on Windows 10 1803+ or 11 with the Herdr app installed. Use plain
PowerShell (5.1 unless a step says 7). No Git Bash, no admin. Keep what each
step says in a folder per run.

```powershell
$ref = "<branch or tag under test>"
$raw = "https://raw.githubusercontent.com/ChmaraX/herdr-nvim/$ref"
$h = "$env:USERPROFILE\.config\herdr-app"   # else the "Home:" line of herdr-app --help
$out = "$env:USERPROFILE\herdr-nvim-proof"; New-Item -ItemType Directory -Force $out | Out-Null
```

## 1. Install in your own profile

1. Keep the state before: `Copy-Item "$h\keys.json" "$out\keys-before.json"`
   and `Copy-Item -Recurse "$h\layouts" "$out\layouts-before"`.
2. In a new PowerShell 5.1 window, with `<ref>` filled in, then again in a
   PowerShell 7 (`pwsh`) window:
   ```powershell
   irm https://raw.githubusercontent.com/ChmaraX/herdr-nvim/<ref>/install.ps1 | iex
   ```
   Keep both outputs. A profile folder with a space or a non-ASCII letter in
   its name is worth noting: the runner's is `C:\Users\runneradmin`.
3. `Compare-Object (Get-Content "$out\keys-before.json") (Get-Content "$h\keys.json")`:
   only herdr-nvim's `alt-e`, `alt-o`, `alt-shift-e` may be added (or
   "kept yours" in the install output where you bound them). Keep the output.

## 2. Mark of the Web from a browser (row 21)

Download the release's `herdr-nvim-app-x86_64-pc-windows-msvc.tar.gz` with a
browser, extract it in Explorer, double-click `bin\herdr-nvim.exe`. Keep:
whether SmartScreen prompted (a screenshot if it did), and the output of
`Get-Item <that exe> -Stream Zone.Identifier`.

## 3. Your keyboard and your eyes

1. Press `alt-e` (Files), `alt-o` (pick), `alt-shift-e` (reveal) on your own
   keyboard layout. Keep: what each did. On a layout with AltGr, also type
   a letter that needs AltGr into nvim and an agent's terminal: it must
   still type.
2. While you open Files, click files in the tree and pick with `alt-o`, watch
   for a console window flashing up (row 19: the runner's screenshots can't
   catch a flash). Note any.
3. The tree on a folder like this, opened as a space with Files shown:
   ```powershell
   $t = "$env:USERPROFILE\herdr-nvim-tree"
   New-Item -ItemType Directory -Force "$t\src", "$t\many", "$t\build" | Out-Null
   1..600 | ForEach-Object { Set-Content "$t\many\f$_.txt" $_ }
   New-Item -ItemType Junction -Path "$t\linked" -Target "$t\src" | Out-Null
   Set-Content "$t\src\a.md" "# a"; Set-Content "$t\secret.txt" "x"; attrib +h "$t\secret.txt"
   Set-Content "$t\.gitignore" "build/"; Set-Content "$t\build\out.js" "1"; git -C $t init -q
   ```
   Check: `linked` shows as a folder and opens to `a.md`; how `secret.txt`
   shows (compare with the app's own Files mod); `many` lists sorted, capped
   with a note; `build` is marked ignored. Then Preview an image outside the
   home folder, `C:\Windows\Web\Wallpaper\Windows\img0.jpg`. Keep a
   screenshot of each.

## 4. Upgrade while nvim runs

With nvim open on an edited buffer, install a newer build:
`& ([scriptblock]::Create((irm $raw/install.ps1))) -App -Bundle <the
herdr-nvim-app-*.tar.gz of a later CI run>` (or `-Version <a newer tag>`).
Check: the open nvim still edits and saves; the runtime store
(`$env:USERPROFILE\.local\share\herdr-nvim\app`, one folder per stamp) keeps
the old runtime while that nvim runs, and the next install after closing it
prunes it. Keep `Get-ChildItem` of the store before, during and after.

## 5. Update the app, then use Files

Update the Herdr app with its own updater, reopen it, and press Files. Check:
the tree and nvim open as before. If the update moved `herdr-app.exe`,
herdr-nvim looks the app up again; keep where the exe was before and after
(`Get-Command herdr-app`).

## 6. Uninstall

``& ([scriptblock]::Create((irm $raw/install.ps1))) -App -Uninstall``, then
`Compare-Object (Get-Content "$out\keys-before.json") (Get-Content "$h\keys.json")`
shows nothing, and the layouts match `$out\layouts-before`.

## 7. WSL mode (facts W1 to W11)

Two checks decide everything. If one fails, stop and send its output:

- **Check 1** (a minute, nothing to install): `herdr-app.exe` answers from
  inside the distro.
- **Check 2** (after both installs): `alt-e` opens nvim and the tree.

The ref under test is a release, or anything else built from a checkout: a
branch, or a pull request as `pull/<number>/head`. Items 3 and 5 have both ways.

Keep every output, and a screenshot of each thing seen.

1. **Check 1.** With the Herdr app open, in any terminal of the distro:
   ```sh
   command -v herdr-app.exe wslpath; echo "$PATH"
   cmd.exe /d /c echo %USERPROFILE%
   herdr-app.exe status
   ```
   `status` must print JSON.
2. Install first (a release needs only the two Neovims):
   - Windows: Git, Rust 1.95+ ([rustup](https://rustup.rs); `rustup update` if
     you have an older one), Build Tools for Visual Studio with "Desktop
     development with C++", Neovim 0.10+;
   - the distro: Git, a C compiler (Ubuntu: `sudo apt install build-essential
     git curl`), Rust 1.95+ (rustup again, inside the distro), Neovim 0.10+
     (Ubuntu 24.04's own is too old; the install below offers to get one).
3. Windows, in PowerShell, with the app open and This computer still Windows.
   A release: step 1's install line. Else build it:
   ```powershell
   $ref = "<branch, or pull/<number>/head>"
   git clone https://github.com/ChmaraX/herdr-nvim "$env:USERPROFILE\herdr-nvim-test"
   cd "$env:USERPROFILE\herdr-nvim-test"
   git fetch origin $ref; git switch --detach FETCH_HEAD
   $env:CARGO_PROFILE_RELEASE_LTO = "false"   # a faster build, in less memory
   cargo build --release
   .\target\release\herdr-nvim.exe app-install
   ```
4. Set Settings › Machines › This computer to the distro, restart the app (it
   offers to install herdr-core there: yes), and make a space on a repo under
   `/home`. Press `alt-e`: a toast says herdr-nvim is not installed in that
   distro.
5. The distro, in a terminal of that space. A release: the README's
   `install.sh … --app` line. Else build it (a second checkout, not the one
   under `/mnt/c`):
   ```sh
   ref='<the same ref>'
   git clone https://github.com/ChmaraX/herdr-nvim ~/herdr-nvim-test
   cd ~/herdr-nvim-test
   git fetch origin "$ref" && git switch --detach FETCH_HEAD
   CARGO_PROFILE_RELEASE_LTO=false cargo build --release
   target/release/herdr-nvim app-install
   ```
   Either way, keep the output of
   `command -v hc; ls -l ~/.local/bin/herdr-nvim; ~/.local/bin/herdr-nvim daemons`
   and restart the app. Don't skip it: the tree that failed in step 4 stays on "No
   folder" until then, and the app may not have `~/.local/bin` on its PATH yet.
6. **Check 2.** Press `alt-e` in that space: nvim and the tree open on the repo.
7. The rest: open a file from the tree, `alt-o` after an agent edited one,
   Preview a Markdown file with a ```` ```mermaid ```` block and an image,
   `<leader>e` in nvim, `o` on a file in the tree (the system's app).
8. An upgrade: leave an unsaved buffer in nvim, then install another version in
   the distro (`install.sh … --app --version <tag>`), or in the checkout
   ```sh
   echo '-- another version' >> plugin/herdr-nvim.lua
   target/release/herdr-nvim app-install
   ```
   and press `alt-e` twice: a toast names `alt-e`, and the nvim is kept with its
   unsaved text. (Saved and reopened, it still isn't replaced: a bug older than
   WSL mode, seen on Linux too.) Save or discard the text.
9. Uninstall, the distro first, with the app open. A release: the README's
   `install.sh … --app --uninstall` line there, then step 6 on Windows. A build:
   ```sh
   cd ~/herdr-nvim-test && target/release/herdr-nvim app-install --uninstall
   ls ~/.local/bin/herdr-nvim   # gone
   cd && rm -rf ~/herdr-nvim-test
   ```
   then set This computer back to Windows, restart the app, and in PowerShell
   install the latest release over the test build:
   ```powershell
   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/ChmaraX/herdr-nvim/main/install.ps1))) -App
   cd $env:USERPROFILE; Remove-Item -Recurse -Force herdr-nvim-test
   ```
   If that release has WSL mode (1.4.0 and older don't), its `install.sh …
   --app` line in the distro brings it back there.
