# Sin Zero

A music player for the M5Stack CardputerZero, with 3D sound for headphones and endless music made on the device.

![The first start of Sin Zero: headphones, looks, 3D sound, ENDLESS, EQ and search](docs/intro.gif)

*The intro of the very first start. It is there again any time: H, then Enter.*

## What it does

- **Plays your music** from `~/Music`, sorted into your folders, with search, and in playlists of your own. Every song is rated for sound quality and for how well it suits 3D.
- **Locked songs:** songs that were copied with sudo belong to root, and the app can't open them. It says so, and writes `~/fix-music.sh`, which gives them back to you: run it once with `sh ~/fix-music.sh`. The app itself never needs root.
- **Playlists:** Del on the player puts the song into a playlist. They are in the menu under SONGS, PLAYLISTS, and lie as `.m3u8` files in `~/.local/share/sin-zero/playlists`, so your own can be put there too: UTF-8, one song per line, its path below `~/Music`.
- **Plays:** MP3, M4A, AAC, FLAC, ALAC, WAV, AIFF, OGG, OPUS, WMA, APE, WavPack, TTA, Musepack, DSD (DSF, DFF), AC3, M4B, MKA, WebM, and MP4 without a picture.
- **Remembers:** the last song waits at the place where you left it. Q or Space goes on.
- **3D sound:** songs sound as if speakers stood around you in a room, or as if the music walked around you. For headphones.
- **DJ:** press P and turn the CardputerZero like a record. The song scratches and rewinds with it. It needs the motion sensor, so not on the Lite.
- **Ready-made sounds:** N goes through flat, slowed, nightcore, 8D, concert, bass, voice, old tape and late night.
- **ENDLESS:** focus, lo-fi, calm and sleep music that is made while it plays, with rain, sea, noise and drums to mix in. The page says what research does and doesn't show about each one.
- **YouTube:** press Y, type a song and Enter plays it. It needs Wi-Fi. Each time the page starts up it gets the newest [yt-dlp](https://github.com/yt-dlp/yt-dlp) from its own GitHub and checks it before use.
- **Radio:** RADIO in the menu (Tab) has popular stations from all over the world. Press G and type a name, a genre or a country, and Enter searches. Enter plays, Del saves a station. Saved ones come first, and Del on the player saves too. It needs Wi-Fi. The lists and searches come from [radio-browser.info](https://www.radio-browser.info), which gets your search words and which station you play, and nothing about you; playing connects to the station itself. Radio is live: no jumping, no DJ, no speed or pitch. After a pause it goes on live.
- **EQ and more:** bass, warmth, speed, pitch, stereo width, loudness, and sound tests from 20 Hz to 20 kHz.
- **Songs blend:** the end of a song fades into the start of the next, and silence at the start and the end of a song is left out, never in the middle. SONG CHANGE in the menu, under AUDIO, sets how long, or turns either off.
- **Headphone tuning:** HEADPHONES in the menu, under AUDIO, has 6028 measured headphones. Press G, type the name of yours, and Enter evens out their sound. Enter once more turns it off, to hear the difference. The numbers come from [AutoEq](https://github.com/jaakkopasanen/AutoEq) by Jaakko Pasanen and lie in the app, so it needs no network.
- **Tune by ear:** for headphones that are not in the list, or any others. On the same page, listen to your song in two ways, A and B, and pick the better one: eight rounds, then three blind ones against no tuning, which show whether it helped. A and B are always equally loud, so louder can't win.
- **Behind other apps:** hold Esc while a song plays, and it plays on at Home and in other apps. Open Sin Zero again and you are back at once, without a gap. Pause first to close it for good, or turn off "Play after leaving" in SETTINGS. Paused in the back for ten minutes, it closes by itself. On Gh0st OS, Fn+Tab does the same.
- **Headset buttons:** the buttons on headphones with a wire and a microphone work too. Under SCREEN in the menu, pick Headset button and press Enter: Sin Zero asks for each button twice and learns them. With three buttons they are back, play and next. With one, press once to play or pause, twice for the next song, three times for the one before. Both kinds of headset plugs work, it finds out which one it is. For this it watches the line of the microphone for the jump a button makes, and makes the microphone of the headset quieter while music plays. No sound is kept or sent.
- **Battery saver:** with the screen off and no plug, unused Wi-Fi and Bluetooth rest until the screen comes back.

## Start

![The usual start](docs/start.gif)

## Looks

Press B while a song plays: ring, disc, lines, or the cover of the song. The cover fills the screen, with the song's place on the left and the volume on the right. It comes from the song itself or from cover.jpg, folder.jpg or front.jpg (or .png) beside it; a song without one gets a drawn picture.

![Ring, disc and lines moving to the music](docs/looks.gif)

| Ring | Disc | Lines |
|---|---|---|
| ![Ring](docs/ring.png) | ![Disc](docs/disc.png) | ![Lines](docs/lines.png) |
| **Album art** | **Playlists** | |
| ![The cover of a song over the whole screen](docs/cover.png) | ![Playlists in the menu](docs/playlists.png) | |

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
| **Radio** | **Headphone tuning** | **Song change** |
| ![Radio stations](docs/radio.png) | ![Headphones to pick from](docs/headphones.png) | ![How songs blend](docs/change.png) |
| **Credits** | | |
| ![Credits](docs/credits.png) | | |

## Keys

| Key | Does |
|---|---|
| Q | play, pause |
| W, E | song before, next song; with the radio on: the station before, the next one |
| Del | on the player: add the song to a playlist, or take it out; with the radio on: save the station, or remove it |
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
| B | in a playlist: add songs, Enter for each one |
| Del, twice | in a playlist: take the song out; on the name of a playlist in the menu: delete it, the songs stay |
| R | on the name of a playlist in the menu: another name |
| M | ENDLESS |
| Tab, RADIO | F, X, Enter: choose and play; G: search; Del: save or remove the station; Esc: back |
| Y | YouTube: search and play |
| B or V | next look |
| O | screen off |
| K | back to the player |
| H | help: all keys |
| Esc, held | leave: a song that plays goes on, a paused one closes the app |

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
