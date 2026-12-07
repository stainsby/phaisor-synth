#!/usr/bin/env bash
#
# Build the reference renderer described in docs/reference/dx7-reference-renderer.md.
#
# The four files this project adds to Dexed's engine are beside this script, in supplied/, and
# this script does the whole job. It needs g++ and git, and it fetches Dexed's source from GitHub.
#
# Usage:  ./build.sh [work directory]
# Result: <work directory>/render
#
set -euo pipefail

# The version of Dexed this project measures against. Every closeness figure in the reference
# documents was taken with a renderer built from this commit; a different one can give different
# figures, so moving it means measuring again.
PINNED=2e182b3db85c09083ab13c8b9b00565ce7d9ff85

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WORK="${1:-/tmp/refbuild}"
SOURCE="$WORK/dexed"
TREE="$WORK/msfa"

mkdir -p "$WORK"

# 1. Fetch the source, outside this repository. Nothing of Dexed is committed here.
if [ ! -d "$SOURCE/.git" ]; then
    echo "fetching Dexed at $PINNED"
    git clone --quiet --filter=blob:none --no-checkout https://github.com/asb2m10/dexed.git "$SOURCE"
fi
git -C "$SOURCE" checkout --quiet "$PINNED"

# 2. Assemble a tree of only the Apache-licensed engine files.
#
#    Two files in that directory carry no licence header -- Dexed's tuning support, which
#    reaches into a separate microtuning library and a user-interface framework. They are
#    skipped, and this project's own standard tuning stands in their place. Dexed's own
#    interface is GPL-3 and none of it is used: no interface code, no plugin framework, no
#    effects.
rm -rf "$TREE"
mkdir -p "$TREE"
copied=0
for f in "$SOURCE"/Source/msfa/*.cc "$SOURCE"/Source/msfa/*.h "$SOURCE"/Source/msfa/*.cpp; do
    case "$(basename "$f")" in tuning.cc|tuning.h) continue ;; esac
    if head -14 "$f" | grep -q "Apache License"; then
        cp "$f" "$TREE/"
        copied=$((copied + 1))
    fi
done
echo "engine files taken, all Apache-2.0: $copied"
if [ "$copied" -lt 20 ]; then
    echo "too few engine files: the licence check took $copied, expected at least 20" >&2
    exit 1
fi

# 3. Add the four files this project supplies. Their text is in supplied/ beside this script;
#    what each is for is said at the top of the file itself.
cp "$HERE"/supplied/tuning.h "$HERE"/supplied/libMTSClient.h "$HERE"/supplied/render.cc "$TREE/"
cp "$HERE"/supplied/Dexed.h "$WORK/"   # the engine includes it as "../Dexed.h"

# 4. Build.
cd "$TREE"
g++ -O2 -std=c++17 -I. -o "$WORK/render" \
    render.cc dx7note.cc env.cc exp2.cc fm_core.cc fm_op_kernel.cc \
    freqlut.cc lfo.cc pitchenv.cc sin.cc porta.cpp

echo "built: $WORK/render"
