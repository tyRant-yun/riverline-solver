#include "fixture.hpp"
#include <array>
#include <map>
#include <limits>

namespace {
constexpr int deck = 52;
using Totals = std::array<double, deck + 1>;
struct Segment { Totals below{}, above{}, equal{}; };
using Segments = std::map<int, Segment>;
struct Values { double mass{}, showdown{}; };

double filtered(const Totals& t, Hand h) {
    return t[deck] - t[h.a] - t[h.b];
}

// Canonical, distinct two-card combos on one board, at most 1326 per range.
std::vector<Values> segmented(const std::vector<Hand>& hero, const std::vector<Hand>& opp) {
    std::map<int, Segments> bands;
    std::map<std::pair<int,int>, Hand> same;
    for (Hand v : opp) {
        if (v.weight == 0) continue;
        int band = (std::ilogb(v.weight) + 149) / 16;
        auto& t = bands[band][v.rank].equal;
        t[deck] += v.weight;
        t[v.a] += v.weight;
        t[v.b] += v.weight;
        same.emplace(std::make_pair(v.a,v.b),v);
    }
    std::vector<Values> out(hero.size());
    for (auto& [band, ranks] : bands) {
        Totals total{}, suffix{};
        for (auto& [rank, group] : ranks) {
            group.below = total;
            for (int c=0;c<=deck;++c) total[c] += group.equal[c];
        }
        for (auto it=ranks.rbegin();it!=ranks.rend();++it) {
            auto& group = it->second;
            group.above = suffix;
            for (int c=0;c<=deck;++c) suffix[c] += group.equal[c];
        }
        for (size_t i=0;i<hero.size();++i) {
            Hand h = hero[i];
            auto at = ranks.lower_bound(h.rank);
            double wins = filtered(at == ranks.end() ? total : at->second.below,h);
            double ties = 0;
            if (at != ranks.end() && at->first == h.rank) {
                ties = filtered(at->second.equal,h);
                ++at;
            }
            double losses = at == ranks.end() ? 0 :
                filtered(at->second.above,h) + filtered(at->second.equal,h);
            auto match = same.find({h.a,h.b});
            if (match != same.end()) {
                Hand v = match->second;
                if ((std::ilogb(v.weight)+149)/16 == band)
                    (v.rank<h.rank ? wins : v.rank>h.rank ? losses : ties) += v.weight;
            }
            out[i].mass += wins+ties+losses;
            out[i].showdown += wins-losses;
        }
    }
    return out;
}

std::vector<Result> evaluate(const std::vector<Hand>& h,const std::vector<Hand>& v,int sign) {
    std::vector<Result> out;
    for (Values x : segmented(h,v))
        out.push_back({float(x.mass),float(x.showdown),float(sign*x.mass)});
    return out;
}
}

int main() {
    suite(evaluate);
    // Oracle tolerance for ordinary ranges would accept zero for this result.
    // Require exact answers for all three integer rank relations of the double blocker.
    const float tiny = std::ldexp(1.0f,-120);
    for (int rank : {-4,0,6}) {
        std::vector<Hand> hero{{5,6,0,1}};
        std::vector<Hand> opp{{5,6,rank,1},{5,7,0,.5f},{6,9,0,.25f},
                              {10,11,-1,tiny},{12,13,0,2*tiny},{14,15,3,4*tiny}};
        audit(evaluate,hero,opp,-1);
        Result r=evaluate(hero,opp,-1).at(0);
        if (r.mass!=7*tiny || r.showdown!=-3*tiny || r.fold!=-7*tiny)
            throw std::runtime_error("tiny compatible reach lost");
    }
    std::puts("three exact mixed-scale blocker checks passed");
}
