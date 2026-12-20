// Reads WKT with upstream and writes it again in every version.
//
// Input: texts that each end with a NUL byte. Output for each text: 1 if the
// strict reader accepts it, else 0, then one text per version. An empty text
// means that upstream cannot write or read the object. Every field ends with a
// NUL byte.

#include <cstdio>
#include <exception>
#include <iostream>
#include <string>

#include "proj/io.hpp"

using osgeo::proj::io::IWKTExportable;
using osgeo::proj::io::WKTFormatter;
using osgeo::proj::io::WKTParser;

static std::string convert(const std::string &text,
                           WKTFormatter::Convention version) {
    try {
        WKTParser parser;
        parser.setStrict(false);
        const auto object = parser.createFromWKT(text);
        const auto *exportable =
            dynamic_cast<const IWKTExportable *>(object.get());
        auto formatter = WKTFormatter::create(version);
        formatter->setMultiLine(false);
        return exportable ? exportable->exportToWKT(formatter.get()) : "";
    } catch (const std::exception &) {
        return "";
    }
}

static bool is_strict(const std::string &text) {
    try {
        WKTParser().createFromWKT(text);
        return true;
    } catch (const std::exception &) {
        return false;
    }
}

int main() {
    const WKTFormatter::Convention versions[] = {
        WKTFormatter::Convention::WKT2_2015,
        WKTFormatter::Convention::WKT2_2015_SIMPLIFIED,
        WKTFormatter::Convention::WKT2_2019,
        WKTFormatter::Convention::WKT2_2019_SIMPLIFIED,
        WKTFormatter::Convention::WKT1_GDAL,
        WKTFormatter::Convention::WKT1_ESRI,
    };
    std::string text;
    while (std::getline(std::cin, text, '\0')) {
        std::cout << (is_strict(text) ? '1' : '0') << '\0';
        for (const auto version : versions) {
            std::cout << convert(text, version) << '\0';
        }
    }
    return std::cout.good() ? 0 : 1;
}
