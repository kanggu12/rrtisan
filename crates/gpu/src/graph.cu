// A graph of random states that is made, checked and searched on the graphics card alone.
//
// `scripts/gpu.sh` turns this file into `graph.ptx`, which the program carries in itself and the driver translates for the card that is
// there. Nothing here is needed to build the program. The structures are those of `worker.rs`: both have to change together.
//
// All sums of double precision are done as they are written (-fmad=false), so a line that is free here is free on the processor too.

typedef unsigned long long u64;

// Four boxes of the tree side by side, by axis and then by box. They are larger than the parts by more than single precision can be wrong.
struct Four { float lo[4][4], hi[4][4]; unsigned to[4], n[4]; };
// A convex part of an obstacle: the ball around it, its velocity, the time in which it is there, and its faces.
struct Part { double c[3], r, u[3], t0, t1; unsigned from, n; };
struct Face { double n[3], d, hard; };
// The same in single precision, the faces as they are seen from the center, and how far those can be off.
struct Soft { float c[3], e, u[3], t0, t1; unsigned from, n; };
struct Side { float n[3], d; };
// A state. Its numbers are of single precision, but they are the state itself and not a rounded one.
struct State { float x, y, z, t; };

struct Net {
    double grow;              // by how much a line has to stay away from the parts
    const Four* tree; const unsigned* order; const Part* part; const Face* face; const Soft* soft; const Side* side;
    u64 seed;
    unsigned dim, moving;
    float vmax, pace;         // the speed limit, and what a second counts as in the distance of two states
    float r, best;            // how far a state looks, and what a path has to cost less than
    float lo[4], hi[4];       // the area and the time
    float base[4];            // where the cells begin
    State start, goal;
    float mid[3], axes[3][3], half[2]; // the ellipsoid in which a better path lies, on a map where nothing moves
    float spare;              // what the best path costs more than the straight one, where something moves
    float cell[4]; int cells[4];
};

#define EACH(n) const unsigned me = blockIdx.x * blockDim.x + threadIdx.x; if (me >= (n)) return

// ---------------------------------------------------------------- lines against the map

// Whether the line enters the part, step by step as `Part::cut` of the engine.
__device__ __noinline__ bool cut(const Net& w, const Part& p, const State& a, const State& b) {
    const double at = a.t, bt = b.t;
    const double ax = a.x - p.u[0] * at, ay = a.y - p.u[1] * at, az = a.z - p.u[2] * at;
    const double bx = b.x - p.u[0] * bt, by = b.y - p.u[1] * bt, bz = b.z - p.u[2] * bt;
    double lo = 0.0, hi = 1.0;
    for (unsigned k = 0; k < p.n; k++) {
        const Face& q = w.face[p.from + k];
        const double f0 = q.n[0] * ax + q.n[1] * ay + q.n[2] * az - q.d - w.grow * q.hard;
        const double f1 = q.n[0] * bx + q.n[1] * by + q.n[2] * bz - q.d - w.grow * q.hard;
        if (f0 >= 0.0) {
            if (f1 >= 0.0) return false;
            lo = fmax(lo, f0 / (f0 - f1));
        } else if (f1 >= 0.0) {
            hi = fmin(hi, f0 / (f0 - f1));
        }
        if (lo >= hi) return false;
    }
    const double dt = bt - at;
    if (p.t0 > at || p.t1 < bt) {
        if (dt <= 0.0) return at >= p.t0 && at <= p.t1;
        lo = fmax(lo, (p.t0 - at) / dt);
        hi = fmin(hi, (p.t1 - at) / dt);
    }
    return lo < hi;
}

// The same for a state alone, as `Part::holds`.
__device__ __noinline__ bool holds(const Net& w, const Part& p, const State& a) {
    const double x = a.x - p.u[0] * a.t, y = a.y - p.u[1] * a.t, z = a.z - p.u[2] * a.t;
    if (!(a.t >= p.t0 && a.t <= p.t1)) return false;
    for (unsigned k = 0; k < p.n; k++) {
        const Face& q = w.face[p.from + k];
        if (!(q.n[0] * x + q.n[1] * y + q.n[2] * z < q.d + w.grow * q.hard)) return false;
    }
    return true;
}

