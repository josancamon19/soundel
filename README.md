<img align="right" src="assets/claudia.gif" width="92" height="108" alt="Claudia dancing to the beat">

# soundel

Generative focus soundscapes in your terminal, modeled on Endel's Focus. Everything is
synthesized live on your machine: offline, endless, no account. No Endel audio or code is
included; their streams were only measured to calibrate the engine.

## Install

```sh
cargo install --path . --root ~/.local    # puts `soundel` in ~/.local/bin
```

## Use

```sh
soundel                        # Focus, until you press q
soundel focus --timer          # Pomodoro: 25 min focus, 5 min break, long break after 4
soundel focus --for 90m        # fades out after 90 minutes
soundel reading                # same pulse as Focus, less melody
soundel study                  # lo-fi beats
soundel deep                   # minimal techno
soundel noise --color brown    # deep, brown, pink, grey, white, blue, violet, green
soundel tones --freq 432       # pentatonic pad tuned to a frequency (default 528 Hz)
soundel binaural --beat 14     # binaural beat (default 40 Hz); headphones only
soundel relax                  # beatless; also what plays during timer breaks
soundel chime start            # cue sounds: start, end, break, done
soundel render focus --for 10m -o focus.wav
soundel focus --no-ui &        # background; stop with kill or fg + Ctrl-C
```

While playing:

| Key | Does |
|---|---|
| ← → | Fluid ↔ Structured (noise: darker ↔ brighter) |
| ↑ ↓ | Easy ↔ Intense (noise: still ↔ moving) |
| + − | volume |
| space or p | pause or resume |
| r | switch between Focus and Reading |
| b | previous section |
| n | next section |
| q | quit (fades out) |

Useful options: `-x`/`-y` set the tunepad (0–1), `--hour` pretends it's another time of day,
`--heart-rate 66` sets Focus or Reading to twice your resting heart rate, `--seed` reproduces a session,
`--work/--break/--long-break/--rounds` shape the timer. `soundel --help` lists everything.

## Reading

Run `soundel reading` or press **r** during Focus. The lead and arpeggios fade down 6 dB
and the counter-melody fades out. The chords, bass, drums and timer keep going. Press
**r** again to bring the full mix back. Timer breaks still play Relax.

To compare the same passage, use the same seed and hour for both renders.

```sh
soundel render focus   --seed 1 --hour 12 --for 2m -o focus.wav
soundel render reading --seed 1 --hour 12 --for 2m -o reading.wav
```

## Noise

