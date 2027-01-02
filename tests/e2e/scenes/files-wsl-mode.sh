#!/usr/bin/env bash
# side: app
# Scene: the Herdr app on Windows with This computer = Ubuntu (WSL), #114.
# Files (alt-e there, cmd-e's key in this Linux app) in a space on a Linux
# folder opens the tab's nvim on that folder.
#
# A STAND-IN, not Windows: the box has only the Linux app. Setup
#   - puts the installed mods behind the answers the app gives a mod in WSL
#     mode (its mod docs, 0.1.21, and the issue): platform "windows",
#     settings().wsl, a C:\ appHome(), exec() through `env --` in the distro;
#   - leaves the app home the Windows install's: a herdr-nvim.exe, no Linux one;
#   - has scripts for the Windows programs a distro reaches (cmd.exe,
#     herdr-app.exe) and for wslpath;
#   - runs herdr-nvim's own install inside that distro, which puts the
#     herdr-nvim the mods run on PATH. It is told where herdr-app.exe is: this
#     box also has a Linux herdr-app, which it would find first
#     (tests/wsl_install.rs has it find the Windows app by itself).
# The key, the mods, the install, nvim and its callbacks are real.
# Before: a toast, "env: 'C:\...\herdr-nvim.exe': No such file or directory".
#   tests/e2e/box scene <item> tests/e2e/scenes/files-wsl-mode.sh --run after
set -euo pipefail
W=$HOME/wsl
WIN='C:\Users\box\.config\herdr-app'
case ${1:?setup, play, check or crop} in
  setup)
    . /home/box/app/env
    real=$HERDR_APP_HOME
    mkdir -p "$W/bin" "$W/c/Users/box/.config"
    ln -sfn "$real" "$W/c/Users/box/.config/herdr-app"
    rm -rf ~/.config/herdr-app # the distro has no app of its own
    cat >"$W/bin/cmd.exe" <<'EOF'
#!/bin/sh
printf 'C:\\Users\\box\r\n' | iconv -f UTF-8 -t UTF-16LE
EOF
    cat >"$W/bin/wslpath" <<EOF
#!/bin/sh
[ "\$1" = -u ] && [ "\$2" = 'C:\\Users\\box' ] && echo "$W/c/Users/box"
EOF
    cat >"$W/bin/herdr-app.exe" <<'EOF'
#!/bin/sh
# WSL hands a Windows program only the variables WSLENV names.
case ":${WSLENV:-}:" in *:HERDR_APP_HOME/p:*) ;; *) unset HERDR_APP_HOME ;; esac
exec herdr-app "$@"
EOF
    cat >"$W/run" <<EOF
#!/bin/sh
# What the app's exec() does in WSL mode: the command, in the distro.
printf '%s\n' "\$*" >>"$W/exec.log"
export PATH="\$PATH:$HOME/.local/bin:$W/bin" WSL_DISTRO_NAME=Ubuntu
exec env -- "\$@"
EOF
    chmod +x "$W"/bin/* "$W/run"
    # Before the mods are put behind the stand-in: a herdr-nvim that doesn't know
    # WSL mode installs the mods anew here.
    env -u HERDR_APP_HOME -u HERDR_APP_BIN XDG_RUNTIME_DIR=/tmp/xdg \
      "$W/run" /opt/herdr-nvim/bin/herdr-nvim app-install --app-bin "$W/bin/herdr-app.exe" ||
      echo "the install in the distro failed" # check says what the person sees then
    mv "$real/mods/herdr-nvim/bin/herdr-nvim" "$real/mods/herdr-nvim/bin/herdr-nvim.exe"
    for mod in herdr-nvim herdr-nvim-header; do
      dir=$real/mods/$mod
      id=$(sed -n 's|^export \* from "\./gen/\([^/]*\)/main.js";|\1|p' "$dir/main.js")
      [ -n "$id" ]
      cp -r "$dir/gen/$id" "$dir/gen/${id}wsl"
      find "$dir/gen/${id}wsl" -name '*.js' -exec sed -i 's|from "herdr"|from "./wsl-stand-in.js"|' {} +
      cat >"$dir/gen/${id}wsl/wsl-stand-in.js" <<EOF
import * as herdr from "herdr";
export * from "herdr";
const WIN = String.raw\`$WIN\`, REAL = "$real";
// The app itself reads Windows paths; here they are the real app home's.
const here = (p) => {
  const s = String(p).replace(/\\\\/g, "/"), w = WIN.replace(/\\\\/g, "/");
  return s.startsWith(w) ? REAL + s.slice(w.length) : p;
};
export const window = () => { const w = herdr.window(); return w && { ...w, platform: "windows" }; };
export const settings = () => ({ ...herdr.settings(), wsl: "Ubuntu" });
export const appHome = () => WIN;
export const exec = (cmd, args = [], opts) => herdr.exec("$W/run", [cmd, ...args], opts);
export const readTextFile = (p, o) => herdr.readTextFile(here(p), o);
export const watchFolder = (p) => herdr.watchFolder(here(p));
EOF
    done
    for mod in herdr-nvim-header herdr-nvim; do # the app reloads a mod when its main.js changes
      sed -i 's|/gen/\([^/]*\)/|/gen/\1wsl/|' "$real/mods/$mod/main.js"
    done
    app space ~/demo >/dev/null
    app until 'app hc ls --json | grep -q live' 10
    app until "grep -q app-config '$W/exec.log'" 20 # the reloaded mod runs in "WSL"
    sleep 2
    ! app nvim
    ;;
  play)
    sleep 1
    app key e Super_L
    sleep 2
    app shot "$SCENE_OUT/pressed.png" >/dev/null # the toast, while it shows
    sleep 3
    if app dialog; then app key Escape; fi # the first nvim's welcome card
    sleep 2
    ;;
  check)
    echo "ran in the distro:"; cut -d' ' -f1,2 "$W/exec.log" | sort | uniq -c
    app until 'app nvim' 15 ||
      { echo "FAIL in WSL mode the Files key opens no nvim in a space on a Linux folder"; exit 1; }
    cwd=$(app eval 'getcwd(-1, -1)' || echo '?')
    [ "$cwd" = "$HOME/demo" ] ||
      { echo "FAIL in WSL mode the Files key opens nvim in $cwd, not in the space's Linux folder"; exit 1; }
    self=$(app eval '$HERDR_NVIM_SELF' || echo '?')
    case $self in
      "$HOME"/*/herdr-nvim/wsl/bin/herdr-nvim) ;;
      *) echo "FAIL in WSL mode nvim's own keys run $self, not the herdr-nvim installed in the distro"; exit 1 ;;
    esac
    echo "ok: nvim opened in $cwd; its callbacks run $self"
    ;;
  crop) echo '1000:780:280:40' ;;
esac
