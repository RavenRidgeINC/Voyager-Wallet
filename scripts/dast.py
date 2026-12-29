"""Black-box checks of offline wallet behavior using disposable Linux fixtures."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "target/debug"
MARKER = "VoyagerSyntheticInput48"
SAMPLE = {"version": 1, "chain": "bitcoin", "observed_at": 1700000000,
          "balances": [{"symbol": "BTC", "amount": "0.00000001"}]}


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def run_native(work, label, command, *, payload="", error=None, login=None):
    trace = work / "trace"
    trace.unlink(missing_ok=True)
    env = {"HOME": str(work), "LANG": "C", "PATH": os.defpath}
    if login:
        env["VOYAGER_MONERO_LOGIN_FILE"] = str(login)
    # Deny socket creation and record attempts even if the program handles the error.
    tracer = shutil.which("strace")
    require(tracer, "Missing strace")
    result = subprocess.run(
        [tracer, "-f", "-qq", "-o", trace, "-e", "trace=execve,execveat,%network",
         "-e", "signal=none",
         "-e", "inject=socket:error=EACCES", "--", BIN / command[0], *command[1:]],
        cwd=work, env=env, input=payload, capture_output=True, text=True, timeout=15,
    )
    lines = trace.read_text().splitlines()
    require(len(lines) == 1 and re.fullmatch(r"\s*\d+\s+execve\(.*\)\s+= 0", lines[0]),
            f"{label}: expected only the initial exec and no network calls")
    require(result.returncode == (1 if error else 0), f"{label}: wrong exit status")
    require(MARKER not in result.stdout + result.stderr, f"{label}: echoed private input")
    require(result.stderr == (error + "\n" if error else ""), f"{label}: unexpected diagnostic")
    if error:
        require(not result.stdout, f"{label}: output on rejection")
    print(f"PASS {label}")
    return result.stdout


def offline(work):
    cli = "voyager"
    desktop = ["voyager-desktop", "--check"]
    output = run_native(work, "offline fee preview", [cli, "preview", "bitcoin", "BTC", "0.08418499"])
    require(json.loads(output) == {
        "mode": "offline demo", "chain": "bitcoin", "symbol": "BTC", "amount": "0.08418499",
        "remaining": "0.00000001", "fee": "0.000015", "fee_symbol": "BTC",
    }, "Unexpected preview output")
    run_native(work, "address privacy", [cli, "snapshot", "bitcoin", MARKER],
               error="Check the public address and network.")
    rpc_error = "Check the local wallet RPC, login file and sync status."
    run_native(work, "missing RPC config", [cli, "balances", "monero"], error=rpc_error)
    login = work / "fixture"
    login.write_text("monero:" + MARKER)
    login.chmod(0o644)
    run_native(work, "non-private RPC config", [cli, "balances", "monero"],
               login=login, error=rpc_error)
    login.chmod(0o600)
    link = work / "alias"
    link.symlink_to(login)
    run_native(work, "RPC symlink policy", [cli, "balances", "monero"], login=link, error=rpc_error)
    sample = json.dumps(SAMPLE)
    output = run_native(work, "bounded snapshot", desktop, payload=sample.ljust(4096))
    require(output == "Valid Bitcoin snapshot (1 balances)\n", "Unexpected snapshot output")
    run_native(work, "oversized snapshot", desktop, payload=sample.ljust(4097),
               error="Snapshot too large")
    run_native(work, "address-free imports", desktop,
               payload=json.dumps(dict(SAMPLE, address=MARKER)), error="Invalid snapshot format")


def jni(work):
    source = ROOT / "scripts/dast/NativeWallet.java"
    for tool, args in [
        ("javac", ["-d", work, source]),
        ("java", ["--enable-native-access=ALL-UNNAMED", f"-Djava.library.path={BIN}",
                  "-cp", work, "com.ravenridge.voyager.NativeWallet"]),
    ]:
        executable = shutil.which(tool)
        require(executable, f"Missing {tool}")
        result = subprocess.run([executable, *args], cwd=work, capture_output=True, timeout=30,
                                env={"HOME": str(work), "PATH": os.defpath, "LANG": "C"})
        require(result.returncode == 0 and not result.stdout and not result.stderr,
                f"{tool}: unexpected output or failure in host JNI fixture")
    print("PASS host JVM session, demo and import policy")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="voyager-check-") as tmp:
        offline(Path(tmp))
        jni(Path(tmp))
