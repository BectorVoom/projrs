// Records what the unit tests of the planner ask for, and what they get.
//
// `build.sh` includes this file in a copy of test_operationfactory.cpp in which
// `recorder::factory()` replaces `CoordinateOperationFactory::create()`.
//
// A record is:
//   # suite.name
//   < source CRS, as a code or as PROJJSON
//   > target CRS
//   @ options as `key=value`
//   one line for each operation: name, accuracy, `ballpark` or `-`, area, and
//   PROJ string, with tabs between them; or `! message` if the search fails
#pragma once

#include "proj/coordinateoperation.hpp"
#include "proj/coordinates.hpp"
#include "proj/crs.hpp"
#include "proj/io.hpp"
#include "proj/metadata.hpp"

#include <cstdio>
#include <iostream>
#include <string>
#include <vector>

namespace recorder {

using namespace osgeo::proj;
using operation::CoordinateOperationContext;
using operation::CoordinateOperationContextNNPtr;
using operation::CoordinateOperationFactory;
using operation::CoordinateOperationNNPtr;
using Metadata = coordinates::CoordinateMetadataNNPtr;
using Operations = std::vector<CoordinateOperationNNPtr>;

inline std::string &test_name() {
    static std::string name;
    return name;
}

inline io::DatabaseContextNNPtr database() {
    static auto context = io::DatabaseContext::create();
    return context;
}

inline std::string number(double value) {
    char text[40];
    snprintf(text, sizeof text, "%.17g", value);
    return text;
}

// Joins the lines of a text, without the spaces at the start of each line.
inline std::string one_line(const std::string &text) {
    std::string result;
    bool at_start = false;
    for (char c : text) {
        if (c == '\n') {
            at_start = true;
        } else if (!at_start || c != ' ') {
            at_start = false;
            result += c;
        }
    }
    return result;
}

inline std::string escaped(const std::string &text) {
    std::string result;
    for (char c : text) {
        if (c == '\n')
            result += "\\n";
        else
            result += c;
    }
    return result;
}

inline std::string to_json(const crs::CRSNNPtr &crs) {
    return crs->exportToJSON(io::JSONFormatter::create(database()).get());
}

// The code of the CRS if the database has exactly this one, else PROJJSON.
inline std::string write(const crs::CRSNNPtr &crs) {
    const auto json = to_json(crs);
    for (const auto &id : crs->identifiers()) {
        try {
            const auto factory =
                io::AuthorityFactory::create(database(), *id->codeSpace());
            const auto known =
                factory->createCoordinateReferenceSystem(id->code());
            if (to_json(known) == json &&
                known->isEquivalentTo(crs.get(),
                                      util::IComparable::Criterion::STRICT))
                return *id->codeSpace() + ":" + id->code();
        } catch (const std::exception &) {
        }
    }
    return one_line(json);
}

inline crs::CRSNNPtr read(const std::string &text) {
    return NN_NO_CHECK(util::nn_dynamic_pointer_cast<crs::CRS>(
        io::createFromUserInput(text, database(), false)));
}

inline std::string area(const metadata::ExtentPtr &extent) {
    if (!extent || extent->geographicElements().empty())
        return "-";
    const auto box =
        util::nn_dynamic_pointer_cast<metadata::GeographicBoundingBox>(
            extent->geographicElements()[0]);
    if (!box)
        return "-";
    return number(box->westBoundLongitude()) + "," +
           number(box->southBoundLatitude()) + "," +
           number(box->eastBoundLongitude()) + "," +
           number(box->northBoundLatitude());
}

inline std::string describe(const Operations &operations) {
    std::string result;
    for (const auto &operation : operations) {
        const auto &accuracies = operation->coordinateOperationAccuracies();
        const auto &domains = operation->domains();
        result += escaped(operation->nameStr()) + "\t" +
                  (accuracies.empty() ? "-" : accuracies[0]->value()) + "\t" +
                  (operation->hasBallparkTransformation() ? "ballpark" : "-") +
                  "\t" +
                  (domains.empty() ? "-"
                                   : area(domains[0]->domainOfValidity())) +
                  "\t";
        try {
            const auto formatter = io::PROJStringFormatter::create();
            result += escaped(operation->exportToPROJString(formatter.get()));
        } catch (const std::exception &) {
            result += "-";
        }
        result += "\n";
    }
    return result;
}

inline std::string options(const CoordinateOperationContext &context) {
    const auto &factory = context.getAuthorityFactory();
    std::string result =
        "catalog=" + (factory ? factory->getAuthority() : std::string("-"));
    const auto add = [&result](const char *key, const std::string &value) {
        result += std::string(" ") + key + "=" + value;
    };
    const auto add_enum = [&add](const char *key, auto value) {
        add(key, std::to_string(static_cast<int>(value)));
    };
    if (context.getAreaOfInterest())
        add("area", area(context.getAreaOfInterest()));
    if (context.getDesiredAccuracy() != 0)
        add("accuracy", number(context.getDesiredAccuracy()));
    add_enum("extent", context.getSourceAndTargetCRSExtentUse());
    add_enum("spatial", context.getSpatialCriterion());
    add_enum("grids", context.getGridAvailabilityUse());
    add_enum("intermediate", context.getAllowUseIntermediateCRS());
    add_enum("names", context.getUsePROJAlternativeGridNames());
    add_enum("superseded", !context.getDiscardSuperseded());
    add_enum("ballpark", context.getAllowBallparkTransformations());
    for (const auto &id : context.getIntermediateCRS())
        add("over", id.first + ":" + id.second);
    return result;
}

inline const crs::CRSNNPtr &crs_of(const crs::CRSNNPtr &crs) { return crs; }
inline crs::CRSNNPtr crs_of(const Metadata &metadata) {
    return metadata->crs();
}
inline std::string epoch_of(const char *, const crs::CRSNNPtr &) { return ""; }
inline std::string epoch_of(const char *key, const Metadata &metadata) {
    if (!metadata->coordinateEpoch().has_value())
        return "";
    return std::string(" ") + key + "=" +
           number(metadata->coordinateEpochAsDecimalYear());
}

// Has the functions of the factory that the tests call.
class Factory {
  public:
    template <class Source, class Target>
    Operations createOperations(const Source &source, const Target &target,
                                const CoordinateOperationContextNNPtr &context) const {
        const auto run = [&]() {
            return factory_->createOperations(source, target, context);
        };
        record(run, source, target, context);
        return run();
    }

