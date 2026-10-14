# Pebblequill Parcel

Pebblequill Parcel is a hypothetical tool for a small archive that copies
incoming documents into a daily bundle. The implementation in `parcel.py`
chooses files using the limits in `parcel.toml`.

Run `python3 parcel.py incoming bundle` from this directory. The destination
must be a new directory. The command prints each copied filename. Read the
configuration before relying on a bundle to hold every document.
