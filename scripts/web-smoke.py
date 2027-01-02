"""Opens the built web app in Chrome with synthetic accounts and fake providers. Nothing leaves this computer."""
import base64
from contextlib import contextmanager
import hashlib
import http.client
import http.server
import json
import os
from pathlib import Path
import re
import shutil
import ssl
import subprocess
import tempfile
import threading
import time
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
SITE = "voyager.test"
PROVIDER, EXPLORER = "mainnet.base.org", "blockstream.info"
FIRST, SECOND = "0x" + "1a" * 20, "0x" + "2b" * 20
SAVINGS = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"  # the example in BIP 173
TRANSACTION = "3c" * 32
CONTROL = "\ue009"  # the key, in WebDriver's alphabet
LIMIT = 10
ASKED = []  # what reached the fake providers


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def account(address):
    """How the app has to call one of two accounts with the same name and network."""
    return f"Main, Base, {address[:6]}…{address[-4:]}"


def headers():
    """What docs/web.md asks a host to send, so the page runs under its real policy."""
    docs = (ROOT / "docs/web.md").read_text(encoding="utf-8")
    block = re.search(r"^## Headers a host must set$.*?^```$(.*?)^```$", docs, re.M | re.S)
    found = re.findall(r"^([\w-]+): (.+)$", block[1], re.M) if block else []
    require("Content-Security-Policy" in dict(found), "docs/web.md names no headers")
    return found


class Server(http.server.SimpleHTTPRequestHandler):
    """The site and the providers. The browser reaches each under its own name."""
    protocol_version = "HTTP/1.1"
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      ".js": "text/javascript", ".wasm": "application/wasm"}
    extra = headers()

    def __init__(self, *args):
        super().__init__(*args, directory=ROOT / "target/web")

    def log_message(self, *_):
        pass

    def end_headers(self):
        if self.headers["Host"] == SITE:
            for name, value in self.extra:
                self.send_header(name, value)
        super().end_headers()

    def answer(self, body=b""):
        self.send_response(200)
        self.send_header("Access-Control-Allow-Origin", "*")
        self.send_header("Access-Control-Allow-Headers", "content-type")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_OPTIONS(self):
        self.answer()

    def do_GET(self):
        if self.headers["Host"] != EXPLORER:
            return super().do_GET()
        ASKED.append((EXPLORER, self.path))
        if self.path.endswith("/height"):
            return self.answer(b"100")
        coin = {"scriptpubkey_address": SAVINGS, "value": 5 * 10**7}
        self.answer(json.dumps([{
            "txid": TRANSACTION, "fee": 1000, "vin": [{"is_coinbase": False, "prevout": {"value": 5 * 10**7 + 1000}}],
            "vout": [coin], "status": {"confirmed": True, "block_height": 99, "block_time": 1_700_000_000}}]).encode())

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        ASKED.append((self.headers["Host"], body["method"], body["params"]))
        result = {"eth_chainId": "0x2105", "eth_blockNumber": "0x10",
                  "eth_getBalance": hex(5 * 10**17), "eth_call": f"0x{3_250_000:064x}"}
        self.answer(json.dumps({"jsonrpc": "2.0", "id": body["id"],
                                "result": result[body["method"]]}).encode())


@contextmanager
def server(work):
    """Runs all with a throwaway certificate. Gives the port and the only key the browser may accept."""
    pem = work / "server.pem"
    subprocess.run(["openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256",
                    "-nodes", "-days", "1", "-subj", "/CN=Voyager test", "-addext",
                    f"subjectAltName=DNS:{SITE},DNS:{PROVIDER},DNS:{EXPLORER}", "-keyout", pem, "-out", pem],
                   check=True, capture_output=True)
    key = subprocess.run(["openssl", "pkey", "-in", pem, "-pubout", "-outform", "DER"],
                         check=True, capture_output=True).stdout
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(pem)
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Server) as both:
        # Each connection shakes hands in its own thread, so an idle one can't block the others.
        both.socket = context.wrap_socket(both.socket, server_side=True, do_handshake_on_connect=False)
        threading.Thread(target=both.serve_forever, daemon=True).start()
        yield both.server_port, base64.b64encode(hashlib.sha256(key).digest()).decode()
        both.shutdown()


