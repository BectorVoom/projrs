// Writes the texts of every coordinate operation of proj.db for
// `cargo xtask gen-reference`.
//
// Usage: operation_driver <part> <parts>
// Output for each operation: its authority and code, then WKT2:2019, PROJJSON,
// and the PROJ string of the operation, of its inverse, and of what the reader
// makes from its WKT. An empty text means that upstream cannot write or read
// it. Every field ends with a NUL byte.

#include <cstdlib>
#include <exception>
#include <iostream>
#include <string>

#include "proj/coordinateoperation.hpp"
#include "proj/io.hpp"

using namespace osgeo::proj;
using operation::CoordinateOperation;
using operation::CoordinateOperationPtr;

static std::string wkt(const CoordinateOperation &operation) {
    try {
        auto formatter =
            io::WKTFormatter::create(io::WKTFormatter::Convention::WKT2_2019);
        formatter->setMultiLine(false);
        return operation.exportToWKT(formatter.get());
    } catch (const std::exception &) {
        return "";
    }
}

static std::string json(const CoordinateOperation &operation) {
    try {
        auto formatter = io::JSONFormatter::create();
        formatter->setMultiLine(false);
        return operation.exportToJSON(formatter.get());
    } catch (const std::exception &) {
        return "";
    }
}

static std::string proj(const CoordinateOperation &operation) {
    try {
        return operation.exportToPROJString(
            io::PROJStringFormatter::create().get());
    } catch (const std::exception &) {
        return "";
    }
}

static void write(const CoordinateOperationPtr &operation) {
    for (const auto text : {wkt, json, proj}) {
        std::cout << (operation ? text(*operation) : "") << '\0';
    }
}

static CoordinateOperationPtr create(const io::AuthorityFactory &factory,
                                     const std::string &code) {
    try {
        return factory.createCoordinateOperation(code, false).as_nullable();
    } catch (const std::exception &) {
        // Some parameters in the database are not numbers.
        return nullptr;
    }
}

static CoordinateOperationPtr inverse(const CoordinateOperation &operation) {
    try {
        return operation.inverse().as_nullable();
    } catch (const std::exception &) {
        return nullptr;
    }
}

static CoordinateOperationPtr read(const std::string &text) {
    try {
        return util::nn_dynamic_pointer_cast<CoordinateOperation>(
            io::WKTParser().createFromWKT(text));
    } catch (const std::exception &) {
        return nullptr;
    }
}

int main(int argc, char **argv) {
    if (argc != 3) {
        std::cerr << "usage: operation_driver <part> <parts>\n";
        return 1;
    }
    const int part = std::atoi(argv[1]);
    const int parts = std::atoi(argv[2]);
    auto database = io::DatabaseContext::create();
    int index = 0;
    for (const auto &authority : database->getAuthorities()) {
        auto factory = io::AuthorityFactory::create(database, authority);
        for (const auto &code : factory->getAuthorityCodes(
                 io::AuthorityFactory::ObjectType::COORDINATE_OPERATION)) {
            if (index++ % parts != part) {
                continue;
            }
            const auto operation = create(*factory, code);
            std::cout << authority << ':' << code << '\0';
            write(operation);
            write(operation ? inverse(*operation) : nullptr);
            write(operation ? read(wkt(*operation)) : nullptr);
        }
    }
    return std::cout.good() ? 0 : 1;
}
