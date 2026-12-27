// Planners of OMPL and of rrtisan on the same maps, with the same test of a line, the same time and one thread each.
//   compare <map> <planner,...> <milliseconds,...> <seeds> [paths]
// A line of the output: map, planner, limit, seed, cost, cost after it was pulled tight, milliseconds for that. With the word
// `paths` one more: the corners of the path, each with x, y, z and time.
//
// Where nothing moves the cost is the length. On a map on which something moves, a state has the time as one more number, a line has to
// lead forward in time within the greatest speed, and the cost is the kinetic action. ST-RRT* has a space of its own and looks for the
// earliest arrival; the vehicle then waits at the goal. AIT*, EIT* and AORRTC take a line for free in both directions if it is in one,
// so they are for maps without motion only.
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
#include <ompl/base/spaces/SpaceTimeStateSpace.h>
#include <ompl/geometric/SimpleSetup.h>
#include <ompl/geometric/planners/informedtrees/ABITstar.h>
#include <ompl/geometric/planners/informedtrees/AITstar.h>
#include <ompl/geometric/planners/informedtrees/BITstar.h>
#include <ompl/geometric/planners/informedtrees/EITstar.h>
#include <ompl/geometric/planners/rrt/AORRTC.h>
#include <ompl/geometric/planners/rrt/InformedRRTstar.h>
#include <ompl/geometric/planners/rrt/RRTstar.h>
#include <ompl/geometric/planners/rrt/STRRTstar.h>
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
size_t rr_path(double *out, size_t most);
}

static int dim;
// Time of the map, or zero if nothing moves, greatest speed, and the length that counts as much as a second in distances.
static double last, fast, pace;
// Whether states are those of the space of ST-RRT*.
static bool pairs;

// Place and time of a state. The third number of a flat map is zero.
static void read(const ob::State *s, double *p) {
    const auto *whole = s->as<ob::CompoundState>();
    const double *v = (pairs ? whole->as<ob::RealVectorStateSpace::StateType>(0) : s->as<ob::RealVectorStateSpace::StateType>())->values;
    for (int k = 0; k < 3; k++) p[k] = k < dim ? v[k] : 0;
    p[3] = last == 0 ? 0 : pairs ? whole->as<ob::TimeStateSpace::StateType>(1)->position : v[dim] / pace;
}

// Whether the vehicle can be at one event after the other.
static bool causal(const double *p, const double *q) {
    const double t = q[3] - p[3], d = std::hypot(q[0] - p[0], q[1] - p[1], q[2] - p[2]);
    return last == 0 || (t > 0 && d <= fast * t * (1 + 1e-9));
}

// The kinetic action. It is not the same in both directions, for one of them does not exist.
struct Action : ob::OptimizationObjective {
    const double *goal;
    Action(const ob::SpaceInformationPtr &si, const double *goal) : ob::OptimizationObjective(si), goal(goal) {
        setCostToGoHeuristic([this](const ob::State *s, const ob::Goal *) {
            double p[4];
            read(s, p);
            return line(p, this->goal);
        });
    }
    static ob::Cost line(const double *p, const double *q) {
        if (p[0] == q[0] && p[1] == q[1] && p[2] == q[2] && p[3] == q[3]) return ob::Cost(0);
        if (!causal(p, q)) return ob::Cost(INFINITY);
        const double d = std::hypot(q[0] - p[0], q[1] - p[1], q[2] - p[2]);
        return ob::Cost(d * d / (2 * (q[3] - p[3])));
    }
    ob::Cost stateCost(const ob::State *) const override { return ob::Cost(0); }
    ob::Cost motionCost(const ob::State *a, const ob::State *b) const override {
        double p[4], q[4];
        read(a, p), read(b, q);
        return line(p, q);
    }
    ob::Cost motionCostHeuristic(const ob::State *a, const ob::State *b) const override { return motionCost(a, b); }
    bool isSymmetric() const override { return false; }
};

