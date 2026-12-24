"""Prepare only the approved local Soundel takes. Never publish the listening folder."""
import array
import os
from pathlib import Path
import sys
import wave

source = Path(os.environ.get("SOUNDEL_LISTENING_DIR", "target/soundel-listening"))
dest = Path(sys.argv[1])
dest.mkdir(parents=True, exist_ok=True)
rate = 48000


def clip(recording, start, length, name, overlap=0):
    path = source / (recording + ".wav")
    if not path.is_file():
        sys.exit(f"Missing {path}. Set SOUNDEL_LISTENING_DIR to the local recording folder.")
    count = int(rate * length)
    with wave.open(str(path), "rb") as src:
        if (src.getframerate(), src.getnchannels(), src.getsampwidth()) != (rate, 2, 2):
            sys.exit(f"Expected stereo 48 kHz 16-bit PCM in {path}")
        src.setpos(int(start * rate))
        samples = array.array("h", src.readframes(count))
        if len(samples) != count * 2:
            sys.exit(f"Short recording: {path}")

    # Overlap the noise tails with their own starts. Keep all timed music at
    # exactly 16 seconds and soften its joins without changing the pulse.
    if overlap:
        n = int(overlap * rate)
        for i in range(n):
            a = i / n
            for j in (2 * i, 2 * i + 1):
                samples[j] = round(samples[j] * a + samples[j - 2 * n] * (1 - a))
        del samples[-2 * n:]
    else:
        fade = int(0.005 * rate)
        for i in range(fade):
            gain = i / fade
            for j in (2 * i, 2 * i + 1):
                samples[j] = round(samples[j] * gain)
                samples[-1 - j] = round(samples[-1 - j] * gain)

    with wave.open(str(dest / (name + ".wav")), "wb") as output:
        output.setparams((2, 2, rate, 0, "NONE", "not compressed"))
        output.writeframes(samples.tobytes())


clip("focus-to-reading", 0, 16, "focus")
clip("focus-to-reading", 16, 16, "reading")
clip("relax-harmony", 16, 16, "relax")
# Each three-second step in the calibrated sweep begins with a transition.
for index, color in enumerate(("deep", "brown", "pink", "grey", "white", "blue")):
    clip("noise-sweep", 19 + index * 3, 2, color, overlap=0.125)
