#!/bin/sh
# Runs inside the container. Mounts: /src (PROJ, read-only), /driver (this
# directory, read-only), /build (writable). Usage: build.sh [jobs]
set -eu
flags="-O2 -ffp-contract=off"
cmake -S /src -B /build/proj \
  -DCMAKE_BUILD_TYPE=None \
  -DCMAKE_C_FLAGS="$flags" -DCMAKE_CXX_FLAGS="$flags" \
  -DBUILD_SHARED_LIBS=OFF -DBUILD_APPS=OFF -DBUILD_TESTING=OFF \
  -DENABLE_TIFF=ON -DENABLE_CURL=OFF -DEMBED_RESOURCE_FILES=OFF
cmake --build /build/proj --target proj generate_proj_db -j "${1:-4}"
for driver in driver crs_driver plan_driver transform_driver; do
  gcc $flags -std=c11 -Wall -Wextra -Werror -I/src/src -c "/driver/$driver.c" -o "/build/$driver.o"
  g++ "/build/$driver.o" "$(find /build/proj -name libproj.a)" -ltiff -lsqlite3 -lpthread -ldl -lm -o "/build/$driver"
done
for driver in text_driver operation_driver; do
  g++ $flags -std=c++17 -Wall -Wextra -Werror -isystem /src/include -isystem /src/src \
    "/driver/$driver.cpp" "$(find /build/proj -name libproj.a)" \
    -ltiff -lsqlite3 -lpthread -ldl -lm -o "/build/$driver"
done
gcc $flags -std=c11 -Wall -Wextra -Werror /driver/tiff_writer.c -ltiff -lm -o /build/tiff_writer

# The unit tests of the planner, with a recorder in place of its factory.
sed 's/CoordinateOperationFactory::create()/recorder::factory()/g' \
  /src/test/unit/test_operationfactory.cpp > /build/recorded_tests.cpp
recorder="-std=c++17 -w -I/driver/recorder -I/src/src -I/src/include -I/src/test/unit -I/build/proj/src"
g++ $recorder -include /driver/recorder/recorder.hpp -c /build/recorded_tests.cpp -o /build/recorded_tests.o &
compiler=$!
g++ $recorder -c /driver/recorder/main.cpp -o /build/recorder_main.o
wait "$compiler"
g++ /build/recorded_tests.o /build/recorder_main.o "$(find /build/proj -name libproj.a)" \
  -ltiff -lsqlite3 -lpthread -ldl -lm -o /build/search_recorder
