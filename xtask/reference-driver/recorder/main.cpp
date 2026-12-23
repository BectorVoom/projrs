// Runs every n-th recorded test. Usage: search_recorder <part> <parts>
#include "gtest/gtest.h"
#include "recorder.hpp"

#include <cstdlib>

int main(int argc, char **argv) {
    if (argc != 3)
        return 2;
    const size_t part = strtoul(argv[1], nullptr, 10);
    const size_t parts = strtoul(argv[2], nullptr, 10);
    const auto &entries = ::testing::entries();
    for (size_t i = part; parts != 0 && i < entries.size(); i += parts) {
        recorder::test_name() =
            std::string(entries[i].suite) + "." + entries[i].name;
        try {
            entries[i].create()->run();
        } catch (const std::exception &error) {
            std::cerr << recorder::test_name() << ": " << error.what() << "\n";
        }
    }
    return 0;
}
