"""Bundle the Mac dependencies' license files, grouping identical texts."""
from pathlib import Path
import json
import sys

here = Path(__file__).resolve().parent
texts = {}
packages = json.loads(Path(sys.argv[1]).read_text())["packages"]
for package in sorted(packages, key=lambda p: (p["name"], p["version"])):
    name = package["name"]
    if name == "soundel":
        continue
    folder = Path(package["manifest_path"]).parent
    files = sorted(p for p in folder.iterdir() if p.is_file() and
                   p.name.lower().startswith(("license", "notice", "copying", "unlicense")))
    # These crates leave their license in the upstream workspace root.
    if not files and package["repository"] == "https://github.com/madsmtm/objc2":
        files = [here / "notices/objc2.txt"]
    if not files and name == "dasp_sample":
        files = [here / "notices/dasp_sample.txt"]
    if not files:
        raise SystemExit(f"Missing license for {name}")
    for path in files:
        text = path.read_text().strip()
        texts.setdefault(text, []).append(f"{name} {package['version']} ({package['license']})")

print("Soundel for Mac includes the following Rust crates and build dependencies.")
for text, credits in texts.items():
    print("\n" + "-" * 72)
    print(*credits, sep="\n")
    print("\n" + text)
