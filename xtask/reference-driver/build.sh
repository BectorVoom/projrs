#!/bin/sh
# Runs inside the container. Mounts: /src (PROJ, read-only), /driver (this
# directory, read-only), /build (writable). Usage: build.sh [jobs]
set -eu
flags="-O2 -ffp-contract=off"
cmake -S /src -B /build/proj \
  -DCMAKE_BUILD_TYPE=None \
  -DCMAKE_C_FLAGS="$flags" -DCMAKE_CXX_FLAGS="$flags" \
  -DBUILD_SHARED_LIBS=OFF -DBUILD_APPS=OFF -DBUILD_TESTING=OFF \
  -DENABLE_TIFF=OFF -DENABLE_CURL=OFF -DEMBED_RESOURCE_FILES=OFF
cmake --build /build/proj --target proj generate_proj_db -j "${1:-4}"
for driver in driver crs_driver plan_driver transform_driver; do
  gcc $flags -std=c11 -Wall -Wextra -Werror -I/src/src -c "/driver/$driver.c" -o "/build/$driver.o"
  g++ "/build/$driver.o" "$(find /build/proj -name libproj.a)" -lsqlite3 -lpthread -ldl -lm -o "/build/$driver"
done
g++ $flags -std=c++17 -Wall -Wextra -Werror -isystem /src/include -isystem /src/src \
  /driver/text_driver.cpp "$(find /build/proj -name libproj.a)" \
  -lsqlite3 -lpthread -ldl -lm -o /build/text_driver
