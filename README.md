# RP2350_Beacon_Decoder

A standalone receiver for amateur radio digital beacons, running on a Raspberry Pi Pico 2. Feed it
audio from a receiver and it decodes every transmission period by itself, showing the results on a
touch screen and over USB serial. No PC is needed once it is set up.

> **Note:** this needs a **Raspberry Pi Pico 2 (RP2350)**. It will not run on an original
> Pico (RP2040).

The hardware is the same as for the [RP2040_OOK48](https://github.com/g4eml/RP2040_OOK48) project,
with a Pico 2 fitted in place of the Pico.

## Features

- Decodes **Q65** (15, 30 and 60 s periods, submodes A to E), **JT4** (A to G), **JT65** (A to C)
  and **PI4**.
- **AP (a priori) messages**: up to three expected messages help weak decodes. A list of up to 50
  is kept on the SD card.
- **CW ID**: reads the beacon's Morse identification, sent by frequency shift or on-off keying.
- **Identify**: listens for one minute and works out an unknown beacon's mode, period and
  submode, then switches to it.
- **Touch-screen display** (ILI9488, 480 x 320) for the decodes, the clock and all settings.
- **GPS timing** from NMEA and PPS, or a time sync from a PC, or the clock set by hand.
- **Save audio**: saves the last capture to the SD card as a WAV file.
- Settings are kept in flash. It starts decoding by itself at power-up as soon as it has the time.
- Full control and a decode log over the USB serial port.

## Hardware requirements

| Part | Connection |
|---|---|
| Raspberry Pi Pico 2 (RP2350) | |
| Receiver audio input | GPIO28 (pin 34), through a coupling capacitor and a half-rail bias network (two equal resistors from 3V3 to AGND). Audio ground to AGND (pin 33). |
| SD card (FAT16 or FAT32), on SPI1 | SCK GPIO10, MOSI (card DI) GPIO11, MISO (card DO) GPIO12, CS GPIO22 |
| ILI9488 320 x 480 LCD, on SPI1 (shared with the SD card) | CS GPIO9, DC GPIO8, RESET GPIO15, backlight GPIO18 |
| XPT2046 touch controller, on SPI1 | CS GPIO16 |
| GPS module (optional) | GPS TX to GPIO5 (UART1 RX); PPS to GPIO3 |

- The SD card is required: every period's audio is written to it before decoding.
- The display is recommended. Without it, everything can still be done over USB serial.
- Without a GPS, the time can be set from a Windows PC (`tools/q65time.ps1`) or by hand.
- Set the receiver's audio level so that band noise reads about 20 to 100 mV rms. Type `l` in a
  serial terminal to see the level.

## Simple UF2 install

1. Download `q65rx.uf2` from the
   [latest release](https://github.com/g4eml/RP2350_Beacon_Decoder/releases/latest).
2. Hold the **BOOTSEL** button on the Pico 2 and plug it into a PC. A drive called `RP2350`
   appears.
3. Copy `q65rx.uf2` onto the drive. The Pico restarts and runs the decoder. It shows up on the PC
   as a USB serial port.

First use:

1. **Calibrate the touch screen.** Touch the screen, then touch the three crosses as they appear.
2. **Set the mode.** Tap **Menu** to choose the mode, period and submode, CW ID and AP messages.
   If you don't know the beacon's mode, use **Identify**.
3. **Set the time.** Use one of these:
   - **GPS:** with a GPS fix and PPS, the time is set automatically.
   - **Windows PC:** run `powershell -ExecutionPolicy Bypass -File q65time.ps1 -Port COMn -Sync`
     (from the `tools` folder), where `COMn` is the Pico's port.
   - **By hand:** tap the clock at the top left at the exact start of a minute. The clock is set
     to 00:00:00.

Decoding starts as soon as the time is set. Each decode is listed on screen and printed on the
serial port. Over serial, press Enter in any terminal program to see the status and the full list
of commands. For example, `m30B` sets Q65-30B and `xCQ GB3MHZ JO02` adds an AP message.

## Building from source

The firmware is written in Rust. The build works on Linux, macOS and Windows.

### Tools required

- **Git**, to download the source.
- **rustup**, from <https://rustup.rs>. The build installs the correct Rust version and the Pico 2
  target itself, from `rust-toolchain.toml`.
- **A C linker for the PC.** Part of the build runs on the PC.
  - Linux (Debian/Ubuntu): `sudo apt install build-essential`
  - macOS: `xcode-select --install`
  - Windows: Visual Studio Build Tools with "Desktop development with C++". The rustup installer
    offers to install it.
- **Python 3**, to convert the build output into a UF2 file. Only the standard library is used.
- **Internet access** for the first build, to download the toolchain and libraries.

No Arm compiler, Pico SDK or picotool is needed.

### Build

```sh
git clone https://github.com/g4eml/RP2350_Beacon_Decoder.git
cd RP2350_Beacon_Decoder/firmware
cargo build --release
cd ..
python3 tools/elf2uf2.py firmware/target/thumbv8m.main-none-eabihf/release/q65rx q65rx.uf2
```

On Windows, use `python` or `py` instead of `python3`.

If `cargo` reports that the toolchain is not installed, run `rustup toolchain install` in the
`RP2350_Beacon_Decoder` folder, then build again.

The result is `q65rx.uf2`. Flash it as described in [Simple UF2 install](#simple-uf2-install).

### Source layout

| Folder | Contents |
|---|---|
| `firmware/` | The Pico 2 firmware: `src/bin/q65rx.rs` (the receiver), the LCD and touch drivers, and the audio filter coefficients |
| `rxlib/` | Audio filtering, clock, GPS parser, CW ID decoder, JT modes and mode identify |
| `decoder/` | The Q65 decoder (`q65beacon` and `mfsk-core`) and the JT4 / JT65 / PI4 decoders (`jtmodes`) |
| `tools/` | `elf2uf2.py` (makes the UF2 file) and `q65time.ps1` (sets the clock from a Windows PC) |

## How it works

1. **Audio capture.** The RP2350's ADC samples the audio at 96 kHz, using DMA. A timer interrupt
   every 2 ms filters it and reduces the sample rate to 8 kHz, 16-bit.
2. **Timing.** The Pico keeps UTC from its microsecond timer. A GPS sets the clock every second
   from the PPS edge and the NMEA time. The timer's error is measured, corrected and saved in
   flash, so the clock holds its time well between syncs.
3. **Recording.** Recording starts exactly on each period boundary (every 15, 30 or 60 s). The
   period's audio is buffered in RAM and written to a file on the SD card.
4. **Decoding.** Each finished period is decoded while the next one records. Q65 uses the decoder
   from the IC-705 / IC-9700 Q65 app. It tries a blind decode first, then checks against the AP
   messages if that fails. JT4, JT65 and PI4 have their own decoders. They read the audio back
   from the card in small pieces, so they fit in the Pico's 520 KB of RAM.
5. **CW ID.** In the period after a decode, the audio is checked for the beacon's Morse
   identification.
6. **Display.** The Pico's second core runs the screen and touch, so the display responds even
   during a decode.

The processor runs at 250 MHz with the core voltage raised slightly (1.15 V). This is above the
200 MHz that Raspberry Pi specifies, but it has run without errors in testing.

## Licence

GPL-3.0-or-later (see `LICENSE`), as required by the decoder libraries it uses.
`firmware/memory.x` is from the rp-hal examples (MIT/Apache-2.0).
