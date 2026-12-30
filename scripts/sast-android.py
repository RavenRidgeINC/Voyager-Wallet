"""Enforce the offline preview's manifest and the release lint policy."""
from pathlib import Path
from xml.etree import ElementTree as ET

APP = Path(__file__).resolve().parents[1] / "android/app"
MAIN = APP / "src/main"
ANDROID = "{http://schemas.android.com/apk/res/android}"


def require(ok, reason):
    if not ok:
        raise SystemExit(reason)


def check_lint(report):
    require(report.tag == "issues" and report.get("format"), "Missing Android Lint results")
    for issue in report.findall("issue"):
        if issue.get("id") == "ObsoleteLintCustomCheck":
            print("Warning: Android Lint skipped an incompatible library check. Review the lint report.")
        require(issue.get("severity") not in {"Error", "Fatal"}
                and issue.get("category", "").split(":")[0] != "Security",
                f"Android Lint policy failed: {issue.get('id')}")


def check_policy(manifest, rules, legacy):
    require(manifest.tag == "manifest" and len(manifest.findall("application")) == 1,
            "Expected one Android application")
    require(not any(node.tag.startswith("uses-permission") for node in manifest),
            "The preview requests no permissions")
    app = manifest.find("application")
    for name, expected in {"allowBackup": "false", "fullBackupContent": "@xml/backup_rules",
                           "usesCleartextTraffic": "false",
                           "dataExtractionRules": "@xml/data_extraction_rules"}.items():
        require(app.get(ANDROID + name) == expected, f"Unexpected {name} policy")
    require(app.get(ANDROID + "debuggable", "false") == "false", "Unexpected debug manifest")
    require([(part.tag, part.get(ANDROID + "name")) for part in app]
            == [("activity", "com.ravenridge.voyager.MainActivity")],
            "Expected no component other than the main activity")
    require(rules.tag == "data-extraction-rules", "Wrong backup policy format")
    require(sorted(section.tag for section in rules) == ["cloud-backup", "device-transfer"],
            "Expected cloud and device transfer policies")
    domains = {"root", "file", "database", "sharedpref", "external", "device_root",
               "device_file", "device_database", "device_sharedpref"}
    require(legacy.tag == "full-backup-content", "Wrong legacy backup format")
    for section in [*rules, legacy]:
        excluded = {item.get("domain") for item in section.findall("exclude")
                    if item.get("path") == "."}
        require(excluded == domains and len(section) == len(domains),
                f"Incomplete exclusions in {section.tag}")


def check_sources(sources):
    texts = [path.read_text(encoding="utf-8") for path in sources]
    require(texts and not any("android.webkit" in text for text in texts),
            "The Android app runs no web content")


if __name__ == "__main__":
    check_lint(ET.parse(APP / "build/reports/lint-results-release.xml").getroot())
    check_policy(ET.parse(MAIN / "AndroidManifest.xml").getroot(),
                 ET.parse(MAIN / "res/xml/data_extraction_rules.xml").getroot(),
                 ET.parse(MAIN / "res/xml/backup_rules.xml").getroot())
    check_sources([*MAIN.rglob("*.kt"), *MAIN.rglob("*.java"), *MAIN.rglob("*.xml")])
    print("Android release lint and offline manifest policy passed")
