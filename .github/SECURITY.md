# Security

## Reporting a vulnerability

Report a security problem privately: on GitHub, open the repository's **Security** tab and choose **Report a
vulnerability**.

Say what an attacker can do, how to reproduce it, and which version you ran (a release tag or a commit). The
maintainer replies, agrees on a fix with you, and publishes an advisory with the fixed release. It credits you unless
you ask otherwise.

The latest release and `main` get security fixes.

## What matters most

rrtisan runs on your own machine, listens on `127.0.0.1` only and has no accounts. Report any of these:

- a web page from another site that gets the program to do something, or reads its answers;
- a map, a picture or a path from someone else that makes the program or the page run code, or read or write a file;
- the server answering anyone but this machine, or showing its pages to agents where that was not allowed;
- an agent that gets more from this machine than [its tools](../docs/agents.md#what-it-can-and-cannot-reach) are meant to give;
- a map file that makes the program run out of memory, although it keeps the limits of the format.

`--plug` runs the command that is given to it. That is what it is for.
