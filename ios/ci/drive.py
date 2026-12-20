import json
import subprocess
import sys
import time

SHOTS = sys.argv[1]
WAIT = 0.8


def idb(*args):
    answer = subprocess.run(["idb", *args], capture_output=True, text=True)
    if answer.returncode != 0:
        raise SystemExit(f"idb {' '.join(args)}: {answer.stderr.strip()[:300]}")
    return answer.stdout


def elements():
    for _ in range(30):
        try:
            found = json.loads(idb("ui", "describe-all", "--json", "--nested"))
            break
        except SystemExit as problem:
            last = problem
            time.sleep(1)
    else:
        raise last
    flat = []

    def walk(items):
        for item in items:
            flat.append(item)
            walk(item.get("children") or [])

    walk(found if isinstance(found, list) else [found])
    return flat


def find(label, timeout=20, field=False):
    end = time.time() + timeout
    while time.time() < end:
        found = []
        for item in elements():
            text = (item.get("AXLabel") or "") + " " + (item.get("AXValue") or "")
            kind = item.get("type") or item.get("role") or ""
            if label in text and (not field or "TextField" in kind or "TextView" in kind):
                found.append((("Button" not in kind) + (label != text.strip()), item))
        if found:
            return min(found, key=lambda entry: entry[0])[1]
        time.sleep(0.5)
    raise SystemExit(f"did not find {label!r}")


def fill(label, text, clear=0):
    tap(label, field=True)
    for _ in range(clear):
        idb("ui", "key", "42")
    type_text(text)


def tap(label, timeout=20, field=False):
    frame = find(label, timeout, field)["frame"]
    idb("ui", "tap", str(int(frame["x"] + frame["width"] / 2)), str(int(frame["y"] + frame["height"] / 2)))
    time.sleep(WAIT)


def type_text(text):
    idb("ui", "text", text)
    time.sleep(WAIT)


def close_sheet():
    idb("ui", "tap", "200", "120")
    time.sleep(WAIT)


def swipe_back():
    idb("ui", "swipe", "5", "400", "300", "400", "--duration", "0.3")
    time.sleep(WAIT)


count = [0]


def shot(name):
    count[0] += 1
    time.sleep(1.5)
    subprocess.run(["xcrun", "simctl", "io", "booted", "screenshot", f"{SHOTS}/{count[0]:02d}-{name}.png"], check=True)


def step(name, act):
    try:
        act()
    except (SystemExit, subprocess.CalledProcessError) as problem:
        print(f"step {name} failed: {problem}", flush=True)
        shot(f"failed-{name}")


def flow():
    shot("start")
    step("homeserver", lambda: (fill("matrix.org", "http://localhost:8008", clear=12), tap("Continue")))
    shot("login")
    step("credentials", lambda: (fill("Your username", "alice"), fill("Password", "alice"), tap("Log in")))
    time.sleep(6)
    step("notifications", lambda: tap("Not now"))
    shot("rooms")
    step("direct", lambda: tap("bob"))
    shot("direct")
    step("composer", lambda: (tap("Message bob"), type_text("Hello from the simulator"), tap("Send")))
    shot("sent")
    step("emoji", lambda: tap("Emoji, GIFs and stickers"))
    shot("picker")
    step("close picker", close_sheet)
    step("members", lambda: tap("Members"))
    shot("members")
    step("leave members", swipe_back)
    step("leave chat", swipe_back)
    step("space", lambda: tap("Kova Club"))
    shot("space")
    step("general", lambda: tap("General"))
    shot("chat")
    step("edits", lambda: tap("Edited"))
    shot("edits")
    step("profile", lambda: tap("Profile of bob"))
    shot("profile")
    step("close profile", close_sheet)
    step("menu", lambda: tap("Room menu"))
    shot("room-menu")
    step("room settings", lambda: tap("Room settings"))
    shot("room-settings")
    step("leave settings", swipe_back)
    step("leave chat", swipe_back)
    step("settings", lambda: tap("Settings"))
    shot("settings")


flow()
