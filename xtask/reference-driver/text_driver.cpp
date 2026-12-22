// Reads WKT, PROJJSON, or PROJ strings with upstream and writes it again in every format.
//
// Input: texts that each end with a NUL byte. Output for each text: 1 if the
// strict reader accepts it, else 0, then one text per version of WKT, and
// PROJJSON. An empty text means that upstream cannot write or read the object.
// Every field ends with a NUL byte.

#include <cstdio>
#include <exception>
#include <iostream>
#include <string>

#include "proj/io.hpp"

using osgeo::proj::io::createFromUserInput;
using osgeo::proj::io::IJSONExportable;
using osgeo::proj::io::IWKTExportable;
using osgeo::proj::io::JSONFormatter;
using osgeo::proj::io::PROJStringParser;
using osgeo::proj::io::WKTFormatter;
using osgeo::proj::io::WKTParser;
using osgeo::proj::util::BaseObjectNNPtr;

static BaseObjectNNPtr read(const std::string &text, bool strict) {
    if (text.find_first_not_of(" \n") == text.find('{')) {
        return createFromUserInput(text, nullptr);
    }
    if (text.find('[') == std::string::npos) {
        return PROJStringParser().createFromPROJString(text);
    }
    WKTParser parser;
    parser.setStrict(strict);
    return parser.createFromWKT(text);
}

static std::string to_wkt(const std::string &text,
                          WKTFormatter::Convention version) {
    try {
        const auto object = read(text, false);
        const auto *exportable =
            dynamic_cast<const IWKTExportable *>(object.get());
        auto formatter = WKTFormatter::create(version);
        formatter->setMultiLine(false);
        return exportable ? exportable->exportToWKT(formatter.get()) : "";
    } catch (const std::exception &) {
        return "";
    }
}

static std::string to_json(const std::string &text) {
    try {
        const auto object = read(text, false);
        const auto *exportable =
            dynamic_cast<const IJSONExportable *>(object.get());
        auto formatter = JSONFormatter::create();
        formatter->setMultiLine(false);
        return exportable ? exportable->exportToJSON(formatter.get()) : "";
    } catch (const std::exception &) {
        return "";
    }
}

static bool is_strict(const std::string &text) {
    try {
        read(text, true);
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
            std::cout << to_wkt(text, version) << '\0';
        }
        std::cout << to_json(text) << '\0';
    }
    return std::cout.good() ? 0 : 1;
}