    operation::CoordinateOperationPtr
    createOperation(const crs::CRSNNPtr &source,
                    const crs::CRSNNPtr &target) const {
        const auto context =
            CoordinateOperationContext::create(nullptr, nullptr, 0.0);
        createOperations(source, target, context);
        return factory_->createOperation(source, target);
    }

  private:
    operation::CoordinateOperationFactoryNNPtr factory_ =
        CoordinateOperationFactory::create();

    template <class Run> static std::string result_of(const Run &run) {
        try {
            return describe(run());
        } catch (const std::exception &error) {
            return "! " + escaped(error.what()) + "\n";
        }
    }

    // Some CRSs that the tests build in code lose details as text. The record
    // then has the result for the text, so that it always fits its CRSs.
    template <class Run, class Source, class Target>
    void record(const Run &run, const Source &source, const Target &target,
                const CoordinateOperationContextNNPtr &context) const {
        const auto from = write(crs_of(source));
        const auto to = write(crs_of(target));
        const auto epochs = epoch_of("from", source) + epoch_of("to", target);
        const auto run_text = [&]() {
            return factory_->createOperations(read(from), read(to), context);
        };
        const auto result =
            epochs.empty() ? result_of(run_text) : result_of(run);
        std::cout << "# " << test_name() << "\n< " << from << "\n> " << to
                  << "\n@ " << options(*context) << epochs << "\n"
                  << result;
    }
};

inline const Factory *factory() {
    static const Factory instance;
    return &instance;
}

} // namespace recorder
