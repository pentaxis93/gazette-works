"""Copy small text documents into a new bundle directory."""

import pathlib
import shutil
import sys
import tomllib

settings = tomllib.loads(pathlib.Path(__file__).with_name("parcel.toml").read_text())
source, destination = map(pathlib.Path, sys.argv[1:])
destination.mkdir()
for path in sorted(source.iterdir()):
    if path.is_file() and path.suffix in settings["extensions"]:
        if path.stat().st_size <= settings["max_bytes"]:
            shutil.copyfile(path, destination / path.name)
            print(path.name)
