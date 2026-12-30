"""Check that the built site runs only the scripts the policy in docs/controls.md allows."""
import base64
import hashlib
from html.parser import HTMLParser
from pathlib import Path
import re

SITE = Path(__file__).resolve().parents[1] / "target/web"
FILES = {"index.html", "style.css", "icon.svg", "voyager.js", "voyager_bg.wasm",
         "fonts/OFL.txt", "fonts/schibsted-grotesk.woff2"}
# The loader at the end of index.html. A change to it has to be made here as well, so that it stands out in a review.
LOADER = "sha256-0qLSja75P8IXevRjtyYhjQ/aXN1VkAtGxiyUS0w50FA="
SCRIPT_SOURCES = ["'self'", "'wasm-unsafe-eval'", f"'{LOADER}'"]
# Ways for the generated file to run code from somewhere else. It needs none of them.
FOREIGN = {
    "code from text": r"\beval\s*\(|\bFunction\s*\(|\bdocument\.write",
    "another script": r"^\s*import\b(?!\.meta)|\bimport\s*\(|\bfrom\s*['\"]|\bimportScripts\b",
    "a worker": r"\bWorker\s*\(|\bserviceWorker\b|\bWorklet\b",
    "an outside address": r"\b(?:https?|wss?):",
}


class Markup(HTMLParser):
    """Everything in a page or picture that could run a script."""

    def __init__(self, text):
        super().__init__(convert_charrefs=True)
        self.scripts, self.policies, self.others = [], [], []
        self.inside = False
        self.feed(text)
        self.close()

    def handle_starttag(self, tag, attributes):
        if tag == "script":
            self.inside = True
            self.scripts.append((attributes, ""))
        elif tag in {"iframe", "frame", "object", "embed", "base"}:
            self.others.append(tag)
        given = dict(attributes)
        if tag == "meta" and "http-equiv" in given:
            if given["http-equiv"].lower() == "content-security-policy":
                self.policies.append(given.get("content") or "")
            else:
                self.others.append(f"http-equiv {given['http-equiv']}")
        for name, value in attributes:
            target = re.sub(r"\s", "", value or "").lower()
            if name.startswith("on") or target.startswith("javascript:"):
                self.others.append(f"{tag} {name}")

    def handle_endtag(self, tag):
        self.inside = self.inside and tag != "script"

    def handle_data(self, data):
        if self.inside:
            attributes, text = self.scripts[-1]
            self.scripts[-1] = attributes, text + data


def problems(files):
    """What the policy doesn't allow. `files` has the content of each file of the site by its path."""
    if files.keys() != FILES:
        return [f"Unexpected or missing files: {sorted(files.keys() ^ FILES)}"]
    found = []
    page = Markup(files["index.html"].decode())
    hashes = ["sha256-" + base64.b64encode(hashlib.sha256(text.encode()).digest()).decode()
              for attributes, text in page.scripts if attributes == [("type", "module")]]
    if len(page.scripts) != 1 or hashes != [LOADER]:
        found.append("index.html must contain the loader and no other script")
    sources = [part.split()[1:] for policy in page.policies for part in policy.split(";")
               if part.split()[:1] == ["script-src"]]
    if sources != [SCRIPT_SOURCES]:
        found.append("The page's policy must allow its own files, WebAssembly and the loader, and no other script")
    found += [f"index.html: {other}" for other in page.others]
    picture = Markup(files["icon.svg"].decode())
    if picture.scripts or picture.others:
        found.append("icon.svg must not contain a script")
    bindings = files["voyager.js"].decode()
    found += [f"voyager.js uses {what}" for what, pattern in FOREIGN.items()
              if re.search(pattern, bindings, re.M)]
    if not files["voyager_bg.wasm"].startswith(b"\0asm"):
        found.append("voyager_bg.wasm isn't WebAssembly")
    return found


def broken(files):
    """The same site with one forbidden thing in each. The check has to notice every one of them."""
    def added(name, text, before=None):
        content = files[name].decode()
        at = content.index(before) if before else len(content)
        return files | {name: (content[:at] + text + content[at:]).encode()}

    yield "another file", files | {"snippets/extra.js": b""}
    yield "another inline script", added("index.html", "<script>go()</script>", "</body>")
    yield "a script file", added("index.html", "<script src=voyager.js></script>", "</body>")
    yield "a changed loader", added("index.html", "go();", "</script>")
    yield "an event handler", added("index.html", "<img src=x onerror=go()>", "</body>")
    yield "a script link", added("index.html", "<a href=' JavaScript:go()'>x</a>", "</body>")
    yield "a frame", added("index.html", "<iframe srcdoc=x></iframe>", "</body>")
    yield "a wider policy", added("index.html", "https://example.com ", "'wasm-unsafe-eval'")
    yield "a script in the picture", added("icon.svg", "<script>go()</script>", "</svg>")
    for text in ["eval('go()')", "new Function('go()')()", "import './extra.js';", "import('./extra.js')",
                 "new Worker('extra.js')", "fetch('https://example.com')"]:
        yield text, added("voyager.js", f"\n{text}\n")


if __name__ == "__main__":
    site = {path.relative_to(SITE).as_posix(): path.read_bytes()
            for path in SITE.rglob("*") if not path.is_dir()}
    if found := problems(site):
        raise SystemExit("\n".join(found))
    for change, files in broken(site):
        if not problems(files):
            raise SystemExit(f"The check didn't notice {change}")
    print(f"The site runs its loader and the generated voyager.js ({len(site['voyager.js'])} bytes) and no other script")
