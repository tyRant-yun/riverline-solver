#pragma once
#include <algorithm>
#include <cmath>
#include <cstdio>
#include <stdexcept>
#include <vector>

struct Hand { int a, b, rank; float weight; };
struct Result { float mass, showdown, fold; };
constexpr int lanes = 64;
// River cards 0..4 are reserved. Synthetic ordinal ranks, not an evaluator.
inline std::vector<Hand> fixture(int count, int salt) {
    std::vector<Hand> hands;
    for (int a = 5; a < 52 && int(hands.size()) < count; ++a)
        for (int b = a + 1; b < 52 && int(hands.size()) < count; ++b)
            hands.push_back({a,b,(3*a+b)%11, float((7*a+13*b+salt)%17)/17});
    return hands;
}
#ifdef __CUDACC__
#define TERMINAL_HD __host__ __device__
#else
#define TERMINAL_HD
#endif
TERMINAL_HD inline Result contribution(Hand h, Hand v, int fold_sign) {
    const auto mask = (1ULL << h.a) | (1ULL << h.b);
    if (mask & ((1ULL << v.a) | (1ULL << v.b))) return {};
    const int sign = (h.rank > v.rank) - (h.rank < v.rank);
    return {v.weight, sign*v.weight, fold_sign*v.weight};
}
TERMINAL_HD inline void add(Result& a, Result b) {
    a.mass += b.mass;
    a.showdown += b.showdown;
    a.fold += b.fold;
}
using Evaluate = std::vector<Result>(const std::vector<Hand>&, const std::vector<Hand>&, int);
inline void audit(Evaluate& evaluate, const std::vector<Hand>& hero,
                  const std::vector<Hand>& opp, int fold_sign) {
    const auto out = evaluate(hero, opp, fold_sign);
    if (out.size() != hero.size()) throw std::runtime_error("row count");
    double worst = 0;
    for (size_t i = 0; i < hero.size(); ++i) {
        double win=0, lose=0, tie=0;
        const auto h = hero[i];
        for (auto v : opp) {
            if (v.a==h.a || v.b==h.a || v.a==h.b || v.b==h.b) continue;
            (v.rank<h.rank ? win : v.rank>h.rank ? lose : tie) += double(v.weight);
        }
        const double mass = win+lose+tie;
        const double expected[] = {mass,win-lose,fold_sign*mass};
        const float actual[] = {out[i].mass,out[i].showdown,out[i].fold};
        for (int k=0;k<3;++k) {
            double error = std::abs(actual[k]-expected[k]);
            if (!(error <= 1e-5 + 1e-6*mass)) throw std::runtime_error("FP64 audit mismatch");
            worst = std::max(worst,error);
        }
    }
    std::printf("rows=%zu opponents=%zu fold=%d max_abs_error=%.9g\n",hero.size(),opp.size(),fold_sign,worst);
}
inline void suite(Evaluate& evaluate) {
    auto full = fixture(1081,0);
    audit(evaluate,full,fixture(1081,5),1);
    audit(evaluate,fixture(67,2),fixture(131,4),-1);
    // Explicit ties, wins, losses, identical combos, shared card and zero reach.
    std::vector<Hand> h{{5,6,4,1}};
    audit(evaluate,h,{{7,8,4,1},{9,10,3,.5f},{11,12,5,.25f},{5,6,0,1},{6,9,6,1},{13,14,0,0}},-1);
    audit(evaluate,h,{},1);
    audit(evaluate,{},full,1);
}
