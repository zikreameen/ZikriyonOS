#!/usr/bin/env python3
"""ZikriyonOS QEMU smoke tests.

Boots the ISO on the serial console (-nographic) and runs a list of shell commands,
checking that each expected substring shows up in the output.

usage: python3 tests/smoke.py ZikriyonOS.iso
"""
import os
import pty
import select
import subprocess
import sys
import time

PROMPT = b"zikriyon@ZIKOS:~$ "

# (command, expected substring in the output)
TESTS = [
    ("uname", "7.3.11-ZIKOS"),
    ("echo hello smoke", "hello smoke"),
    ("ls /etc", "os-release"),
    ("cat /etc/os-release", "ZikriyonOS"),
    ("whoami", "zikriyon"),
    ("id", "uid=1000(zikriyon)"),
    ("users", "root"),
    ("man ls", "list directory contents"),
    ("date -u", "UTC"),
    ("df", "/dev"),
    ("lsblk", "sr0"),
    ("mkdir -p /tmp/t/a", ""),
    ("echo abc > /tmp/t/a/f.txt", ""),
    ("cat /tmp/t/a/f.txt", "abc"),
    ("cp /tmp/t/a/f.txt /tmp/t/a/g.txt", "copied"),
    ("mv /tmp/t/a/g.txt /tmp/t/a/h.txt", ""),
    ("ls /tmp/t/a/*.txt", "f.txt"),
    ("grep abc /tmp/t/a/f.txt", "abc"),
    ("wc /tmp/t/a/f.txt", "1 1 4"),
    ("find *.txt /tmp/t/a", "/tmp/t/a/f.txt"),
    ("cat /etc/os-release | grep NAME", "PRETTY_NAME"),
    ("rm -r /tmp/t", ""),
    ("for x in a b; do echo it $x; done", "it b"),
    ("if true; then echo yes; fi", "yes"),
    ("set NAME zik", ""),
    ("echo $NAME", "zik"),
    ("alias hi=echo hello", ""),
    ("hi there", "hello there"),
    ("zikfetch", "ZikriyonOS"),
    ("free", "available"),
    ("uptime", "up "),
    ("log smoke ok", "wrote"),
    ("log", "smoke ok"),
    ("stat /etc/os-release", "Mode:"),
    ("chmod 600 /tmp/t/a/f.txt", ""),
]


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: python3 tests/smoke.py ZikriyonOS.iso")
        return 2
    iso = sys.argv[1]
    if not os.path.exists(iso):
        print("smoke: no such ISO:", iso)
        return 2

    master, slave = pty.openpty()
    env = dict(os.environ)
    env["QEMU_AUDIO_DRV"] = "none"
    qemu = [
        "qemu-system-x86_64",
        "-cdrom", iso,
        "-boot", "d",
        "-m", "512M",
        "-nographic",
        "-no-reboot",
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

    def wait_for(marker, timeout=90):
        nonlocal buf
        end = time.time() + timeout
        while time.time() < end:
            if marker in buf:
                return True
            drain(0.2)
        return marker in buf

    # The ISO default entry boots straight into the ZikD desktop (zikgui). Send 'q'
    # over the console to close the desktop and get the shell prompt.
    if not wait_for(PROMPT, 45):
        os.write(master, b"q\n")
        if not wait_for(PROMPT, 60):
            print("smoke: FAIL — no shell prompt after boot")
            proc.kill()
            return 1

    failed = 0
    for cmd, expect in TESTS:
        before = len(buf)
        os.write(master, cmd.encode() + b"\n")
        drain(1.2)
        got = buf[before:].decode("utf-8", "replace").replace("\r", "")
        ok = (expect == "") or (expect in got)
        if not ok:
            failed += 1
        print("%s  %-40s %s" % ("PASS" if ok else "FAIL", cmd, "" if ok else ("expected: " + expect)))

    os.write(master, b"poweroff\n")
    drain(3)
    try:
        proc.wait(timeout=10)
    except Exception:
        proc.kill()

    total = len(TESTS)
    print("smoke: %d/%d passed" % (total - failed, total))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