// What single precision can tell: 0 if the line surely misses the part, 1 if it surely enters it, 2 if it cannot tell.
//
// Along the line every face is a linear function, and here it is off by less than `eps`. So the true piece within the part lies in the
// piece within the faces moved out by `eps`, and holds the piece within the faces moved in by it.
__device__ __forceinline__ int guess(const Net& w, const Soft& p, const State& a, const State& b) {
    const float ax = a.x - p.u[0] * a.t - p.c[0], ay = a.y - p.u[1] * a.t - p.c[1], az = a.z - p.u[2] * a.t - p.c[2];
    const float bx = b.x - p.u[0] * b.t - p.c[0], by = b.y - p.u[1] * b.t - p.c[1], bz = b.z - p.u[2] * b.t - p.c[2];
    const float e = p.e;
    float lo = 0.0f, hi = 1.0f, li = 0.0f, hh = 1.0f;
    bool in = true;
    for (unsigned k = 0; k < p.n; k++) {
        const Side q = w.side[p.from + k];
        const float f0 = q.n[0] * ax + q.n[1] * ay + q.n[2] * az - q.d, f1 = q.n[0] * bx + q.n[1] * by + q.n[2] * bz - q.d;
        if (f0 > e && f1 > e) return 0;
        const float g = 1.0f / (f0 - f1);
        if (f0 > e) lo = fmaxf(lo, (f0 - e) * g); else if (f1 > e) hi = fminf(hi, (f0 - e) * g);
        if (f0 > -e) {
            if (f1 > -e) in = false; else li = fmaxf(li, (f0 + e) * g);
        } else if (f1 > -e) {
            hh = fminf(hh, (f0 + e) * g);
        }
    }
    // The shares themselves are rounded too, but by far less than this.
    if (lo > hi + 1e-4f) return 0;
    if (p.t0 > a.t || p.t1 < b.t) return 2;
    return in && li + 1e-4f < hh ? 1 : 2;
}

__device__ __forceinline__ int guess(const Net& w, const Soft& p, const State& a) {
    const float x = a.x - p.u[0] * a.t - p.c[0], y = a.y - p.u[1] * a.t - p.c[1], z = a.z - p.u[2] * a.t - p.c[2];
    bool in = a.t > p.t0 && a.t < p.t1;
    for (unsigned k = 0; k < p.n; k++) {
        const Side q = w.side[p.from + k];
        const float f = q.n[0] * x + q.n[1] * y + q.n[2] * z - q.d;
        if (f > p.e) return 0;
        if (f > -p.e) in = false;
    }
    return in ? 1 : 2;
}

// Whether the line from `a` to `b` enters any part. For a state alone both are the same.
template <bool ALONE> __device__ __forceinline__ bool meets(const Net& w, const State& a, const State& b) {
    const float p[4] = {a.x, a.y, a.z, a.t};
    const float inv[4] = {1.0f / (b.x - a.x), 1.0f / (b.y - a.y), 1.0f / (b.z - a.z), 1.0f / (b.t - a.t)};
    const int axes = w.moving ? 4 : (int)w.dim;
    // As many as the processor lets wait.
    unsigned wait[96], at = 0;
    int n = 0;
    for (;;) {
        const Four& q = w.tree[at];
        unsigned next = ~0u;
        for (int j = 3; j >= 0; j--) {
            float lo = 0.0f, hi = 1.0f;
            for (int k = 0; k < axes; k++) {
                // Along an axis on which it stands still both are endless, of different signs if it is between the ends of the box.
                const bool up = inv[k] >= 0.0f;
                const float x = ((up ? q.lo[k][j] : q.hi[k][j]) - p[k]) * inv[k], y = ((up ? q.hi[k][j] : q.lo[k][j]) - p[k]) * inv[k];
                lo = x > lo ? x : lo;
                hi = y < hi ? y : hi;
            }
            if (!(lo <= hi)) continue;
            if (q.n[j]) {
                for (unsigned i = q.to[j]; i < q.to[j] + q.n[j]; i++) {
                    const unsigned id = w.order[i];
                    const int g = ALONE ? guess(w, w.soft[id], a) : guess(w, w.soft[id], a, b);
                    if (g == 1 || (g == 2 && (ALONE ? holds(w, w.part[id], a) : cut(w, w.part[id], a, b)))) return true;
                }
            } else {
                if (next != ~0u) wait[n++] = next;
                next = q.to[j];
            }
        }
        if (next == ~0u) {
            if (!n) return false;
            next = wait[--n];
        }
        at = next;
    }
}

// ---------------------------------------------------------------- states

__device__ __forceinline__ float space(const State& a, const State& b) {
    const float x = b.x - a.x, y = b.y - a.y, z = b.z - a.z;
    return x * x + y * y + z * z;
}

