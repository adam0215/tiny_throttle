#!/bin/zsh
set -eu
cd "${0:A:h}"
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
exec cargo fly "$@"
