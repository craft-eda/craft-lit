"""Validate the acceptance index and summarize executed Rust integration tests."""
import pathlib
import subprocess
import re
import sys

spec = pathlib.Path("docs/spec.md").read_text()
requirements = set(re.findall(r"^## ([A-Z]+-\d+) ", spec, re.M))
cases = subprocess.check_output(
    ["cargo", "test", "--workspace", "--locked", "--tests", "--", "--list"],
    text=True,
)
names = {line.removesuffix(": test") for line in cases.splitlines() if line.endswith(": test")}
mapped = set()
print("## Indexed examples\n\n| Requirement | Rust test |\n|---|---|")
for line in pathlib.Path("docs/examples.tsv").read_text().splitlines():
    requirement, name = line.split("\t")
    if requirement not in requirements or name not in names:
        sys.exit(f"Unknown requirement or test in {line!r}")
    mapped.add(requirement)
    print(f"| {requirement} | `{name}` |")
if not mapped:
    sys.exit("No examples indexed")
print("\nRequirements without indexed examples:", ", ".join(sorted(requirements - mapped)) or "none")
print("\nAn index entry indicates an example exists. It does not establish conformance.")