// What the way from `a` to `b` costs: its length, or where something moves the kinetic action, and nothing makes it if there is no way.
__device__ __forceinline__ float cost(const Net& w, const State& a, const State& b) {
    const float d2 = space(a, b);
    if (!w.moving) return sqrtf(d2);
    const float dt = b.t - a.t;
    // The limit is a little lower than that of the processor, which looks again.
    return dt > 0.0f && d2 <= w.vmax * w.vmax * dt * dt * 0.99999f ? d2 / (2.0f * dt) : INFINITY;
}

__device__ __forceinline__ u64 mix(u64 z) {
    z += 0x9e3779b97f4a7c15ull;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ull;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebull;
    return z ^ (z >> 31);
}

struct Dice {
    u64 k;
    __device__ __forceinline__ float roll() { k = mix(k); return (float)(k >> 40) * (1.0f / 16777216.0f); }
};

// The share of such states, and how far off their time may be: those of crates/engine/src/planner/mod.rs for many obstacles.
#define EVEN 0.8f
#define EARLY 0.02f

// A random state that a path cheaper than the best one can pass, or false after many tries.
__device__ __forceinline__ bool draw_one(const Net& w, Dice& dice, State& p) {
    for (int tries = 0; tries < 100; tries++) {
        if (w.best < INFINITY) {
            float v[3] = {2.0f * dice.roll() - 1.0f, 2.0f * dice.roll() - 1.0f, w.dim == 3 ? 2.0f * dice.roll() - 1.0f : 0.0f};
            if (v[0] * v[0] + v[1] * v[1] + v[2] * v[2] > 1.0f) continue;
            if (w.moving) {
                // At a moment the path can be off the straight motion by no more than some radius, and more so in the middle.
                const float s = dice.roll(), f = 4.0f * s * (1.0f - s);
                if (dice.roll() >= (w.dim == 3 ? f * sqrtf(f) : f)) continue;
                const float all = w.goal.t, r = sqrtf(2.0f * s * (1.0f - s) * all * w.spare);
                p = {w.start.x + (w.goal.x - w.start.x) * s + v[0] * r, w.start.y + (w.goal.y - w.start.y) * s + v[1] * r, w.start.z + (w.goal.z - w.start.z) * s + v[2] * r, s * all};
            } else {
                const float a = v[0] * w.half[0], b = v[1] * w.half[1], c = v[2] * w.half[1];
                p = {w.mid[0] + w.axes[0][0] * a + w.axes[1][0] * b + w.axes[2][0] * c, w.mid[1] + w.axes[0][1] * a + w.axes[1][1] * b + w.axes[2][1] * c, w.mid[2] + w.axes[0][2] * a + w.axes[1][2] * b + w.axes[2][2] * c, 0.0f};
            }
        } else {
            p.x = w.lo[0] + (w.hi[0] - w.lo[0]) * dice.roll();
            p.y = w.lo[1] + (w.hi[1] - w.lo[1]) * dice.roll();
            p.z = w.lo[2] + (w.hi[2] - w.lo[2]) * (w.dim == 3 ? dice.roll() : 0.0f);
            p.t = w.moving ? w.goal.t * dice.roll() : 0.0f;
        }
        if (w.dim == 2) p.z = w.lo[2];
        // As in the graphs of the processor: most states have the time at which a way at one speed would come by.
        if (w.moving && dice.roll() < EVEN) {
            const float a = sqrtf(space(w.start, p)), b = sqrtf(space(p, w.goal));
            p.t = w.goal.t * min(max(a / max(a + b, 1e-30f) + EARLY * (2.0f * dice.roll() - 1.0f), 0.0f), 1.0f);
        }
        if (p.x < w.lo[0] || p.x > w.hi[0] || p.y < w.lo[1] || p.y > w.hi[1] || p.z < w.lo[2] || p.z > w.hi[2]) continue;
        if (cost(w, w.start, p) + cost(w, p, w.goal) < w.best) return true;
    }
    return false;
}

// Draws `n` states and keeps those that are free. The order in which they come is left to chance.
extern "C" __global__ void draw(Net w, unsigned n, State* out, unsigned* count) {
    EACH(n);
    Dice dice{mix(w.seed + me)};
    State p;
    if (draw_one(w, dice, p) && !meets<true>(w, p, p)) out[atomicAdd(count, 1)] = p;
}

// ---------------------------------------------------------------- neighbors

__device__ __forceinline__ unsigned cell(const Net& w, const State& p, int* c) {
    const float x[4] = {p.x, p.y, p.z, p.t};
    for (int k = 0; k < 4; k++) c[k] = min(max((int)((x[k] - w.base[k]) / w.cell[k]), 0), w.cells[k] - 1);
    return ((c[3] * w.cells[2] + c[2]) * w.cells[1] + c[1]) * w.cells[0] + c[0];
}

