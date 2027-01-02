#!/usr/bin/env python3
"""ZikriyonOS GUI smoke test: boots the ISO with a VGA device, starts ZikD (gui),
takes screendumps via the QEMU monitor and checks that the desktop is drawn and
that it reacts to input (F1 opens the launcher).

usage: python3 tests/gui_smoke.py ZikriyonOS.iso
"""
import os
import pty
import re
import select
import socket
import subprocess
import sys
import tempfile
import time

PROMPT = b"zikriyon@ZIKOS:~$ "


def read_ppm(path):
    """Parse a binary P6 PPM -> (w, h, bytes)."""
    with open(path, "rb") as f:
        data = f.read()
    # header: P6 <w> <h> <max>\n (whitespace separated)
    parts = []
    i = 0
    while len(parts) < 4:
        while i < len(data) and data[i:i + 1].isspace():
            i += 1
        if data[i:i + 1] == b"#":
            while i < len(data) and data[i:i + 1] != b"\n":
                i += 1
            continue
        j = i
        while j < len(data) and not data[j:j + 1].isspace():
            j += 1
        parts.append(data[i:j])
        i = j
    i += 1  # single whitespace after maxval
    w = int(parts[1])
    h = int(parts[2])
    return w, h, data[i:i + w * h * 3]


def pixel_at(px, width, x, y):
    offset = (y * width + x) * 3
    return tuple(px[offset:offset + 3])


