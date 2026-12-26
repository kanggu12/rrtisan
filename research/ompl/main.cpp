// Planners of OMPL and of rrtisan on the same maps, with the same test of a line, the same time and one thread each.
//   compare <map> <planner,...> <milliseconds,...> <seeds>
// A line of the output: map, planner, limit, seed, length, length after it was pulled tight, milliseconds for that.
#include <chrono>
#include <cmath>
#include <iostream>
#include <memory>
#include <sstream>
#include <string>
#include <vector>

#include <ompl/base/MotionValidator.h>
#include <ompl/base/objectives/PathLengthOptimizationObjective.h>
#include <ompl/base/spaces/RealVectorStateSpace.h>
#include <ompl/geometric/SimpleSetup.h>
#include <ompl/geometric/planners/informedtrees/ABITstar.h>
#include <ompl/geometric/planners/informedtrees/AITstar.h>
#include <ompl/geometric/planners/informedtrees/BITstar.h>
#include <ompl/geometric/planners/informedtrees/EITstar.h>
#include <ompl/geometric/planners/rrt/AORRTC.h>
#include <ompl/geometric/planners/rrt/InformedRRTstar.h>
#include <ompl/geometric/planners/rrt/RRTstar.h>
#include <ompl/util/RandomNumbers.h>

namespace ob = ompl::base;
namespace og = ompl::geometric;

struct Map;
extern "C" {
Map *rr_open(const char *name);
int rr_shape(const Map *, double *out);
bool rr_line(const Map *, const double *a, const double *b);
bool rr_point(const Map *, const double *a);
double rr_judge(const Map *, const double *p, size_t n);
double rr_tight(const Map *, const double *p, size_t n, double *took);
double rr_run(const Map *, const char *planner, unsigned long long seed, double limit, double *first);
}

static int dim;
// The third number of a flat map is zero.
static void read(const ob::State *s, double *p) {
    const double *v = s->as<ob::RealVectorStateSpace::StateType>()->values;
    for (int k = 0; k < 3; k++) p[k] = k < dim ? v[k] : 0;
}

struct Lines : ob::MotionValidator {
    const Map *m;
    Lines(const ob::SpaceInformationPtr &si, const Map *m) : ob::MotionValidator(si), m(m) {}
    bool checkMotion(const ob::State *a, const ob::State *b) const override {
        double p[3], q[3];
        read(a, p), read(b, q);
        const bool free = rr_line(m, p, q);
        free ? valid_++ : invalid_++;
        return free;
    }
    bool checkMotion(const ob::State *a, const ob::State *b, std::pair<ob::State *, double> &last) const override {
        if (checkMotion(a, b)) return true;
        if (last.first) si_->copyState(last.first, a);
        last.second = 0;
        return false;
    }
};

static ob::PlannerPtr planner(const std::string &name, const ob::SpaceInformationPtr &si) {
    if (name == "RRTstar") return std::make_shared<og::RRTstar>(si);
    if (name == "InformedRRTstar") return std::make_shared<og::InformedRRTstar>(si);
    if (name == "BITstar") return std::make_shared<og::BITstar>(si);
    if (name == "ABITstar") return std::make_shared<og::ABITstar>(si);
    if (name == "AITstar") return std::make_shared<og::AITstar>(si);
    if (name == "EITstar") return std::make_shared<og::EITstar>(si);
    if (name == "AORRTC") return std::make_shared<og::AORRTC>(si);
    std::cerr << "there is no planner " << name << "\n";
    std::exit(2);
}

static std::vector<std::string> words(const std::string &s) {
    std::vector<std::string> v;
    std::stringstream in(s);
    for (std::string w; std::getline(in, w, ',');) v.push_back(w);
    return v;
}

int main(int argc, char **argv) {
    if (argc != 5) return std::cerr << "compare <map> <planner,...> <milliseconds,...> <seeds>\n", 2;
    ompl::msg::setLogLevel(ompl::msg::LOG_NONE);
    // One seed for all: a run takes its numbers where the one before has stopped.
    ompl::RNG::setSeed(1);
    const Map *m = rr_open(argv[1]);
    if (!m) return std::cerr << "there is no example " << argv[1] << "\n", 2;
    double s[12];
    dim = rr_shape(m, s);
    for (const auto &limit : words(argv[3]))
        for (const auto &name : words(argv[2]))
            for (int seed = 1; seed <= std::stoi(argv[4]); seed++) {
                const double ms = std::stod(limit);
                std::cout << argv[1] << "," << name << "," << limit << "," << seed << ",";
                // Small letters are planners of rrtisan.
                if (std::islower(name[0])) {
                    double first;
                    std::cout << rr_run(m, name.c_str(), seed, ms, &first) << ",,\n" << std::flush;
                    continue;
                }
                auto space = std::make_shared<ob::RealVectorStateSpace>(dim);
                ob::RealVectorBounds bounds(dim);
                for (int k = 0; k < dim; k++) bounds.setLow(k, s[k]), bounds.setHigh(k, s[3 + k]);
                space->setBounds(bounds);
                og::SimpleSetup setup(space);
                const auto &si = setup.getSpaceInformation();
                setup.setStateValidityChecker([m](const ob::State *q) {
                    double p[3];
                    read(q, p);
                    return rr_point(m, p);
                });
                // Lines are not tested point by point; what looks at points alone, as EIT* does at first, never sees all of a line.
                si->setStateValidityCheckingResolution(1e-6);
                si->setMotionValidator(std::make_shared<Lines>(si, m));
                ob::ScopedState<ob::RealVectorStateSpace> a(space), b(space);
                for (int k = 0; k < dim; k++) a[k] = s[6 + k], b[k] = s[9 + k];
                setup.setStartAndGoalStates(a, b);
                setup.setOptimizationObjective(std::make_shared<ob::PathLengthOptimizationObjective>(si));
                setup.setPlanner(planner(name, si));
                // What is made ready counts, as it does for rrtisan.
                const auto t = std::chrono::steady_clock::now();
                setup.setup();
                const double spent = std::chrono::duration<double>(std::chrono::steady_clock::now() - t).count();
                setup.solve(std::max(0.0, ms / 1e3 - spent));
                double cost = INFINITY, tight = INFINITY, took = 0;
                if (setup.haveExactSolutionPath()) {
                    std::vector<double> p;
                    for (const auto *q : setup.getSolutionPath().getStates()) {
                        double v[3];
                        read(q, v);
                        p.insert(p.end(), v, v + 3);
                    }
                    cost = rr_judge(m, p.data(), p.size() / 3);
                    tight = rr_tight(m, p.data(), p.size() / 3, &took);
                }
                std::cout << cost << "," << tight << "," << took << "\n" << std::flush;
            }
}