extern "C" __global__ void tally(Net w, unsigned n, const State* p, unsigned* count) {
    EACH(n);
    int c[4];
    atomicAdd(&count[cell(w, p[me], c)], 1);
}

// Brings the states into the order of their cells, and tells the least cost from the start to each and from each to the goal. The first
// two are the start and the goal, whose new places go to `name`.
extern "C" __global__ void place(Net w, unsigned n, const State* p, const unsigned* from, unsigned* used, State* q, float2* ends, unsigned* name) {
    EACH(n);
    int c[4];
    const unsigned k = cell(w, p[me], c), at = from[k] + atomicAdd(&used[k], 1);
    q[at] = p[me];
    ends[at] = {me == 0 ? 0.0f : cost(w, w.start, p[me]), me == 1 ? 0.0f : cost(w, p[me], w.goal)};
    if (me < 2) name[me] = at;
}

// Calls `f` with all states after this one that are near enough and with which it can be a part of a better path.
template <class F> __device__ __forceinline__ void around(const Net& w, unsigned i, const State* q, const float2* ends, const unsigned* from, F f) {
    int c[4];
    const State p = q[i];
    cell(w, p, c);
    const float2 m = ends[i];
    const int x0 = max(c[0] - 1, 0), x1 = min(c[0] + 1, w.cells[0] - 1);
    // Cells before its own row hold only states before it.
    for (int t = c[3]; t <= min(c[3] + 1, w.cells[3] - 1); t++)
        for (int z = max(c[2] - 1, 0); z <= min(c[2] + 1, w.cells[2] - 1); z++)
            for (int y = max(c[1] - 1, 0); y <= min(c[1] + 1, w.cells[1] - 1); y++) {
                const unsigned row = ((t * w.cells[2] + z) * w.cells[1] + y) * w.cells[0];
                for (unsigned k = max(from[row + x0], i + 1); k < from[row + x1 + 1]; k++) {
                    const State o = q[k];
                    const float d2 = space(p, o), dt = (o.t - p.t) * w.pace;
                    if (d2 + dt * dt > w.r * w.r) continue;
                    // In one direction or the other. Where something moves only one of them has a finite cost.
                    if (fminf(m.x + cost(w, p, o) + ends[k].y, ends[k].x + cost(w, o, p) + m.y) < w.best) f(k);
                }
            }
}

// `all` is how many there are together, which can be more than 32 bits hold.
extern "C" __global__ void count(Net w, unsigned n, const State* q, const float2* ends, const unsigned* from, unsigned* many, u64* all) {
    const unsigned me = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned c = 0;
    // Threads without a state stay, for the others of their warp wait for them below.
    if (me < n) {
        around(w, me, q, ends, from, [&](unsigned) { c++; });
        many[me] = c;
    }
    u64 sum = c;
    for (int s = 16; s; s >>= 1) sum += __shfl_xor_sync(~0u, sum, s);
    if (threadIdx.x % 32 == 0 && sum) atomicAdd(all, sum);
}

// The lines, each with the state first from which it leads. Where nothing moves they lead both ways.
extern "C" __global__ void fill(Net w, unsigned n, const State* q, const float2* ends, const unsigned* from, const unsigned* at, uint2* line) {
    EACH(n);
    unsigned c = at[me];
    around(w, me, q, ends, from, [&](unsigned k) { line[c++] = q[k].t < q[me].t ? uint2{k, me} : uint2{me, k}; });
}

// Strikes out the lines that are blocked, and counts how many free ones lead away from every state.
extern "C" __global__ void check(Net w, unsigned n, const State* q, uint2* line, unsigned* many) {
    EACH(n);
    const uint2 l = line[me];
    if (meets<false>(w, q[l.x], q[l.y])) {
        line[me].x = ~0u;
        return;
    }
    atomicAdd(&many[l.x], 1);
    if (!w.moving) atomicAdd(&many[l.y], 1);
}

// Lists for every state the ones to which free lines lead.
extern "C" __global__ void link(Net w, unsigned n, const uint2* line, const unsigned* from, unsigned* used, unsigned* to) {
    EACH(n);
    const uint2 l = line[me];
    if (l.x == ~0u) return;
    to[from[l.x] + atomicAdd(&used[l.x], 1)] = l.y;
    if (!w.moving) to[from[l.y] + atomicAdd(&used[l.y], 1)] = l.x;
}

// ---------------------------------------------------------------- sums