def brightness_stats(px):
    """Return (non-black ratio, mean brightness) of an RGB byte string."""
    n = len(px) // 3
    if n == 0:
        return 0.0, 0.0
    step = max(1, n // 20000)
    lit = 0
    total = 0
    cnt = 0
    for k in range(0, n, step):
        r = px[k * 3]
        g = px[k * 3 + 1]
        b = px[k * 3 + 2]
        v = r + g + b
        total += v
        cnt += 1
        if v > 24:
            lit += 1
    return lit / cnt, total / (cnt * 3)


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: python3 tests/gui_smoke.py ZikriyonOS.iso")
        return 2
    iso = sys.argv[1]
    if not os.path.exists(iso):
        print("gui_smoke: no such ISO:", iso)
        return 2
    tmp = tempfile.mkdtemp(prefix="zikos-gui-")
    mon_path = os.path.join(tmp, "mon.sock")

    master, slave = pty.openpty()
    env = dict(os.environ)
    env["QEMU_AUDIO_DRV"] = "none"
    qemu = [
        "qemu-system-x86_64", "-cdrom", iso, "-boot", "d", "-m", "512M",
        "-nographic", "-no-reboot", "-vga", "std",
        "-monitor", "unix:%s,server,nowait" % mon_path,
    ]
    proc = subprocess.Popen(qemu, stdin=slave, stdout=slave, stderr=slave, env=env)
    os.close(slave)

    buf = b""

    def drain(sec):
        nonlocal buf
        end = time.time() + sec
        while time.time() < end:
            r, _, _ = select.select([master], [], [], 0.2)
            if r:
                try:
                    d = os.read(master, 65536)
                except OSError:
                    return
                if not d:
                    return
                buf += d

    end = time.time() + 45
    while time.time() < end and PROMPT not in buf:
        drain(0.2)
    if PROMPT not in buf:
        # default entry boots the ZikD desktop; 'q' on the console closes it
        os.write(master, b"q\n")
        end = time.time() + 60
        while time.time() < end and PROMPT not in buf:
            drain(0.2)
    if PROMPT not in buf:
        print("gui_smoke: FAIL — no shell prompt after boot")
        proc.kill()
        return 1

    mon = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    for _ in range(20):
        try:
            mon.connect(mon_path)
            break
        except OSError:
            time.sleep(0.2)
    time.sleep(0.3)
    try:
        mon.recv(65536)
    except OSError:
        pass

    def mcmd(c, wait=0.7):
        mon.sendall(c.encode() + b"\n")
        time.sleep(wait)
        try:
            mon.recv(65536)
        except OSError:
            pass

    failed = 0
    os.write(master, b"gui\r")
    drain(4.0)

    # Surface creation and pixel writes are streamed over several bounded IPC
    # frames. Wait for the compositor to present all three samples instead of
    # taking a race-prone screenshot immediately after the GUI command returns.
    app_shot = os.path.join(tmp, "app-surface.ppm")
    expected = [(35, 170, 200), (75, 150, 200), (115, 170, 200)]
    samples = None
    app_ok = False
    app_deadline = time.time() + 18
    while time.time() < app_deadline and not app_ok:
        mcmd("screendump " + app_shot, 0.35)
        try:
            app_w, app_h, app_px = read_ppm(app_shot)
            samples = [
                pixel_at(app_px, app_w, 50, 50),  # surface 0, uncovered area
                pixel_at(app_px, app_w, 70, 55),  # surface 1 above surface 0
                pixel_at(app_px, app_w, 90, 70),  # surface 2 above both lower surfaces
            ]
            app_ok = app_w > 90 and app_h > 70 and all(
                len(sample) == 3 and all(abs(a - b) <= 8 for a, b in zip(sample, target))
                for sample, target in zip(samples, expected)
            )
        except Exception:  # noqa: BLE001
            samples = None
        if not app_ok:
            drain(0.25)
    print("%s  ZDM multi-surface pixels and z-order: %s" % ("PASS" if app_ok else "FAIL", samples))
    if not app_ok:
        failed += 1

    # The probe keeps its surface focused until it receives this real key event.
    # Repeat injection while it starts: UEFI and BIOS framebuffer startup times differ.
    probe_marker = b"ZDS probe exit code: 0"
    probe_deadline = time.time() + 25
    next_key = 0.0
    while time.time() < probe_deadline and probe_marker not in buf:
        now = time.time()
        if now >= next_key:
            mcmd("sendkey a", 0.2)
            # Repeated press/release keeps the pointer event available if
            # the app surfaces finish initializing after the first key.
            mcmd("mouse_button 1", 0.2)
            mcmd("mouse_button 0", 0.2)
            next_key = time.time() + 1.0
        drain(0.2)
    if probe_marker not in buf:
        print("gui_smoke: FAIL — ZDS app surface lifecycle probe did not exit successfully")
        print("GUI diagnostic tail:", buf[-5000:].decode("utf-8", "replace").replace("\\r", ""))
        failed += 1
    else:
        print("PASS  ZDS app surface create/pixels/focus/events/destroy lifecycle")
    shot1 = os.path.join(tmp, "s1.ppm")
    mcmd("screendump " + shot1, 1.0)

    try:
        w, h, px = read_ppm(shot1)
    except Exception as e:  # noqa: BLE001
        print("gui_smoke: FAIL — cannot read screendump:", e)
        proc.kill()
        return 1
    lit, mean = brightness_stats(px)
    ok = w >= 640 and h >= 480 and lit > 0.02
    print("%s  desktop drawn (%dx%d, %.1f%% lit, mean %.1f)" % ("PASS" if ok else "FAIL", w, h, lit * 100, mean))
    if not ok:
        failed += 1

    # The app-surface frame must be a bounded partial redraw, not a full scanout.
    repainted_matches = re.findall(rb"ZDM app repainted pixels: (\d+)", buf)
    regions_matches = re.findall(rb"ZDM app frame regions: (\d+)", buf)
    full_matches = re.findall(rb"ZDM app full redraw: (\d+)", buf)
    repainted = int(repainted_matches[-1]) if repainted_matches else 0
    regions = int(regions_matches[-1]) if regions_matches else 0
    full_redraw = int(full_matches[-1]) if full_matches else 1
    perf_ok = 0 < regions <= 14 and 0 < repainted < w * h and full_redraw == 0
    print("%s  ZDM partial redraw (%d regions, %d/%d pixels, full=%d)" % (
        "PASS" if perf_ok else "FAIL", regions, repainted, w * h, full_redraw
    ))
    if not perf_ok:
        failed += 1

    # F1 opens the launcher. QEMU input delivery can lag the compositor's
    # polling cycle, so retry the idempotent open shortcut and compare complete
    # frames rather than a sparse sample that can miss a small overlay.
    shot2 = os.path.join(tmp, "s2.ppm")
    ok2 = False
    changed = 0
    key_deadline = time.time() + 8
    while time.time() < key_deadline and not ok2:
        mcmd("sendkey f1", 0.35)
        mcmd("screendump " + shot2, 0.5)
        try:
            _, _, px2 = read_ppm(shot2)
            changed = sum(1 for a, b in zip(px, px2) if a != b)
            ok2 = changed > 0
        except Exception:  # noqa: BLE001
            ok2 = False
        if not ok2:
            drain(0.2)
    print("%s  F1 opens the launcher (%d changed channel bytes)" % ("PASS" if ok2 else "FAIL", changed))
    if not ok2:
        # Preserve input-path evidence in CI output to distinguish a visual
        # failure from a key that never reached the window manager.
        diagnostic_lines = [
            line for line in buf.decode("utf-8", "replace").replace("\\r", "").splitlines()
            if "F1" in line or "keyboard=" in line or "pointer=" in line
            or "keyboard FIFO" in line or "ZIN1 input server" in line
            or "evdev" in line or "inputd" in line
        ]
        print("GUI input diagnostics:", diagnostic_lines[-30:])
        failed += 1

    # Launch the standalone Files process from the app launcher and verify
    # its independently submitted ZDS surface appears in the framebuffer.
    files_ok = False
    mcmd("sendkey down", 0.25)
    mcmd("sendkey ret", 0.5)
    files_deadline = time.time() + 25
    files_shot = os.path.join(tmp, "files-app.ppm")
    while time.time() < files_deadline and not files_ok:
        mcmd("screendump " + files_shot, 0.4)
        try:
            fw, fh, fpx = read_ppm(files_shot)
            sample = pixel_at(fpx, fw, 402, 242)
            files_ok = fw >= 900 and fh >= 600 and all(abs(a-b) <= 12 for a,b in zip(sample,(220,105,42)))
        except Exception:  # noqa: BLE001
            files_ok = False
        if not files_ok:
            drain(0.25)
    print("%s  standalone Zikriyon Files process and ZDS surface" % ("PASS" if files_ok else "FAIL"))
    if not files_ok:
        failed += 1
    files_nav_ok = False
    files_preview_ok = False
    if files_ok:
        # The initramfs includes one known Documents folder and Welcome.txt.
        # Enter should navigate into the folder and then open the text preview.
        mcmd("sendkey ret", 0.8)
        files_dir_shot = os.path.join(tmp, "files-directory.ppm")
        mcmd("screendump " + files_dir_shot, 0.4)
        try:
            _, _, dir_px = read_ppm(files_dir_shot)
            files_nav_ok = sum(1 for a, b in zip(fpx, dir_px) if a != b) > 500
        except Exception:  # noqa: BLE001
            files_nav_ok = False
        print("%s  Zikriyon Files opens a directory" % ("PASS" if files_nav_ok else "FAIL"))
        if not files_nav_ok:
            failed += 1
        if files_nav_ok:
            mcmd("sendkey ret", 0.8)
            files_preview_shot = os.path.join(tmp, "files-preview.ppm")
            mcmd("screendump " + files_preview_shot, 0.4)
            try:
                _, _, preview_px = read_ppm(files_preview_shot)
                files_preview_ok = sum(1 for a, b in zip(dir_px, preview_px) if a != b) > 500
            except Exception:  # noqa: BLE001
                files_preview_ok = False
            print("%s  Zikriyon Files previews a text file" % ("PASS" if files_preview_ok else "FAIL"))
            if not files_preview_ok:
                failed += 1
            mcmd("sendkey backspace", 0.6)  # close preview
            mcmd("sendkey backspace", 0.6)  # return to /home
            files_home_shot = os.path.join(tmp, "files-home.ppm")
            mcmd("screendump " + files_home_shot, 0.4)
            _, _, home_px = read_ppm(files_home_shot)
            mcmd("sendkey backspace", 0.6)  # /home is the Files app's navigation boundary
            files_boundary_shot = os.path.join(tmp, "files-home-boundary.ppm")
            mcmd("screendump " + files_boundary_shot, 0.4)
            _, _, boundary_px = read_ppm(files_boundary_shot)
            boundary_ok = home_px == boundary_px
            print("%s  Zikriyon Files stays inside /home" % ("PASS" if boundary_ok else "FAIL"))
            if not boundary_ok:
                failed += 1
        mcmd("sendkey esc", 0.5)
        mcmd("sendkey f1", 0.4)
        for _ in range(3):
            mcmd("sendkey down", 0.2)
        mcmd("sendkey ret", 0.5)
        settings_ok = False
        settings_deadline = time.time() + 25
        settings_shot = os.path.join(tmp, "settings-app.ppm")
        while time.time() < settings_deadline and not settings_ok:
            mcmd("screendump " + settings_shot, 0.4)
            try:
                sw, sh, spx = read_ppm(settings_shot)
                sample = pixel_at(spx, sw, 402, 242)
                settings_ok = sw >= 900 and sh >= 600 and all(abs(a-b) <= 12 for a,b in zip(sample,(210,82,150)))
            except Exception:  # noqa: BLE001
                settings_ok = False
            if not settings_ok:
                drain(0.25)
        print("%s  standalone Settings process and ZDS surface" % ("PASS" if settings_ok else "FAIL"))
        if not settings_ok:
            failed += 1
        mcmd("sendkey esc", 0.5)

    # close the launcher, move focus off the terminal, quit the desktop
    mcmd("sendkey esc", 0.4)
    mcmd("sendkey tab", 0.4)
    mcmd("sendkey esc", 0.6)
    drain(1.0)
    os.write(master, b"poweroff\r")
    drain(2.0)
    try:
        proc.wait(timeout=10)
    except Exception:  # noqa: BLE001
        proc.kill()

    print("gui_smoke: %s" % ("all passed" if failed == 0 else "%d failed" % failed))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
