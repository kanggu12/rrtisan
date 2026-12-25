#!/usr/bin/env python3
"""Pastes the line of the README into a terminal of its own: rrtisan has to be installed, start, and end with Ctrl+C.

python3 scripts/tryterminal.py ADDRESS_OF_THE_INSTALL_SCRIPT        for scripts/tryinstall.sh; it installs for the user
"""

import os
import pty
import sys
import urllib.request

person, terminal = pty.fork()
if person == 0:
    os.execvp("sh", ["sh", "-c", f"curl -fsSL {sys.argv[1]} | sh"])
said = b""
while b"Ctrl+C ends it" not in said:
    # Ends with an error if the script is over without having started it.
    said += os.read(terminal, 1000)
page = "http://" + said.split(b"at http://")[1].split()[0].decode()
assert b"<title>rrtisan" in urllib.request.urlopen(page).read(), said
os.write(terminal, b"\x03")
os.waitpid(person, 0)
print("it starts in a terminal, and ends")