struct Lines : ob::MotionValidator {
    const Map *m;
    Lines(const ob::SpaceInformationPtr &si, const Map *m) : ob::MotionValidator(si), m(m) {}
    bool checkMotion(const ob::State *a, const ob::State *b) const override {
        double p[4], q[4];
        read(a, p), read(b, q);
        const bool free = causal(p, q) && rr_line(m, p, q);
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
    if (name == "STRRTstar") return std::make_shared<og::STRRTstar>(si);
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

// Ends a line of the output, with the path in it if paths are asked for.
static void ending(bool paths, const std::vector<double> &p) {
    if (paths) std::cout << ",";
    // A space between the numbers of a corner, and a semicolon between corners.
    for (size_t i = 0; paths && i < p.size(); i++) std::cout << (i == 0 ? "" : i % 4 ? " " : ";") << p[i];
    std::cout << "\n" << std::flush;
}

int main(int argc, char **argv) {
    const bool paths = argc == 6 && std::string(argv[5]) == "paths";
    if (argc != 5 && !paths) return std::cerr << "compare <map> <planner,...> <milliseconds,...> <seeds> [paths]\n", 2;
    ompl::msg::setLogLevel(ompl::msg::LOG_NONE);
    // Six digits, which is what a stream gives by itself, are too few to tell the best path from one that is almost as good.
    std::cout.precision(12);
    // One seed for all: a run takes its numbers where the one before has stopped.
    ompl::RNG::setSeed(1);
    const Map *m = rr_open(argv[1]);
    if (!m) return std::cerr << "there is no example " << argv[1] << "\n", 2;
    double s[15];
    dim = rr_shape(m, s);
    last = s[12], fast = s[13], pace = s[14];
    double from[4] = {s[6], s[7], s[8], 0}, to[4] = {s[9], s[10], s[11], last};
    for (const auto &limit : words(argv[3]))
        for (const auto &name : words(argv[2]))
            for (int seed = 1; seed <= std::stoi(argv[4]); seed++) {
                const double ms = std::stod(limit);
                std::cout << argv[1] << "," << name << "," << limit << "," << seed << ",";
                // Small letters are planners of rrtisan.
                if (std::islower(name[0])) {
                    double first, took = 0;
                    const double cost = rr_run(m, name.c_str(), seed, ms, &first);
                    // The corners of that path: how many numbers there are, and then the numbers.
                    std::vector<double> p(rr_path(nullptr, 0));
                    rr_path(p.data(), p.size());
                    // Pulled tight in the same way as the paths of the others.
                    const double tight = p.empty() ? INFINITY : rr_tight(m, p.data(), p.size() / 4, &took);
                    std::cout << cost << "," << tight << "," << took;
                    ending(paths, p);
                    continue;
                }
                pairs = name == "STRRTstar";
                const bool timed = last > 0 && !pairs;
                auto places = std::make_shared<ob::RealVectorStateSpace>(dim + timed);
                ob::RealVectorBounds bounds(dim + timed);
                for (int k = 0; k < dim; k++) bounds.setLow(k, s[k]), bounds.setHigh(k, s[3 + k]);
                if (timed) bounds.setLow(dim, 0), bounds.setHigh(dim, last * pace);
                places->setBounds(bounds);
                ob::StateSpacePtr space = places;
                if (pairs) {
                    auto both = std::make_shared<ob::SpaceTimeStateSpace>(places, fast);
                    both->setTimeBounds(0, last);
                    space = both;
                }
                og::SimpleSetup setup(space);
                const auto &si = setup.getSpaceInformation();
                setup.setStateValidityChecker([m](const ob::State *q) {
                    double p[4];
                    read(q, p);
                    return rr_point(m, p);
                });
                // Lines are not tested point by point; what looks at points alone, as EIT* does at first, never sees all of a line.
                si->setStateValidityCheckingResolution(1e-6);
                si->setMotionValidator(std::make_shared<Lines>(si, m));
                ob::ScopedState<> a(space), b(space);
                for (int k = 0; k < dim; k++) a[k] = from[k], b[k] = to[k];
                if (last > 0) a[dim] = 0, b[dim] = pairs ? last : last * pace;
                setup.setStartAndGoalStates(a, b);
                if (timed)
                    setup.setOptimizationObjective(std::make_shared<Action>(si, to));
                else if (!pairs)
                    setup.setOptimizationObjective(std::make_shared<ob::PathLengthOptimizationObjective>(si));
                setup.setPlanner(planner(name, si));
                // What is made ready counts, as it does for rrtisan.
                const auto t = std::chrono::steady_clock::now();
                setup.setup();
                const double spent = std::chrono::duration<double>(std::chrono::steady_clock::now() - t).count();
                setup.solve(std::max(0.0, ms / 1e3 - spent));
                double cost = INFINITY, tight = INFINITY, took = 0;
                std::vector<double> p;
                if (setup.haveExactSolutionPath()) {
                    for (const auto *q : setup.getSolutionPath().getStates()) {
                        double v[4];
                        read(q, v);
                        p.insert(p.end(), v, v + 4);
                    }
                    // Whoever arrives early waits.
                    if (p.back() < last * (1 - 1e-12)) p.insert(p.end(), to, to + 4);
                    cost = rr_judge(m, p.data(), p.size() / 4);
                    tight = rr_tight(m, p.data(), p.size() / 4, &took);
                }
                std::cout << cost << "," << tight << "," << took;
                ending(paths, p);
            }
}