class Moved(Exception):
    """The page was drawn anew in between."""


class Browser:
    """The few WebDriver commands this needs. https://www.w3.org/TR/webdriver2/"""

    def __init__(self, driver, arguments):
        self.driver = http.client.HTTPConnection("127.0.0.1", driver, timeout=30)
        self.session = ""
        options = {"args": arguments, "binary": shutil.which("google-chrome")}
        new = self.call("POST", "/session", capabilities={"alwaysMatch": {
            "browserName": "chrome", "goog:chromeOptions": options,
            "goog:loggingPrefs": {"browser": "ALL", "performance": "ALL"}}})
        self.session = "/session/" + new["sessionId"]

    def call(self, method, path, **body):
        self.driver.request(method, self.session + path, json.dumps(body) if method == "POST" else None)
        value = json.loads(self.driver.getresponse().read())["value"]
        if isinstance(value, dict) and "error" in value:
            if value["error"] in ("stale element reference", "no such element",
                                  "element not interactable", "element click intercepted"):
                raise Moved
            raise SystemExit(f"{method} {path}: {value['message']}")
        return value

    def find(self, css):
        return ["/element/" + next(iter(element.values()))
                for element in self.call("POST", "/elements", using="css selector", value=css)]

    def text(self, css):
        return "\n".join(self.call("GET", element + "/text") for element in self.find(css))

    def top(self):
        """What can be used right now. An open panel covers the page."""
        return "dialog[open]" if self.find("dialog[open]") else "main"

    def wait(self, what, ready):
        end = time.monotonic() + LIMIT
        while time.monotonic() < end:
            try:
                if result := ready():
                    return result
            except Moved:
                pass
            time.sleep(0.02)
        raise SystemExit(f"{what} didn't come up. The page shows:\n{self.text(self.top())}")

    def sees(self, text):
        self.wait(f"“{text}”", lambda: text in self.text(self.top()))

    def named(self, name):
        """The control a screen reader calls this. Two with the same name are a mistake."""
        def one():
            controls = self.find(f"{self.top()} :is(button, input)")
            fits = [each for each in controls if self.call("GET", each + "/computedlabel") == name]
            return fits[0] if len(fits) == 1 else None
        return self.wait(f"One control named “{name}”", one)

    def use(self, name, command="click", **body):
        def once():
            self.call("POST", f"{self.named(name)}/{command}", **body)
            return True
        self.wait(f"“{name}”", once)

    def type(self, name, text):
        self.use(name, "value", text=text)

    def value(self, name):
        return self.call("GET", self.named(name) + "/property/value")

    def row(self, address):
        """The text of this account's row in the list."""
        preview = account(address).rsplit(" ", 1)[1]
        rows = [self.call("GET", row + "/text") for row in self.find("main .rows > li")]
        return next((row for row in rows if preview in row), "")

    def log(self, kind):
        return self.call("POST", "/se/log", type=kind)

    def hosts(self):
        """Whom the page asked for anything since the last call, whether or not they could be reached."""
        events = [json.loads(entry["message"])["message"] for entry in self.log("performance")]
        urls = [urlsplit(event["params"]["request"]["url"]) for event in events
                if event["method"] == "Network.requestWillBeSent"]
        return {url.hostname for url in urls if url.scheme != "data"}


@contextmanager
def browser(work, port, key):
    driver = shutil.which("chromedriver")
    require(driver and shutil.which("google-chrome"), "Missing google-chrome or chromedriver")
    arguments = ["--headless", "--window-size=1000,900", "--force-prefers-reduced-motion",
                 f"--ignore-certificate-errors-spki-list={key}",
                 f"--host-resolver-rules=MAP {SITE} 127.0.0.1:{port},"
                 f"MAP {PROVIDER} 127.0.0.1:{port},MAP {EXPLORER} 127.0.0.1:{port},MAP * ~NOTFOUND"]
    if os.geteuid() == 0:
        arguments.append("--no-sandbox")  # Chrome refuses to start as root with it, as in a container.
    env = {"HOME": str(work), "TMPDIR": str(work), "PATH": os.environ["PATH"], "LANG": "C.UTF-8"}
    with subprocess.Popen([driver, "--port=0"], env=env, stdout=subprocess.PIPE, text=True) as process:
        try:
            started = (re.search(r"started successfully on port (\d+)", line) for line in process.stdout)
            found = next(filter(None, started), None)
            require(found, "chromedriver did not start")
            page = Browser(int(found[1]), arguments)
            try:
                yield page
            finally:
                page.call("DELETE", "")
        finally:
            process.terminate()


