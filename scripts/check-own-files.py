"""The bar and Task Manager have administrator rights and write into folders that every program of the user may change. They do that
with the rights of the user (common/src/as_user.rs), so that a folder that leads elsewhere is refused by Windows. This finds the
places that write without it. Put new ones through `as_user`; the list below is for what is not in a folder of the user."""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
PLACES = ["plugins/topbar/src", "plugins/rtaskmgr-win32/src"]
WRITES = re.compile(r"\bfs::(write|copy|rename|hard_link|remove_file|remove_dir|remove_dir_all|create_dir|create_dir_all)\(|\bFile::create|\bOpenOptions::new\(\)|\bFile::options\(\)|\.Save\(|write_atomic|SaveImageToFile\(")
# file, a part of the line, why
ALLOWED = [
    ("plugins/topbar/src/shared.rs", "OpenOptions::new().read(true)", "only reads"),
    ("plugins/topbar/src/settings/reset.rs", "std::fs::remove_file(f)", "%ProgramData%"),
    ("plugins/topbar/src/pins/load.rs", "std::fs::copy(source, dest)?", "inside as_the_user"),
    ("plugins/topbar/src/pins/load.rs", "options().read(true)", "only reads"),
    ("plugins/rtaskmgr-win32/src/boost/", "", "%ProgramData%"),
    ("plugins/rtaskmgr-win32/src/store.rs", "fs::create_dir_all(dir()).and_then", "inside as_the_user"),
]


def code_lines(text):
    """Line number and text, without comments and without the tests."""
    lines = text.splitlines()
    tests = False
    for i, line in enumerate(lines):
        if line == "#[cfg(test)]" and i + 1 < len(lines) and re.match(r"(pub )?mod \w+ \{", lines[i + 1]):
            tests = True
        if not tests and not line.lstrip().startswith("//"):
            yield i + 1, line
        if line == "}":
            tests = False


def main():
    bad = []
    for place in PLACES:
        for path in sorted((ROOT / place).rglob("*.rs")):
            name = path.relative_to(ROOT).as_posix()
            if "test" in path.stem:
                continue
            for number, line in code_lines(path.read_text(encoding="utf-8")):
                if WRITES.search(line) and "as_the_user" not in line and not any(name.startswith(f) and part in line for f, part, _ in ALLOWED):
                    bad.append(f"{name}:{number}: {line.strip()[:150]}")
    print("\n".join(bad))
    print(f"{len(bad)} place(s) write into folders of the user with administrator rights")
    sys.exit(1 if bad else 0)


main()
