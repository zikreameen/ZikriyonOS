# ZikriyonOS ISO — Windows SmartScreen / Defender warning kyun aata hai

## Ye virus nahi hai

ZikriyonOS ka ISO **unsigned** hai (koi paid code-signing certificate nahi) aur naya hai —
Microsoft SmartScreen ka "not commonly downloaded" / "virus detected" warning
**reputation-based** hota hai, malware scan ka result nahi.

Verify karne ke 2 tareeqe:
1. `SHA256SUMS-vX.Y.Z.txt` (har release me) — `Get-FileHash FILE -Algorithm SHA256` se match karo.
2. Source se khud build karo (neeche) — koi binary download hi nahi.

## 100% safe tareeqa: source se build (Windows me WSL ya Linux VM)

```bash
git clone https://github.com/zikreameen/ZikriyonOS
cd ZikriyonOS
# zaroori packages: grub-pc-bin grub-efi-amd64-bin grub-common xorriso mtools gcc make flex bison libssl-dev
scripts/build-kernel.sh        # bzImage (linux 7.3.11-ZIKOS) — ~20-30 min
bash initramfs/build-initramfs.sh
bash scripts/pack-iso.sh       # -> build/ZikriyonOS-vX.iso
```

Har file jo ISO me jaati hai wo repo me hai — koi hidden binary nahi.

## Download bypass (agar aapko warning ke baad bhi chahiye)

Edge: Downloads -> file pe "..." -> **Keep anyway**
Chrome: **More info -> Keep anyway**
PowerShell: `Invoke-WebRequest -Uri <url> -OutFile ZikriyonOS.iso`
ZIP asset: `ZikriyonOS-vX.Y.Z-iso.zip` (ISO ko extract karke use karo)

## Permanent fix

Microsoft SmartScreen warning tab tak aata rahega jab tak:
- file signed na ho (EV code-signing certificate, paid), ya
- file ki reputation build na ho (kai downloads ke baad automatic chali jaati hai).
Isliye har release me SHA256SUMS + ZIP bhi diya jata hai.