def choose(page, online):
    """Picks one of the two choices on the page or in the sheet that is on top."""
    value = "yes" if online else "no"
    radio = page.wait("The choice", lambda: page.find(f"{page.top()} input[value={value}]"))[0]
    page.call("POST", radio + "/click")


def check(page, work):
    page.call("POST", "/url", url=f"https://{SITE}/")
    page.sees("Set up your wallet")
    require(page.find("main input[value=no]:checked"), "Offline isn't chosen already")
    choose(page, True)
    page.sees("What leaves your device")
    page.sees(PROVIDER)
    page.sees(EXPLORER)
    choose(page, False)
    page.use("Continue")
    page.sees("Add your first account")
    print("PASS the built page starts under its policy, and offline is chosen at first")

    for count, address in enumerate((FIRST, SECOND), 1):
        page.use("Add account")
        page.type("Public address", address)
        page.use("Base")
        page.type("Account name Optional", "Main")
        page.use("Add account")
        page.wait("The new account", lambda: len(page.find("main .rows > li")) == count)

    page.use("Add account")
    page.type("Public address", FIRST)
    networks = page.wait("The choice of a network", lambda: page.find("main [type=radio]"))
    networks = [[page.call("GET", each + what) for what in ("/computedlabel", "/enabled")] for each in networks]
    expected = [["Ethereum", True], ["Base Already added", False], ["Arbitrum", True],
                ["Optimism", True], ["Polygon", True]]
    require(networks == expected, f"The networks to choose from are {networks}")
    page.use("Back")
    print("PASS an address can't be added twice on one network")

    for address in (FIRST, SECOND):
        page.use("Receive")
        page.use(f"Show address and QR code for {account(address)}")
        page.sees("Receive on Base")
        shown = "".join(page.text("dialog .addr").split())
        require(shown == address, f"Receive shows {shown} for {address}")
        page.use(f"Copy address for {account(address)}")
        page.use("Close")
        page.use("Add account")
        page.type("Public address", CONTROL + "v")
        page.wait("The copied address", lambda: page.value("Public address") == address)
        page.use("Back")
    print("PASS Receive shows and copies the whole address of the chosen account")

    file = work / "balance.json"
    file.write_text(json.dumps({"version": 1, "chain": "base", "observed_at": int(time.time()) - 60,
                                "balances": [{"symbol": "ETH", "amount": "1.5"},
                                             {"symbol": "USDC", "amount": "7"}]}))
    page.use("Balance file")
    page.call("POST", page.find("input[type=file]")[0] + "/value", text=str(file))
    page.use(f"Use balance file for {account(SECOND)}")
    page.sees("7 USDC")
    page.use("Back")
    page.wait("The balance from the file", lambda: "7 USDC" in page.row(SECOND))
    require("Not checked yet" in page.row(FIRST), "The balance file changed the other account")
    print("PASS a balance file changes only the chosen account")

    page.sees("This wallet is offline")
    buttons = page.text("main button")
    require("Check balance" not in buttons and "Check all" not in buttons, f"Offline, the list offers {buttons}")
    page.use(f"Open {account(FIRST)}")
    page.sees("This wallet is offline")
    require("Check balance" not in page.text("main button"), "An offline wallet offers a check")
    page.use("Back")
    hosts = page.hosts()
    require(hosts == {SITE} and not ASKED, f"An offline wallet asked {hosts}: {ASKED}")
    page.use("Wallet settings")
    choose(page, True)
    page.sees("What leaves your device")
    page.use("Save")
    print("PASS an offline wallet asks nobody, and going online says what leaves the device")

    page.use(f"Check balance for {account(FIRST)}")
    page.sees(PROVIDER)
    hosts = page.hosts()
    require(not hosts and not ASKED, f"Before the confirmation the page asked {hosts}: {ASKED}")
    page.use(f"Check balance for {account(FIRST)}")
    page.sees("0.5 ETH")
    methods = ["eth_chainId", "eth_blockNumber", "eth_getBalance", "eth_call"]
    require([request[:2] for request in ASKED] == [(PROVIDER, method) for method in methods],
            f"The check asked {ASKED}")
    require(ASKED[2][2][0] == FIRST and ASKED[3][2][0]["data"].endswith(FIRST[2:]),
            f"The check asked about another address: {ASKED}")
    page.use("Back")
    page.wait("The checked balance", lambda: "3.25 USDC" in page.row(FIRST))
    require("7 USDC" in page.row(SECOND), "The check changed the other account")
    hosts = page.hosts()
    require(hosts == {PROVIDER}, f"The check asked {hosts}")
    print("PASS a check asks one provider about one account, after the confirmation")

    ASKED.clear()
    page.use("Add account")
    page.type("Public address", SAVINGS)
    page.type("Account name Optional", "Savings")
    page.use("Add account")
    savings = "Savings, Bitcoin, bc1qw508…f3t4"
    page.use(f"Open {savings}")
    page.use("Show transactions")
    page.sees(EXPLORER)
    hosts = page.hosts()
    require(not hosts and not ASKED, f"Before the confirmation the page asked {hosts}: {ASKED}")
    page.use(f"Show transactions of {savings}")
    page.sees("+0.5 BTC")
    api = f"/api/address/{SAVINGS}/txs"
    require(ASKED == [(EXPLORER, "/api/blocks/tip/height"), (EXPLORER, api)], f"The list asked {ASKED}")
    saved = page.call("POST", "/execute/sync", script="return JSON.stringify(localStorage)", args=[])
    require(SAVINGS in saved and TRANSACTION[:16] not in saved, f"The browser keeps {saved}")
    page.call("POST", page.find("main .tx")[0] + "/click")
    page.sees("Confirmations when loaded\n2")
    link = page.find("dialog a")[0]
    link = [page.call("GET", f"{link}/attribute/{name}") for name in ("href", "target", "rel")]
    require(link == [f"https://{EXPLORER}/tx/{TRANSACTION}", "_blank", "noopener noreferrer"],
            f"The link to the transaction is {link}")
    page.use("Close")
    hosts = page.hosts()
    require(hosts == {EXPLORER}, f"The list asked {hosts}")
    print("PASS transactions come from one provider, after the confirmation, and aren't saved")

    ASKED.clear()
    page.use("Back")
    page.use("My wallet, Online, switch wallet")
    page.use("New wallet")
    page.sees("New wallet")
    page.use("Add wallet")
    page.sees("Add your first account")
    require("Savings" not in page.text("main"), "A new wallet shows accounts of another one")
    page.use("Wallet 2, Offline, switch wallet")
    page.sees("3 accounts · Online")
    page.use("My wallet 3 accounts · Online")
    page.use("My wallet, Online, switch wallet")
    page.use("Wallet settings")
    choose(page, False)
    page.use("Save")
    page.use(f"Open {savings}")
    page.sees("This wallet is offline")
    saved = page.call("POST", "/execute/sync", script="return localStorage.getItem('voyager-wallet-1')", args=[])
    require(saved.startswith('{"version":2,') and saved.count('"online":false') == 2, f"The browser keeps {saved}")
    hosts = page.hosts()
    require(not hosts and not ASKED, f"After going offline the page asked {hosts}: {ASKED}")
    print("PASS wallets are kept apart, and one that went offline asks nobody")

    errors = [entry["message"] for entry in page.log("browser") if entry["level"] == "SEVERE"]
    require(not errors, "Errors in the console:\n" + "\n".join(errors))


if __name__ == "__main__":
    require((ROOT / "target/web/voyager_bg.wasm").is_file(), "Run scripts/web-build.sh first")
    with tempfile.TemporaryDirectory(prefix="voyager-web-", ignore_cleanup_errors=True) as tmp:
        with server(Path(tmp)) as (port, key), browser(Path(tmp), port, key) as page:
            check(page, Path(tmp))