Use ← and → to move from Deep through Brown, Pink, Grey and White to Blue.
Green and Violet are separate choices with `--color`. At startup Soundel uses
[K-weighted power](https://www.itu.int/rec/R-REC-BS.1770/en) to match the colors to Deep
at your sample rate. It also measures how much neighboring colors overlap, so the
volume stays steadier between them. The ↑ and ↓ keys still control the slow swells.

## AirPods on macOS

Soundel joins Now Playing automatically, even with `--no-ui`. When Soundel is the active
player, use the [AirPods Pro stem controls](https://support.apple.com/guide/airpods/use-controls-and-gestures-with-your-airpods-devb2c431317/web)
or your Mac's media keys.

| Press | Action |
|---|---|
| Once | Pause or resume |
| Twice | Move to the next section on the next bar |
| Three times | Return to the previous section on the next bar |

Focus, Reading and Relax recall arrangements, Study recalls chord progressions, and Deep recalls
rhythms. Noise, Tones and Binaural play continuously and only offer playback controls.

Pausing fades to silence and holds the music, Pomodoro timer and `--for` countdown.
Soundel also honors pause and resume commands from Automatic Ear Detection. A media
Stop leaves the session ready to resume. Press `q` or Ctrl-C to quit. To leave Now Playing
to another app, run `soundel --no-media-controls`.

## Claudia

[Claudia](https://claudia.gallery/), the pop singer from the music videos made with Claude, dances
next to the panel in her desktop-dancer look: black bob with one clay-orange streak, star clip,
holographic silver dress, white platform boots. She waves hello as playback starts, then
shifts her weight on the kick. She starts reaching just before a snap so her hand lands on the
beat. Every eight bars she hops into a new move, cycling through a bounce, pump, step-touch,
roof raise, disco point or a lo-fi nod in `study`. With no beat she sways with her eyes closed.
She stands still when paused and waves goodbye when you quit.

She follows what reaches your ears, not what the engine is computing. Each status snapshot is
stamped with the moment its audio will be heard, including the latency your output device reports
(about 160 ms for AirPods), and the panel replays the snapshots on that schedule. If she still looks
early or late, nudge her and the visuals with `--dancer-delay 40` (milliseconds; negative moves
them earlier). `--no-dancer` hides her. Terminals narrower than 65 columns or shorter than
16 rows start with just the text panel.

## Visuals

Behind Claudia and the panel runs a psychedelic take on Endel's animations: thin neon geometry on
black that moves with what you hear. Each kind of section has its own scene:

- **Grid** opens Focus with a slow sweep of light. As the drums come in, mirrored squares and
  diamonds expand on kicks, paired bars mark snaps, and small stars pick out the offbeats.
  The grid also follows the arpeggios in Focus and the beat in Study.
- **Waves** braid two ribbons of light through drifting sparks. They accompany Focus float,
  Study intros and breaks, Relax, noise, tones and binaural.
- **Rings** surround Claudia with two orbiting lights. Each kick sends a ripple across the panel
  in Focus groove and Deep. During a Deep breakdown the ripples slow to half-time.

Colors drift through holographic neon like her dress, starting from a hue for each soundscape
(noise takes the color of its name). Fluid ↔ Structured bends the grid and Easy ↔ Intense
adjusts the brightness. Scenes crossfade as sections change. Pausing freezes and dims the
background, and quitting fades it with the audio. The space behind the text stays clear.
`--no-visuals` turns off the background. It's also off in terminals that report a light background.

## How Focus works

Measured from ~210 minutes of Endel's Focus renders (different hours, tunepad positions and
a full 90-minute session), then rebuilt as a generative engine:

- **Everything loops.** Inside a section the drum pattern is fixed: kick on every beat, a short,
  wide snap on 2 and 4 that alternates between two tunings bar to bar, hats on the offbeats.
  The bass repeats a one-bar figure, and the melody is a two-bar figure that recurs in 70–90%
  of bars, changing at most one note every 8 bars. Predictable parts fade into the background,
  which is what lets you focus. (The first version generated random notes; it measured fine but
  was hard to focus to.)
- **Blended, not catchy.** Melody notes rise only a few dB above the pads instead of popping out.
- **Key:** C major pentatonic for the whole session. The sub-bass root rotates through
  G, D, C and A, each held for 2–10 minutes.
- **Harmony** uses three to five pad voices in Focus, Reading and Relax. The melody draws
  from the section's chord tones, and a single pad voice can drift to a neighboring
  scale note. More voices share the same power so a fuller chord stays balanced.
- **Pulse:** a clean sine kick with a pitch drop (160 → 55 Hz) at 120 BPM, twice a 60 bpm
  resting heart rate. The beat never fully disappears; sparse sections keep a loose kick.
- **Getting into flow:** pads and the root start immediately; the beat fades in over ~40 s;
  melody stays softer for the first 3 minutes.
- **Holding flow:** a new section every 2–10 minutes on a bar line (pulse, arpeggios, float,
  groove), with busy and sparse sections alternating.
- **Long sessions:** after 45 minutes the beat goes half-time and the mix drops 1.5 dB.
- **Time of day:** daytime gets four-on-the-floor; evening, night and early morning get
  half-time and a darker tone.
- **Tunepad:** Fluid ↔ Structured sets how much rhythm there is (loose kick vs. steady kick,
  bass figure and 16th-note arpeggios). Easy ↔ Intense moves the spectrum between about
  −17 and −6 dB/octave and brings up the hats and snap.
- **Sound:** dark and warm (most energy at 60–600 Hz), wide stereo, around −19 dBFS RMS.

## Development

```sh
cargo test            # DSP, music theory, timer, sessions and every mode
cargo build --release
```