// Sums of blocks of 2048 numbers, and then every number replaced by the sum of all before it. `base` holds the sums of the blocks before.
#define SPAN 8
__device__ __forceinline__ unsigned before(unsigned mine, unsigned* s) {
    s[threadIdx.x] = mine;
    __syncthreads();
    for (unsigned d = 1; d < 256; d *= 2) {
        const unsigned x = threadIdx.x >= d ? s[threadIdx.x - d] : 0;
        __syncthreads();
        s[threadIdx.x] += x;
        __syncthreads();
    }
    return s[threadIdx.x] - mine;
}

extern "C" __global__ void total(const unsigned* a, unsigned n, unsigned* out) {
    __shared__ unsigned s[256];
    const unsigned at = (blockIdx.x * 256 + threadIdx.x) * SPAN;
    unsigned x = 0;
    for (unsigned k = at; k < min(at + SPAN, n); k++) x += a[k];
    const unsigned b = before(x, s);
    if (threadIdx.x == 255) out[blockIdx.x] = b + x;
}

extern "C" __global__ void sums(const unsigned* a, unsigned n, const unsigned* base, unsigned* out) {
    __shared__ unsigned s[256];
    const unsigned at = (blockIdx.x * 256 + threadIdx.x) * SPAN;
    unsigned x = 0;
    for (unsigned k = at; k < min(at + SPAN, n); k++) x += a[k];
    x = before(x, s) + (base ? base[blockIdx.x] : 0);
    for (unsigned k = at; k < min(at + SPAN, n); k++) {
        const unsigned y = a[k];
        out[k] = x;
        x += y;
    }
}

// ---------------------------------------------------------------- the best path

// Every state that became cheaper tells its neighbors, until nothing changes. What a state costs and which one it has that from are one
// number, so both always belong together.
//
// The 32 threads of a warp tell the neighbors of one state together. The states that a warp looks after lie far from each other, for
// those side by side have news at the same time. It looks many times before it ends, so that news travels on without a new launch.
extern "C" __global__ void relax(Net w, unsigned n, const State* q, const float2* ends, const unsigned* from, const unsigned* to, u64* best, volatile unsigned* news, unsigned goal, int looks, unsigned* changed) {
    const unsigned lane = threadIdx.x % 32, warp = (blockIdx.x * blockDim.x + threadIdx.x) / 32, all = (n + 31) / 32, own = lane * all + warp;
    if (warp >= all) return;
    bool did = false;
    for (int k = 0; k < looks; k++) {
        unsigned some = __ballot_sync(~0u, own < n && news[own]);
        while (some) {
            const unsigned b = __ffs(some) - 1, i = b * all + warp;
            some &= some - 1;
            did = true;
            // First the mark goes and then the cost is read: whoever makes it cheaper in between marks it again.
            if (lane == b) atomicExch((unsigned*)&news[i], 0);
            __threadfence();
            const u64 mine = __shfl_sync(~0u, *(volatile u64*)&best[i], b), top = *(volatile u64*)&best[goal];
            const float g = __uint_as_float((unsigned)(mine >> 32)), limit = __uint_as_float((unsigned)(top >> 32));
            const State p = q[i];
            if (__shfl_sync(~0u, (int)(g + ends[i].y >= limit), b)) continue;
            const unsigned end = from[i + 1];
            for (unsigned x = from[i] + lane; x < end; x += 32) {
                const unsigned j = to[x];
                const float c = g + cost(w, p, q[j]);
                // The goal itself may be reached at the limit, which is what it costs so far.
                if (c + ends[j].y >= limit) continue;
                const u64 v = (u64)__float_as_uint(c) << 32 | i;
                // Only what is cheaper counts: of two states at the same place each could else have the other one before it.
                if (v >> 32 < *(volatile u64*)&best[j] >> 32 && atomicMin(&best[j], v) > v) {
                    __threadfence();
                    news[j] = 1;
                }
            }
        }
    }
    if (did) *changed = 1;
}

// Writes the path from the goal back to the start, one thread for all of it. `count` is what it would need, also if that is too much.
extern "C" __global__ void trail(const State* q, const u64* best, unsigned goal, unsigned most, State* out, unsigned* count) {
    if (blockIdx.x || threadIdx.x) return;
    unsigned n = 0;
    for (unsigned k = goal; k != ~0u && n < most; k = (unsigned)best[k]) out[n++] = q[k];
    *count = n;
}

// Whether each state of a path can be reached straight from each one before it: `n` times `n` marks, one row for every first state.
extern "C" __global__ void skip(Net w, unsigned n, const State* p, unsigned char* free) {
    EACH(n * n);
    const unsigned i = me / n, j = me % n;
    free[me] = j > i && cost(w, p[i], p[j]) < INFINITY && (j == i + 1 || !meets<false>(w, p[i], p[j]));
}
