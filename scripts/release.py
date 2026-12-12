"""Create a tagged release and publish the selected version to its upstream."""

import argparse
from datetime import datetime, timezone
from pathlib import Path
import re
import subprocess
import sys


CARGO_TOML = Path("Cargo.toml")
CARGO_LOCK = Path("Cargo.lock")
CHANGELOG = Path("CHANGELOG.md")
VERSION = re.compile(
    r"(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)\.(?:0|[1-9][0-9]*)"
    r"(?:-(?:alpha|beta|rc)\.(?:[1-9][0-9]*))?"
)
CARGO_VERSION = re.compile(r'(^version\s*=\s*")([^"]+)(")', re.MULTILINE)
LOCK_PACKAGE = re.compile(
    r'(\[\[package\]\]\nname = "canontree"\nversion = ")([^"]+)(")'
)
UNRELEASED = "## [Unreleased]\n"


def git(*arguments: str) -> str:
    return subprocess.check_output(("git", *arguments), text=True).strip()


def require_clean() -> None:
    if git("status", "--porcelain"):
        raise ValueError("Commit the reviewed work before creating or pushing a release.")


def parse_version(version: str) -> tuple[int, int, int, int, int]:
    if not VERSION.fullmatch(version):
        raise ValueError(
            "Enter a SemVer version (MAJOR.MINOR.PATCH or MAJOR.MINOR.PATCH-rc.N)."
        )
    core, _, pre = version.partition("-")
    major, minor, patch = map(int, core.split("."))
    if not pre:
        return (major, minor, patch, 9, 0)
    stage_name, stage_num = pre.split(".")
    stage_rank = {"alpha": 1, "beta": 2, "rc": 3}[stage_name]
    return (major, minor, patch, stage_rank, int(stage_num))


def current_version(cargo_toml: str) -> str:
    match = CARGO_VERSION.search(cargo_toml)
    if not match:
        raise ValueError("Could not locate package version in Cargo.toml.")
    return match.group(2)


def update_changelog(changelog: str, version: str) -> str:
    start, marker, body = changelog.partition(UNRELEASED)
    if not marker or not body.split("\n## ", 1)[0].strip():
        raise ValueError("Add notes under Unreleased in CHANGELOG.md.")
    date = datetime.now(timezone.utc).date().isoformat()
    return f"{start}{marker}\n## [{version}] - {date}\n{body}"


def release() -> None:
    require_clean()
    revision = git("rev-parse", "HEAD")
    cargo_text = CARGO_TOML.read_text()
    lock_text = CARGO_LOCK.read_text()
    changelog_text = CHANGELOG.read_text()
    current = current_version(cargo_text)

    version = input(f"Release version (current {current}): ").strip()
    if parse_version(version) < parse_version(current):
        raise ValueError(f"Choose {current} (if untagged) or a version after {current}.")
    tag = f"v{version}"
    if git("tag", "--list", tag):
        raise ValueError(f"Tag {tag} already exists.")

    updated_cargo = CARGO_VERSION.sub(rf"\g<1>{version}\g<3>", cargo_text, count=1)
    updated_lock = LOCK_PACKAGE.sub(rf"\g<1>{version}\g<3>", lock_text, count=1)
    updated_changelog = update_changelog(changelog_text, version)

    changes = [
        (CARGO_TOML, cargo_text, updated_cargo),
        (CARGO_LOCK, lock_text, updated_lock),
        (CHANGELOG, changelog_text, updated_changelog),
    ]
    try:
        for path, _, updated in changes:
            path.write_text(updated)
        subprocess.run(("make", "check"), check=True)
        subprocess.run(
            (
                "git",
                "commit",
                "--only",
                "-m",
                f"chore(release): {version}",
                "--",
                str(CARGO_TOML),
                str(CARGO_LOCK),
                str(CHANGELOG),
            ),
            check=True,
        )
    except (OSError, subprocess.CalledProcessError):
        if git("rev-parse", "HEAD") == revision:
            for path, original, _ in changes:
                path.write_text(original)
        raise

    subprocess.run(("git", "tag", "-a", tag, "-m", f"Release {version}"), check=True)
    print(f"Created {tag}.")


def push_release() -> None:
    require_clean()
    version = current_version(CARGO_TOML.read_text())
    parse_version(version)
    tag = f"refs/tags/v{version}"
    release_revision = git("rev-parse", "--verify", f"{tag}^{{commit}}")
    revision = git("rev-parse", "HEAD")
    if release_revision != revision:
        raise ValueError("The selected release tag must point to HEAD.")
    branch = git("symbolic-ref", "--short", "HEAD")
    remote = git("config", "--get", f"branch.{branch}.remote")
    destination = git("config", "--get", f"branch.{branch}.merge")
    subprocess.run(
        (
            "git",
            "push",
            "--no-follow-tags",
            "--atomic",
            remote,
            f"{revision}:{destination}",
            f"{tag}:{tag}",
        ),
        check=True,
    )


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--push", action="store_true")
    args = parser.parse_args()
    try:
        (push_release if args.push else release)()
    except (ValueError, EOFError, OSError, subprocess.CalledProcessError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
