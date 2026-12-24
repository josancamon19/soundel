<p align="center">
  <img src="assets/claudia.gif" width="92" height="108" alt="Claudia dancing">
</p>

[Play Soundel in your browser](https://soundel.web.app/). Press Play for Focus, Reading, Relax or six colors of noise. The web player loops recordings from Soundel and lets you adjust intensity, structure, volume and a sleep timer.

For offline playback and continuously generated soundscapes, install Soundel on macOS 13 or later (Apple silicon and Intel).

```sh
curl -fsSL https://soundel.web.app/install.sh | sh
```

Run `~/.local/bin/soundel` to start. Use a dark terminal at least 65 columns wide and 16 rows tall to see Claudia and the animated background. Press **Space** to pause and **q** to quit.

[Read the installer](https://soundel.web.app/install.sh) · [Build from source](https://soundel.web.app/#source)

The [installer](scripts/install.sh) checks the archive's SHA-256, installs a locally signed universal binary in `~/.local/bin` and puts license notices in `~/.local/share/soundel`. It leaves shell settings alone. The binary has not been notarized by Apple.

<details>
<summary>Research behind the sounds</summary>

Across roughly three and a half hours of Endel’s *Focus*, the bass often repeated every bar and the melody every two.
Soundel builds its own loops around that pattern, letting one note drift while the rest of a chord holds.

In a [study by Kiss and Linnell](https://pmc.ncbi.nlm.nih.gov/articles/PMC8357712/), people said their minds wandered less during a simple task when they heard music they liked.
The researchers found no clear change in reaction time.

A [review by Cheah and colleagues](https://journals.sagepub.com/doi/10.1177/20592043221134392) found that background music could slow reading.
Soundel’s *Reading* mix keeps the pulse of *Focus*, softens the melody and leaves out the countermelody.

A bright hiss can sound louder than a low rumble at the same volume setting.
Soundel uses a [standard measure of loudness](https://www.itu.int/rec/R-REC-BS.1770/en) to smooth the transition between them.

</details>

## License

Soundel is available under the [MIT license](LICENSE). See the [third-party notices](https://soundel.web.app/THIRD-PARTY-NOTICES.txt) and [site build instructions](scripts/README.md).
