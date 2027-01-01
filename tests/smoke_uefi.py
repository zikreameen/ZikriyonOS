#!/usr/bin/env python3
"""ZikriyonOS UEFI smoke test: boots the ISO with OVMF and checks the shell prompt.

usage: python3 tests/smoke_uefi.py ZikriyonOS.iso
"""
import glob
import os
import pty
import select
import shutil
import socket
import subprocess
import sys
import tempfile
import time

PROMPT = b"zikriyon@ZIKOS:~$ "


def find_ovmf():
    cands = []
    if os.environ.get("OVMF_CODE"):
        cands.append(os.environ["OVMF_CODE"])
    cands += sorted(glob.glob("/usr/share/OVMF/OVMF_CODE*.fd"))
    cands += sorted(glob.glob("/usr/share/ovmf/OVMF*.fd"))
    cands += sorted(glob.glob("/usr/share/edk2/**/OVMF_CODE*.fd", recursive=True))
    cands += ["/scratch/work/sysroot/usr/share/OVMF/OVMF_CODE.fd"]
    for c in cands:
        if c and os.path.exists(c):
            return c
    return None


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: python3 tests/smoke_uefi.py ZikriyonOS.iso")
        return 2
    iso = sys.argv[1]
    code = find_ovmf()
    if not code:
        print("smoke_uefi: no OVMF firmware found — skipping")
        return 0
    vars_src = code.replace("OVMF_CODE", "OVMF_VARS")
    if not os.path.exists(vars_src):
        print("smoke_uefi: no OVMF_VARS next to", code, "— skipping")
        return 0
    tmp = tempfile.mkdtemp(prefix="zikos-uefi-")
    vars_copy = os.path.join(tmp, "OVMF_VARS.fd")
    mon_path = os.path.join(tmp, "mon.sock")
    shutil.copyfile(vars_src, vars_copy)

    master, slave = pty.openpty()
    env = dict(os.environ)
    env["QEMU_AUDIO_DRV"] = "none"
    qemu = [
        "qemu-system-x86_64",
        "-m", "512M",
        "-nographic",
        "-no-reboot",
        "-drive", "if=pflash,format=raw,readonly=on,file=" + code,
        "-drive", "if=pflash,format=raw,file=" + vars_copy,
        "-cdrom", iso,
        "-boot", "d",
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

    end = time.time() + 60
    while time.time() < end and PROMPT not in buf:
        drain(0.2)
    if PROMPT not in buf:
        # the default GRUB entry boots the ZikD desktop; 'q' on the console closes it
        try:
            os.write(master, b"q\n")
        except Exception:
            pass
        end = time.time() + 120
        while time.time() < end and PROMPT not in buf:
            drain(0.2)
    if PROMPT not in buf:
        print("smoke_uefi: FAIL — no shell prompt after UEFI boot")
        proc.kill()
        return 1

    monitor = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    monitor.settimeout(1)
    for _ in range(30):
        try:
            monitor.connect(mon_path)
            break
        except OSError:
            time.sleep(0.2)
    try:
        monitor.recv(65536)
    except OSError:
        pass

    def mcmd(command, wait=0.5):
        monitor.sendall(command.encode() + b"\n")
        time.sleep(wait)
        try:
            monitor.recv(65536)
        except OSError:
            pass

    failed = 0
    for cmd, expect in [("uname", "7.3.11-ZIKOS"), ("cat /etc/os-release", "ZikriyonOS"), ("whoami", "zikriyon")]:
        before = len(buf)
        os.write(master, cmd.encode() + b"\n")
        drain(1.2)
        got = buf[before:].decode("utf-8", "replace").replace("\r", "")
        ok = expect in got
        if not ok:
            failed += 1
        print("%s  %s" % ("PASS" if ok else "FAIL", cmd))

    # Exercise the ZDS-to-ZDM app surface lifecycle on the UEFI boot path too.
    os.write(master, b"gui\r")
    drain(4.0)
    probe_marker = b"ZDS probe exit code: 0"
    probe_deadline = time.time() + 25
    next_key = 0.0
    pointer_sent = False
    while time.time() < probe_deadline and probe_marker not in buf:
        now = time.time()
        if now >= next_key:
            mcmd("sendkey a", 0.2)
            if not pointer_sent:
                mcmd("mouse_move -520 -320", 0.2)
                mcmd("mouse_button 1", 0.2)
                mcmd("mouse_button 0", 0.2)
                pointer_sent = True
            next_key = time.time() + 1.0
        drain(0.2)
    probe_ok = probe_marker in buf
    print("%s  ZDS app surface lifecycle" % ("PASS" if probe_ok else "FAIL"))
    if not probe_ok:
        print("UEFI diagnostic tail:", buf[-5000:].decode("utf-8", "replace").replace("\\r", ""))
        failed += 1
        proc.kill()
        monitor.close()
        shutil.rmtree(tmp, ignore_errors=True)
        return 1
    os.write(master, b"q\r")
    drain(1.0)

    os.write(master, b"poweroff\n")
    drain(3)
    try:
        proc.wait(timeout=10)
    except Exception:
        proc.kill()
    monitor.close()
    shutil.rmtree(tmp, ignore_errors=True)
    print("smoke_uefi: %s" % ("all passed" if failed == 0 else "%d failed" % failed))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
