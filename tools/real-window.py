#!/usr/bin/env python3
"""Drives an app's real window on Linux, out of sight, and takes pictures.

It opens the gallery in a compositor of its own that shows nothing on the
screen, and passes it the lines of its input, commands of GPUI Kit's driver:

    tools/real-window.py -- --page components/PowerSearch <<'EOF'
    click label:"Search voyages"
    type crew
    screenshot target/shots/typed.png
    key enter
    EOF

`type` and `key` go to what has focus; `key` edits no text in a real window,
so `press BackSpace` sends a key as the keyboard does, by its XKB name
(`Delete`, `Left`, `Return`). `find role:button` lists elements, and
`click label:Save`, `drag`, `scroll`, `wait 500` and the rest are in GPUI
Kit's guide "Driving an app". Each command shows the driver's reply; the first
to fail ends the run. Another app takes its place with, for example,
`--app "cargo run -p gpui-asterism --features driver --example desktop"`.

It needs labwc (or another wlroots compositor, `--compositor`), grim and wtype.
"""

import argparse
import json
import os
import pathlib
import shlex
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
GALLERY = "cargo run --quiet --features driver --"


def compositor(name, runtime):
    env = {k: v for k, v in os.environ.items() if k not in ("DISPLAY", "WAYLAND_DISPLAY")}
    env |= {
        "XDG_RUNTIME_DIR": runtime,
        # None of the person's own settings.
        "XDG_CONFIG_HOME": runtime,
        "WLR_BACKENDS": "headless",
        "WLR_LIBINPUT_NO_DEVICES": "1",
    }
    log = open(f"{runtime}/compositor.txt", "w")
    process = subprocess.Popen([name], env=env, stdout=log, stderr=log)
    for _ in range(100):
        sockets = [p for p in pathlib.Path(runtime).glob("wayland-*") if p.suffix != ".lock"]
        if sockets:
            return process, env | {"WAYLAND_DISPLAY": sockets[0].name}
        time.sleep(0.1)
    process.kill()
    sys.exit(f"{name} did not start: {pathlib.Path(log.name).read_text()}")


def ask(app, line):
    app.stdin.write(line + "\n")
    app.stdin.flush()
    while reply := app.stdout.readline():
        # The app may print lines of its own.
        if reply.startswith('{"ok":'):
            return json.loads(reply)
        print(reply, end="")
    sys.exit(f"the app ended at: {line}")


def main():
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    parser.add_argument("--app", default=GALLERY, help="the command that runs the app")
    parser.add_argument("--compositor", default="labwc")
    parser.add_argument("--size", default="1200x800", help="the size of the window")
    parser.add_argument("args", nargs="*", help="arguments for the app, after --")
    options = parser.parse_args()
    for tool in (options.compositor, "grim", "wtype"):
        if not shutil.which(tool):
            sys.exit(f"{tool} is not installed")

    with tempfile.TemporaryDirectory() as runtime:
        server, env = compositor(options.compositor, runtime)
        app = None
        # Without a keyboard no window is the active one, and GPUI reports
        # focus only there. This one is held for an hour, and types nothing.
        keyboard = subprocess.Popen(["wtype", "-s", "3600000"], env=env)
        try:
            app = subprocess.Popen(
                shlex.split(options.app) + options.args,
                cwd=ROOT,
                env=env | {"GPUI_KIT_DRIVER": "stdin", "GPUI_KIT_DRIVER_SIZE": options.size},
                stdin=subprocess.PIPE,
                stdout=subprocess.PIPE,
                text=True,
            )
            ask(app, "wait 1000")
            for line in map(str.strip, sys.stdin):
                if not line or line.startswith("#"):
                    continue
                if line.startswith("screenshot "):
                    # GPUI cannot read a window back on Linux.
                    path = ROOT / line.split(maxsplit=1)[1]
                    path.parent.mkdir(parents=True, exist_ok=True)
                    # What the last command moved has come to rest.
                    ask(app, "wait 400")
                    subprocess.run(["grim", path], env=env, check=True)
                    print(path)
                    continue
                if line.startswith("type "):
                    # The driver's own typing reaches no field of a real window.
                    text = line.split(maxsplit=1)[1]
                    subprocess.run(["wtype", "-d", "20", "--", text], env=env, check=True)
                    reply = ask(app, "wait 100")
                elif line.startswith("press "):
                    key = line.split(maxsplit=1)[1]
                    subprocess.run(["wtype", "-k", key], env=env, check=True)
                    reply = ask(app, "wait 100")
                else:
                    reply = ask(app, line)
                print(f"{line}: {json.dumps(reply, ensure_ascii=False)}")
                if not reply["ok"]:
                    sys.exit(1)
        finally:
            for process in (app, keyboard, server):
                if process:
                    process.terminate()
                    process.wait()


main()
