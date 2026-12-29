"""Create a website that also installs as a phone app (PWA). No framework, no build step.
Web サイト(スマホにも入れられる PWA)のひな形を作る。フレームワークもビルドも不要。
python scaffold.py OUTDIR --title "名前" [--lead "説明"]
"""
import argparse
import html
import json
import pathlib

PAGE = """<!doctype html>
<html lang="ja">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<link rel="manifest" href="manifest.json">
<link rel="stylesheet" href="style.css">
</head>
<body>
<main>
<h1>{title}</h1>
<p>{lead}</p>
</main>
<script src="app.js"></script>
</body>
</html>
"""
CSS = """body{margin:0;font-family:system-ui,sans-serif;line-height:1.7}
main{max-width:42rem;margin:auto;padding:1rem}
img,video{max-width:100%;height:auto}
"""
APP = """if ("serviceWorker" in navigator) navigator.serviceWorker.register("sw.js");
"""
SW = """const FILES = ["./", "index.html", "style.css", "app.js", "manifest.json"];
self.addEventListener("install", e => e.waitUntil(caches.open("v1").then(c => c.addAll(FILES))));
// Network first, so edits show up; the cache is used only offline.
self.addEventListener("fetch", e => e.respondWith(fetch(e.request).catch(() => caches.match(e.request))));
"""


def create(out: pathlib.Path, title: str, lead: str = "") -> list:
    """Write a new project. Never overwrites an existing file."""
    manifest = {"name": title, "short_name": title[:12], "start_url": "./", "display": "standalone",
                "background_color": "#ffffff", "theme_color": "#ffffff"}
    files = {"index.html": PAGE.format(title=html.escape(title), lead=html.escape(lead)),
             "style.css": CSS, "app.js": APP, "sw.js": SW,
             "manifest.json": json.dumps(manifest, ensure_ascii=False, indent=2) + "\n"}
    existing = [name for name in files if (out / name).exists()]
    if existing:
        raise FileExistsError(", ".join(existing))
    out.mkdir(parents=True, exist_ok=True)
    for name, text in files.items():
        (out / name).write_text(text, encoding="utf-8")
    return sorted(files)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("out", type=pathlib.Path)
    parser.add_argument("--title", required=True)
    parser.add_argument("--lead", default="")
    args = parser.parse_args()
    print("\n".join(create(args.out, args.title, args.lead)))
