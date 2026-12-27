# Sin Zero

A music player for the M5Stack CardputerZero, with 3D sound for headphones and endless music made on the device.

![The first start of Sin Zero: headphones, looks, 3D sound, ENDLESS, EQ and search](docs/intro.gif)

*The intro of the very first start. It is there again any time: H, then Enter.*

## What it does

- **Plays your music** from `~/Music`, sorted into your folders, with search. Every song is rated for sound quality and for how well it suits 3D.
- **Plays:** MP3, M4A, AAC, FLAC, ALAC, WAV, AIFF, OGG, OPUS, WMA, APE, WavPack, TTA, Musepack, DSD (DSF, DFF), AC3, M4B, MKA, WebM, and MP4 without a picture.
- **Remembers:** the last song waits at the place where you left it. Q or Space goes on.
- **3D sound:** songs sound as if speakers stood around you in a room, or as if the music walked around you. For headphones.
- **DJ:** press P and turn the CardputerZero like a record. The song scratches and rewinds with it. It needs the motion sensor, so not on the Lite.
- **Ready-made sounds:** N goes through flat, slowed, nightcore, 8D, concert, bass, voice, old tape and late night.
- **ENDLESS:** focus, lo-fi, calm and sleep music that is made while it plays, with rain, sea, noise and drums to mix in. The page says what research does and doesn't show about each one.
- **YouTube:** press Y, type a song and Enter plays it. It needs Wi-Fi. Each time the page starts up it gets the newest [yt-dlp](https://github.com/yt-dlp/yt-dlp) from its own GitHub and checks it before use.
- **EQ and more:** bass, warmth, speed, pitch, stereo width, loudness, and sound tests from 20 Hz to 20 kHz.
- **Battery saver:** with the screen off and no plug, unused Wi-Fi and Bluetooth rest until the screen comes back.

## Start

![The usual start](docs/start.gif)

## Looks

Press B while a song plays: ring, disc or lines.

![Ring, disc and lines moving to the music](docs/looks.gif)

| Ring | Disc | Lines |
|---|---|---|
| ![Ring](docs/ring.png) | ![Disc](docs/disc.png) | ![Lines](docs/lines.png) |

## DJ

Press P, then turn the device.

![The record while it is turned back](docs/dj.png)

## Screens

| Menu | Song folders | Songs |
|---|---|---|
| ![Menu](docs/menu.png) | ![Song folders](docs/folders.png) | ![Songs](docs/songs.png) |
| **ENDLESS** | **3D sound** | **EQ** |
| ![ENDLESS](docs/endless.png) | ![3D sound](docs/3d.png) | ![EQ](docs/eq.png) |
| **Tone** | **Sound tests** | **Hearing range** |
| ![Tone](docs/tone.png) | ![Sound tests](docs/tests.png) | ![Hearing range](docs/hearing.png) |
| **Settings** | **All keys** | **Song number** |
| ![Settings](docs/settings.png) | ![All keys](docs/help.png) | ![A song number being typed](docs/number.png) |
| **Credits** | | |
| ![Credits](docs/credits.png) | | |

## Keys

| Key | Does |
|---|---|
| Q | play, pause |
| W, E | song before, next song |
| Z, C | 10 seconds back, forward |
| S, D, A | quieter, louder, mute |
| 0 to 9 | type the number of a song in its folder, Enter goes there at once |
| R | repeat: all songs of the folder, this song, off |
| J | shuffle on, off |
| P | DJ: turn the device like a record; a hard flick to the left rewinds |
| N | sound presets: flat, slowed, nightcore, 8D, concert, bass, voice, old tape, late night, off |
| G | sleep timer: 15, 30, 60 minutes, off |
| Tab | menu |
| L, G | songs, search in the songs |
| M | ENDLESS |
| Y | YouTube: search and play |
| B or V | next look |
| O | screen off |
| K | back to the player |
| H | help: all keys |
| Esc, held | close |

## Install

```sh
sudo apt install ./sin-zero_VERSION_arm64.deb
```

## Build

Needs Rust with the target `aarch64-unknown-linux-musl`, and `dpkg-deb`.

```sh
./build-deb.sh
cargo test --release
```

## Licence

MIT, see `LICENSE`. The fonts, the drum sounds and the ear measurements have their own licences, in `LICENSES/`.
