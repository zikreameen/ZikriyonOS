# ZikriyonOS 5.5.0 — setup: first-boot wizard

## Naya

- **`setup`** — first-boot wizard (4 sawaal, Enter = default, Ctrl+C = cancel):
  1. **hostname** — default current (`ZIKOS`), `sethostname` turant lagta hai
     (prompt bhi badal jata hai: `zikriyon@edge-pc1:~$`)
  2. **timezone** — 1..5 choose (IST/UTC/+03/+09/-05) ya raw offset (+05:30)
     → `/etc/timezone`
  3. **gui autostart?** [y/N] → `/etc/autogui`
  4. **ZikDM login?** [y/N] → `/etc/zikdm`
- Aakhir me tip: `mount` + `persist` se settings reboot ke baad bhi rehte hain.
- (Partition-table installer + BIOS disk boot abhi bhi pending — agla milestone.)

## Verify (QEMU, serial console)

```
setup -> edge-pc1 -> 2 -> y -> y
hostname: edge-pc1   (prompt: zikriyon@edge-pc1:~$)
cat /etc/timezone -> +00:00 ; /etc/autogui + /etc/zikdm bane
```
transcript: docs/qemu-boot-test-v5.5.0.txt
